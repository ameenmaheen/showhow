use super::catalog::Identity;
use showhow_core::{
    Action, CaptureAuthorization, CaptureFailure, MAX_FRAME_SIDE, ScreenshotCapture,
    ScreenshotFrame,
};
use std::{cell::OnceCell, sync::Mutex};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::{
        Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow},
    },
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetThreadDpiAwarenessContext,
        },
        WindowsAndMessaging::{
            GetClientRect, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic,
            IsWindowVisible,
        },
    },
};

const MAX_WINDOW_ITEMS: usize = 32;
// XCap 0.9.11 retains WGC items for the lifetime of the process. Bound entries here.
static WINDOW_ITEMS: Mutex<Vec<Identity>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, PartialEq, Eq)]
struct Bounds {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl From<RECT> for Bounds {
    fn from(rect: RECT) -> Self {
        Self {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

impl Bounds {
    fn dimensions(self) -> Result<(u32, u32), CaptureFailure> {
        let width = i64::from(self.right) - i64::from(self.left);
        let height = i64::from(self.bottom) - i64::from(self.top);
        let limit = i64::from(MAX_FRAME_SIDE);
        if !(1..=limit).contains(&width)
            || !(1..=limit).contains(&height)
            || width * height > 8_388_608
        {
            return Err(CaptureFailure::Limit);
        }
        Ok((width as u32, height as u32))
    }

    fn contains(self, other: Self) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }

    fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }
}

#[derive(PartialEq, Eq)]
struct Geometry {
    window: Bounds,
    frame: Bounds,
    client: Bounds,
    monitor: Bounds,
    dpi: u32,
}

pub(super) struct WindowCapture {
    target: Identity,
    expected: Geometry,
    indicator: usize,
}

impl WindowCapture {
    pub fn prepare(
        target: Identity,
        action: Action,
        indicator: HWND,
    ) -> Result<Box<dyn ScreenshotCapture>, CaptureFailure> {
        let geometry = geometry(target)?;
        if geometry.frame.intersects(indicator_bounds(indicator)?) {
            return Err(CaptureFailure::TargetChanged);
        }
        if let Action::Click { point, .. } | Action::Scroll { point, .. } = action
            && (geometry.client.right != point.width || geometry.client.bottom != point.height)
        {
            return Err(CaptureFailure::TargetChanged);
        }
        Ok(Box::new(Self {
            target,
            expected: geometry,
            indicator: indicator as usize,
        }))
    }

