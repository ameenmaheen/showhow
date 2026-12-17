use super::catalog::Identity;
use showhow_core::{
    Action, CaptureAuthorization, CaptureFailure, MAX_FRAME_SIDE, ScreenshotCapture,
    ScreenshotFrame,
};
use std::{cell::OnceCell, sync::Mutex};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::{
            ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
        },
    },
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetThreadDpiAwarenessContext,
        },
        WindowsAndMessaging::{
            GA_ROOT, GW_OWNER, GetAncestor, GetClientRect, GetForegroundWindow, GetWindow,
            GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        },
    },
};

const MAX_WINDOW_ITEMS: usize = 32;
// XCap 0.9.11 retains WGC items for the lifetime of the process. Bound entries here.
static WINDOW_ITEMS: Mutex<Vec<Identity>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    fn intersection(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    fn valid(self) -> bool {
        self.left < self.right && self.top < self.bottom
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Geometry {
    window: Bounds,
    frame: Bounds,
    client: Bounds,
    client_origin: (i32, i32),
    monitor: Bounds,
    dpi: u32,
}

pub(super) struct WindowCapture {
    target: Identity,
    expected: Geometry,
    indicator: usize,
    click_marker: Option<[u32; 2]>,
}

impl WindowCapture {
    pub fn prepare(
        target: Identity,
        action: Action,
        indicator: HWND,
    ) -> Result<Box<dyn ScreenshotCapture>, CaptureFailure> {
        let geometry = geometry(target)?;
        verify_indicator(target, indicator)?;
        if let Action::Click { point, .. } | Action::Scroll { point, .. } = action
            && (geometry.client.right != point.width || geometry.client.bottom != point.height)
        {
            return Err(CaptureFailure::TargetClientBounds);
        }
        Ok(Box::new(Self {
            target,
            expected: geometry,
            indicator: indicator as usize,
            click_marker: click_marker(geometry, action),
        }))
    }

    fn verify(&self) -> Result<(), CaptureFailure> {
        verify_geometry(self.expected, geometry(self.target)?)?;
        verify_indicator(self.target, self.indicator as HWND)
    }
}

fn click_marker(geometry: Geometry, action: Action) -> Option<[u32; 2]> {
    let Action::Click { point, .. } = action else {
        return None;
    };
    if !(0..point.width).contains(&point.x) || !(0..point.height).contains(&point.y) {
        return None;
    }
    let x = geometry.client_origin.0.checked_add(point.x)?;
    let y = geometry.client_origin.1.checked_add(point.y)?;
    let visible = geometry.frame.intersection(geometry.monitor);
    ((visible.left..visible.right).contains(&x) && (visible.top..visible.bottom).contains(&y)).then(
        || {
            [
                (x - geometry.frame.left) as u32,
                (y - geometry.frame.top) as u32,
            ]
        },
    )
}

fn verify_geometry(expected: Geometry, actual: Geometry) -> Result<(), CaptureFailure> {
    if expected != actual {
        return Err(CaptureFailure::GeometryChanged);
    }
    Ok(())
}

struct IndicatorObservation {
    handle: usize,
    root: usize,
    owner: usize,
    pid: u32,
    bounds: Bounds,
}

impl IndicatorObservation {
    fn independent_of(&self, target_handle: usize, target_pid: u32, showhow_pid: u32) -> bool {
        self.handle != 0
            && self.handle == self.root
            && self.owner == 0
            && self.handle != target_handle
            && self.pid == showhow_pid
            && target_pid != showhow_pid
            && self.bounds.valid()
    }
}

fn verify_indicator(target: Identity, indicator: HWND) -> Result<(), CaptureFailure> {
    let (mut rect, mut pid) = (RECT::default(), 0);
    // A visible, separate top-level ShowHow popup cannot belong to the
    // external HWND's capture tree. Its desktop rectangle may overlap.
    let observation = unsafe {
        if indicator.is_null()
            || GetWindowThreadProcessId(indicator, &mut pid) == 0
            || IsWindowVisible(indicator) == 0
            || GetWindowRect(indicator, &mut rect) == 0
        {
            return Err(CaptureFailure::IndicatorIsolation);
        }
        IndicatorObservation {
            handle: indicator as usize,
            root: GetAncestor(indicator, GA_ROOT) as usize,
            owner: GetWindow(indicator, GW_OWNER) as usize,
            pid,
            bounds: rect.into(),
        }
    };
    if !observation.independent_of(target.hwnd() as usize, target.pid, std::process::id()) {
        return Err(CaptureFailure::IndicatorIsolation);
    }
    Ok(())
}

fn target_in_foreground(foreground: HWND, target: HWND, minimized: bool) -> bool {
    foreground == target && !minimized
}

fn capture_if_authorized<T>(
    authorization: &dyn CaptureAuthorization,
    release_reservation: impl FnOnce(),
    native_capture: impl FnOnce() -> Result<T, CaptureFailure>,
) -> Result<T, CaptureFailure> {
    if let Err(error) = authorization.check() {
        release_reservation();
        return Err(error);
    }
    native_capture()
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
            return Err(CaptureFailure::TargetDpi);
        }
        let process = self
            .target
            .open_process()
            .map_err(|_| CaptureFailure::TargetIdentity)?;
        self.verify()?;
        let id =
            u32::try_from(self.target.hwnd() as usize).map_err(|_| CaptureFailure::XcapTarget)?;
        let mut matching = xcap::Window::all()
            .map_err(|_| CaptureFailure::Unavailable)?
            .into_iter()
            .filter(|window| {
                window.id().ok() == Some(id) && window.pid().ok() == Some(self.target.pid)
            });
        let window = matching.next().ok_or(CaptureFailure::XcapTarget)?;
        if matching.next().is_some() {
            return Err(CaptureFailure::XcapTarget);
        }
        let (width, height) = self.expected.frame.dimensions()?;
        if window.width().ok() != Some(width)
            || window.height().ok() != Some(height)
            || window.x().ok() != Some(self.expected.frame.left)
            || window.y().ok() != Some(self.expected.frame.top)
        {
            return Err(CaptureFailure::XcapBounds);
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
                    return Err(CaptureFailure::TargetIdentity);
                }
                false
            } else if items.len() < MAX_WINDOW_ITEMS {
                items.push(self.target);
                true
            } else {
                return Err(CaptureFailure::Limit);
            }
        };
        // XCap 0.9.11's pinned wgc path uses CreateForWindow with this
        // verified target HWND. It does not capture the desktop rectangle.
        let image = capture_if_authorized(
            authorization,
            || {
                if reserved_item && let Ok(mut items) = WINDOW_ITEMS.lock() {
                    items.retain(|target| *target != self.target);
                }
            },
            || {
                window
                    .capture_image()
                    .map_err(|_| CaptureFailure::Unavailable)
            },
        )?;
        self.verify()?;
        if !process.alive() {
            return Err(CaptureFailure::TargetIdentity);
        }
        if image.dimensions() != (width, height) {
            return Err(CaptureFailure::FrameDimensions);
        }
        let mut rgba = image.into_raw();
        mask_outside_monitor(&mut rgba, self.expected.frame, self.expected.monitor, width);
        Ok(ScreenshotFrame {
            click_marker: self.click_marker,
            width,
            height,
            rgba,
            dpi: self.expected.dpi,
        })
    }
}

