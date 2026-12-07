use showhow_core::{AppError, SessionState};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    System::SystemServices::{SS_CENTER, SS_CENTERIMAGE},
    UI::WindowsAndMessaging::*,
};
use windows_sys::core::w;

#[derive(Default)]
pub(super) struct Indicator {
    window: HWND,
    bounds: RECT,
}

impl Indicator {
    pub fn hwnd(&self) -> HWND {
        self.window
    }
    pub fn visible(&self) -> bool {
        // The HWND belongs to this worker. A null or hidden window is not ready.
        !self.window.is_null() && unsafe { IsWindowVisible(self.window) != 0 }
    }

    pub fn show(
        &mut self,
        target: HWND,
        state: SessionState,
        count: usize,
    ) -> Result<RECT, AppError> {
        let phase = match state {
            SessionState::Recording => "Recording",
            SessionState::Paused => "Paused",
            _ => return Err(AppError::INDICATOR),
        };
        let text: Vec<u16> = format!("ShowHow  |  {phase}  |  {count} actions  |  F9 to stop")
            .encode_utf16()
            .chain([0])
            .collect();
        if self.window.is_null() {
            self.create(target)?;
        }
        // The built-in STATIC class paints this fixed status text on the owning thread.
        if unsafe { SetWindowTextW(self.window, text.as_ptr()) } == 0 || !self.visible() {
            return Err(AppError::INDICATOR);
        }
        Ok(self.bounds)
    }

    fn create(&mut self, target: HWND) -> Result<(), AppError> {
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // All resources are thread-affine and all pointers are valid during these calls.
        unsafe {
            let display = MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(display, &mut monitor) == 0 {
                return Err(AppError::INDICATOR);
            }
            let width = 420.min(monitor.rcWork.right - monitor.rcWork.left);
            let height = 38;
            let left = monitor.rcWork.right - width;
            let top = monitor.rcWork.top;
            self.window = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!("ShowHow recording status"),
                WS_POPUP | WS_BORDER | WS_DISABLED | SS_CENTER | SS_CENTERIMAGE,
                left,
                top,
                width,
                height,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            if self.window.is_null() {
                return Err(AppError::INDICATOR);
            }
            // Best effort for desktop-wide capture tools. ShowHow verifies its own HWND capture boundary separately.
            SetWindowDisplayAffinity(self.window, WDA_EXCLUDEFROMCAPTURE);
            if SetLayeredWindowAttributes(self.window, 0, 255, LWA_ALPHA) == 0
                || SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    left,
                    top,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                ) == 0
                || GetWindowRect(self.window, &mut self.bounds) == 0
            {
                return Err(AppError::INDICATOR);
            }
        }
        Ok(())
    }

    pub fn stopping(&self) {
        if self.visible() {
            // A teardown retry must not display a stale Recording label.
            unsafe { SetWindowTextW(self.window, w!("ShowHow  |  Stopping")) };
        }
    }

    pub fn close(&mut self) -> Result<(), AppError> {
        // DestroyWindow must run on the same worker that created the indicator.
        if !self.window.is_null() && unsafe { DestroyWindow(self.window) } == 0 {
            return Err(AppError::CLEANUP);
        }
        self.window = null_mut();
        Ok(())
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