    fn verify(&self) -> Result<(), CaptureFailure> {
        let current = geometry(self.target)?;
        if current != self.expected
            || current
                .frame
                .intersects(indicator_bounds(self.indicator as HWND)?)
        {
            return Err(CaptureFailure::TargetChanged);
        }
        Ok(())
    }
}

fn indicator_bounds(window: HWND) -> Result<Bounds, CaptureFailure> {
    let (mut rect, mut pid) = (RECT::default(), 0);
    // Query the actual indicator rectangle rather than relying on display affinity.
    let valid = unsafe {
        !window.is_null()
            && GetWindowThreadProcessId(window, &mut pid) != 0
            && pid == std::process::id()
            && IsWindowVisible(window) != 0
            && GetWindowRect(window, &mut rect) != 0
    };
    if valid {
        Ok(rect.into())
    } else {
        Err(CaptureFailure::TargetChanged)
    }
}

struct Apartment;
thread_local! {
    static APARTMENT: OnceCell<Result<Apartment, CaptureFailure>> = const { OnceCell::new() };
}
impl Apartment {
    fn enter() -> Result<Self, CaptureFailure> {
        // The capture worker is distinct from the WebView and hook threads.
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return Err(CaptureFailure::Unavailable);
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // Balance successful RoInitialize, including S_FALSE.
        unsafe { RoUninitialize() };
    }
}

impl ScreenshotCapture for WindowCapture {
    fn capture(
        &self,
        authorization: &dyn CaptureAuthorization,
    ) -> Result<ScreenshotFrame, CaptureFailure> {
        APARTMENT.with(|slot| {
            slot.get_or_init(Apartment::enter)
                .as_ref()
                .map(|_| ())
                .map_err(|error| *error)
        })?;
        // The single background worker uses physical pixel coordinates for its lifetime.
        if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
            .is_null()
        {
            return Err(CaptureFailure::Unavailable);
        }
        let process = self
            .target
            .open_process()
            .map_err(|_| CaptureFailure::TargetChanged)?;
        self.verify()?;
        let id = u32::try_from(self.target.hwnd() as usize)
            .map_err(|_| CaptureFailure::TargetChanged)?;
        let mut matching = xcap::Window::all()
            .map_err(|_| CaptureFailure::Unavailable)?
            .into_iter()
            .filter(|window| {
                window.id().ok() == Some(id) && window.pid().ok() == Some(self.target.pid)
            });
        let window = matching.next().ok_or(CaptureFailure::TargetChanged)?;
        if matching.next().is_some() {
            return Err(CaptureFailure::TargetChanged);
        }
        let (width, height) = self.expected.frame.dimensions()?;
        if window.width().ok() != Some(width)
            || window.height().ok() != Some(height)
            || window.x().ok() != Some(self.expected.frame.left)
            || window.y().ok() != Some(self.expected.frame.top)
        {
            return Err(CaptureFailure::TargetChanged);
        }
        self.verify()?;
        let reserved_item = {
            let mut items = WINDOW_ITEMS
                .lock()
                .map_err(|_| CaptureFailure::Unavailable)?;
            if let Some(existing) = items
                .iter()
                .find(|target| target.hwnd() == self.target.hwnd())
            {
                if *existing != self.target {
                    return Err(CaptureFailure::TargetChanged);
                }
                false
            } else if items.len() < MAX_WINDOW_ITEMS {
                items.push(self.target);
                true
            } else {
                return Err(CaptureFailure::Limit);
            }
        };
        // With XCap's wgc feature this is CreateForWindow only. No desktop or GDI fallback.
        if let Err(error) = authorization.check() {
            // No XCap item was created. Return this reservation to the bounded cache.
            if reserved_item && let Ok(mut items) = WINDOW_ITEMS.lock() {
                items.retain(|target| *target != self.target);
            }
            return Err(error);
        }
        let image = window
            .capture_image()
            .map_err(|_| CaptureFailure::Unavailable)?;
        self.verify()?;
        if !process.alive() || image.dimensions() != (width, height) {
            return Err(CaptureFailure::TargetChanged);
        }
        Ok(ScreenshotFrame {
            width,
            height,
            rgba: image.into_raw(),
            dpi: self.expected.dpi,
        })
    }
}

fn geometry(target: Identity) -> Result<Geometry, CaptureFailure> {
    target
        .validate()
        .map_err(|_| CaptureFailure::TargetChanged)?;
    let hwnd = target.hwnd();
    let (mut window, mut frame, mut client) = (RECT::default(), RECT::default(), RECT::default());
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // All window queries are read-only and receive valid local buffers.
    let dpi = unsafe {
        if GetForegroundWindow() != hwnd
            || IsIconic(hwnd) != 0
            || GetWindowRect(hwnd, &mut window) == 0
            || GetClientRect(hwnd, &mut client) == 0
            || DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut frame as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            ) < 0
            || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut monitor) == 0
        {
            return Err(CaptureFailure::TargetChanged);
        }
        GetDpiForWindow(hwnd)
    };
    let geometry = Geometry {
        window: window.into(),
        frame: frame.into(),
        client: client.into(),
        monitor: monitor.rcMonitor.into(),
        dpi,
    };
    geometry.window.dimensions()?;
    geometry.frame.dimensions()?;
    geometry.client.dimensions()?;
    if dpi == 0 || !geometry.monitor.contains(geometry.frame) {
        return Err(CaptureFailure::TargetChanged);
    }
    Ok(geometry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_monitor_and_indicator_overlap_are_detected_in_physical_coordinates() {
        let screen = Bounds {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let frame = Bounds {
            left: -1000,
            top: 80,
            right: -100,
            bottom: 800,
        };
        let indicator = Bounds {
            left: -420,
            top: 0,
            right: 0,
            bottom: 38,
        };
        assert!(screen.contains(frame));
        assert!(!screen.contains(Bounds { right: 1, ..frame }));
        assert!(!frame.intersects(indicator));
        assert!(Bounds { top: 10, ..frame }.intersects(indicator));
        assert_eq!(frame.dimensions(), Ok((900, 720)));
        assert_eq!(
            Bounds {
                left: i32::MIN,
                ..frame
            }
            .dimensions(),
            Err(CaptureFailure::Limit)
        );
    }
}