// The native frame dimensions and nonempty monitor intersection have already
// been verified. Preserve frame-relative coordinates while hiding unverified pixels.
fn mask_outside_monitor(rgba: &mut [u8], frame: Bounds, monitor: Bounds, width: u32) {
    if monitor.contains(frame) {
        return;
    }
    let visible = frame.intersection(monitor);
    let left = (visible.left - frame.left) as usize;
    let right = (visible.right - frame.left) as usize;
    let rows = (visible.top - frame.top) as usize..(visible.bottom - frame.top) as usize;
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for (y, row) in pixels.chunks_exact_mut(width as usize).enumerate() {
        if rows.contains(&y) {
            row[..left].fill([0, 0, 0, 255]);
            row[right..].fill([0, 0, 0, 255]);
        } else {
            row.fill([0, 0, 0, 255]);
        }
    }
}

fn geometry(target: Identity) -> Result<Geometry, CaptureFailure> {
    target
        .validate()
        .map_err(|_| CaptureFailure::TargetIdentity)?;
    let hwnd = target.hwnd();
    let (mut window, mut frame, mut client) = (RECT::default(), RECT::default(), RECT::default());
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // All window queries are read-only and receive valid local buffers.
    let mut origin = POINT::default();
    let dpi = unsafe {
        if !target_in_foreground(GetForegroundWindow(), hwnd, IsIconic(hwnd) != 0) {
            return Err(CaptureFailure::TargetForeground);
        }
        if GetAncestor(hwnd, GA_ROOT) != hwnd {
            return Err(CaptureFailure::TargetIdentity);
        }
        if GetWindowRect(hwnd, &mut window) == 0 {
            return Err(CaptureFailure::TargetWindowBounds);
        }
        if GetClientRect(hwnd, &mut client) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
            return Err(CaptureFailure::TargetClientBounds);
        }
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut frame as *mut RECT).cast(),
            std::mem::size_of::<RECT>() as u32,
        ) < 0
        {
            return Err(CaptureFailure::TargetFrameBounds);
        }
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL), &mut monitor) == 0 {
            return Err(CaptureFailure::TargetMonitorBounds);
        }
        GetDpiForWindow(hwnd)
    };
    let geometry = Geometry {
        window: window.into(),
        frame: frame.into(),
        client: client.into(),
        client_origin: (origin.x, origin.y),
        monitor: monitor.rcMonitor.into(),
        dpi,
    };
    validate_bounds(geometry)?;
    Ok(geometry)
}

fn validate_bounds(geometry: Geometry) -> Result<(), CaptureFailure> {
    geometry.frame.dimensions()?;
    geometry.client.dimensions()?;
    // GetWindowRect includes invisible resize borders, which may extend beyond
    // a maximized monitor. Validate them without budgeting them as captured pixels.
    if geometry.dpi == 0 {
        return Err(CaptureFailure::TargetDpi);
    }
    if !geometry.window.contains(geometry.frame) {
        return Err(CaptureFailure::TargetWindowBounds);
    }
    // MonitorFromWindow identifies the display with the largest intersection.
    // WGC captures the HWND's surface. A visible frame can straddle a monitor
    // edge without changing the capture source or the required frame dimensions.
    if !geometry.frame.intersection(geometry.monitor).valid() {
        return Err(CaptureFailure::TargetMonitorBounds);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Bounds {
        Bounds {
            left,
            top,
            right,
            bottom,
        }
    }

    fn maximized() -> Geometry {
        Geometry {
            window: rect(-3848, -8, 8, 2168),
            frame: rect(-3840, 0, 0, 2160),
            client: rect(0, 0, 3840, 2160),
            client_origin: (-3840, 0),
            monitor: rect(-3840, 0, 0, 2160),
            dpi: 144,
        }
    }

    #[test]
    fn independent_indicator_can_overlap_or_be_outside_normal_and_maximized_frames() {
        let normal = Geometry {
            window: rect(-1208, 72, -192, 808),
            frame: rect(-1200, 80, -200, 800),
            client: rect(0, 0, 1000, 690),
            ..maximized()
        };
        for target in [normal, maximized()] {
            assert_eq!(validate_bounds(target), Ok(()));
            for bounds in [
                rect(-420, 0, 0, 38),
                rect(-600, 96, -220, 134),
                rect(200, 0, 620, 38),
            ] {
                let indicator = IndicatorObservation {
                    handle: 2,
                    root: 2,
                    owner: 0,
                    pid: 20,
                    bounds,
                };
                assert!(indicator.independent_of(1, 10, 20));
                assert!(
                    !IndicatorObservation {
                        root: 1,
                        ..indicator
                    }
                    .independent_of(1, 10, 20)
                );
                assert!(
                    !IndicatorObservation {
                        owner: 1,
                        ..indicator
                    }
                    .independent_of(1, 10, 20)
                );
                assert!(!indicator.independent_of(2, 10, 20));
                assert!(!indicator.independent_of(1, 20, 20));
                assert!(!indicator.independent_of(1, 10, 21));
            }
        }
    }

    #[test]
    fn geometry_changes_and_disjoint_monitor_frames_are_rejected() {
        let expected = maximized();
        assert_eq!(verify_geometry(expected, expected), Ok(()));
        let resized = Geometry {
            client: rect(0, 0, 3839, 2160),
            ..expected
        };
        let changed_dpi = Geometry {
            dpi: 96,
            ..expected
        };
        let moved = Geometry {
            frame: rect(-3839, 0, 1, 2160),
            ..expected
        };
        for changed in [resized, changed_dpi, moved] {
            assert_eq!(
                verify_geometry(expected, changed),
                Err(CaptureFailure::GeometryChanged)
            );
        }
        assert_eq!(validate_bounds(moved), Ok(()));
        let disjoint = Geometry {
            monitor: rect(1, 0, 3841, 2160),
            ..moved
        };
        assert_eq!(
            validate_bounds(disjoint),
            Err(CaptureFailure::TargetMonitorBounds)
        );
        let invalid_outer = Geometry {
            window: rect(-3830, 0, 8, 2168),
            ..moved
        };
        assert_eq!(
            validate_bounds(invalid_outer),
            Err(CaptureFailure::TargetWindowBounds)
        );
        assert_eq!(
            rect(i32::MIN, 0, 0, 2160).dimensions(),
            Err(CaptureFailure::Limit)
        );
    }

    #[test]
    fn click_marker_uses_client_offset_inside_the_decorated_frame() {
        use showhow_core::{CoordinateSpace, MouseButton, TargetPoint};
        let geometry = Geometry {
            frame: rect(-1200, 80, -200, 800),
            client: rect(0, 0, 980, 680),
            client_origin: (-1190, 110),
            ..maximized()
        };
        let action = Action::Click {
            button: MouseButton::Left,
            point: TargetPoint {
                space: CoordinateSpace::TargetClientPixels,
                x: 200,
                y: 100,
                width: 980,
                height: 680,
                qualification: None,
            },
        };
        assert_eq!(click_marker(geometry, action), Some([210, 130]));
        let clipped = Geometry {
            monitor: rect(-900, 0, 0, 2160),
            ..geometry
        };
        assert_eq!(click_marker(clipped, action), None);
    }

    #[test]
    fn monitor_edge_masks_only_pixels_outside_the_verified_display() {
        let mut rgba = [13, 167, 219, 255].repeat(16);
        mask_outside_monitor(&mut rgba, rect(-1, 0, 3, 4), rect(0, 1, 2, 3), 4);
        for (i, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
            let expected = if (1..3).contains(&(i % 4)) && (1..3).contains(&(i / 4)) {
                [13, 167, 219, 255]
            } else {
                [0, 0, 0, 255]
            };
            assert_eq!(*pixel, expected);
        }
    }

    #[test]
    fn foreground_loss_or_minimized_target_is_rejected() {
        let target = 1usize as HWND;
        assert!(target_in_foreground(target, target, false));
        assert!(!target_in_foreground(2usize as HWND, target, false));
        assert!(!target_in_foreground(target, target, true));
    }

    #[test]
    fn cancellation_before_native_call_releases_reservation_and_skips_capture() {
        struct Gate(Cell<bool>);
        impl CaptureAuthorization for Gate {
            fn check(&self) -> Result<(), CaptureFailure> {
                if self.0.get() {
                    Err(CaptureFailure::Cancelled)
                } else {
                    Ok(())
                }
            }
        }
        let gate = Gate(Cell::new(true));
        let released = Cell::new(false);
        assert_eq!(
            capture_if_authorized(
                &gate,
                || released.set(true),
                || -> Result<(), CaptureFailure> {
                    panic!("cancelled capture reached the native operation")
                }
            ),
            Err(CaptureFailure::Cancelled)
        );
        assert!(released.get());
        gate.0.set(false);
        assert_eq!(
            capture_if_authorized(
                &gate,
                || panic!("valid reservation released early"),
                || Ok(42)
            ),
            Ok(42)
        );
    }

    #[test]
    #[ignore = "requires a foreground synthetic WinForms fixture on an interactive Windows desktop"]
    fn live_wgc_excludes_overlapping_indicator_without_display_affinity() {
        use super::super::{catalog::WindowsRecording, indicator::Indicator};
        use showhow_core::{SessionState, Shortcut, WindowCatalog};
        use std::time::{Duration, Instant};
        use windows_sys::Win32::{
            Graphics::Gdi::UpdateWindow,
            UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_NONE},
        };

        struct Allow;
        impl CaptureAuthorization for Allow {
            fn check(&self) -> Result<(), CaptureFailure> {
                Ok(())
            }
        }
        let pid: u32 = std::env::var("SHOWHOW_CAPTURE_FIXTURE_PID")
            .unwrap()
            .parse()
            .unwrap();
        let catalog = WindowsRecording::default();
        let target = catalog
            .discover()
            .unwrap()
            .into_iter()
            .filter_map(|entry| catalog.resolve(&entry.id).ok())
            .find(|identity| identity.pid == pid)
            .expect("start the repository synthetic fixture");
        let deadline = Instant::now() + Duration::from_secs(12);
        while unsafe { GetForegroundWindow() } != target.hwnd() {
            assert!(Instant::now() < deadline, "focus the synthetic fixture");
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(
            !unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
                .is_null()
        );
        let mut indicator = Indicator::default();
        let overlay: Bounds = indicator
            .show(target.hwnd(), SessionState::Recording, 0)
            .unwrap()
            .into();
        // Remove only the test popup's exclusion to prove HWND isolation
        // independently of this optional Windows preference.
        assert_ne!(
            unsafe { SetWindowDisplayAffinity(indicator.hwnd(), WDA_NONE) },
            0
        );
        unsafe { UpdateWindow(indicator.hwnd()) };

        let target_frame = geometry(target)
            .expect("valid foreground fixture geometry")
            .frame;
        let no_overlap = std::env::var_os("SHOWHOW_CAPTURE_NO_OVERLAP").is_some();
        let target_monitor = geometry(target).unwrap().monitor;
        let left = overlay.left.max(target_frame.left);
        let right = overlay.right.min(target_frame.right);
        let top = overlay.top.max(target_frame.top);
        let bottom = overlay.bottom.min(target_frame.bottom);
        assert_eq!(right > left && bottom > top, !no_overlap);

        let frame = WindowCapture::prepare(
            target,
            Action::Shortcut { key: Shortcut::F8 },
            indicator.hwnd(),
        )
        .unwrap()
        .capture(&Allow)
        .unwrap();
        assert!(indicator.visible());
        let mut samples = vec![(target_frame.left + 100, target_frame.top + 100)];
        if !no_overlap && bottom - top > 30 {
            samples.push(((left + right) / 2, bottom - 2));
        }
        let cross_edge = std::env::var_os("SHOWHOW_CAPTURE_CROSS_EDGE").is_some();
        assert_eq!(!target_monitor.contains(target_frame), cross_edge);
        if cross_edge {
            let y = 100usize;
            let x = (target_monitor.right - target_frame.left) as usize;
            let offset = (y * frame.width as usize + x) * 4;
            assert_eq!(&frame.rgba[offset..offset + 4], &[0, 0, 0, 255]);
        }
        for (x, y) in samples {
            let offset = (((y - target_frame.top) as u32 * frame.width
                + (x - target_frame.left) as u32)
                * 4) as usize;
            let pixel = &frame.rgba[offset..offset + 4];
            for (actual, expected) in pixel.iter().zip([13, 167, 219, 255]) {
                assert!(
                    actual.abs_diff(expected) <= 12,
                    "unexpected synthetic pixel at frame offset ({}, {}): {pixel:?}",
                    x - target_frame.left,
                    y - target_frame.top
                );
            }
        }
        indicator.close().unwrap();
    }
}
