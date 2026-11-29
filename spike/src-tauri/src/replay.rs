use std::{
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use tauri::{Emitter, State, WebviewWindow};
use windows_sys::Win32::UI::{
    HiDpi::GetDpiForWindow,
    Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_F10},
    WindowsAndMessaging::{GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW, WM_HOTKEY},
};

#[derive(Default)]
pub struct Replay(AtomicBool);

struct Active<'a>(&'a AtomicBool);

impl Drop for Active<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct StopHotkey;

impl StopHotkey {
    fn register() -> Result<Self, String> {
        if unsafe { RegisterHotKey(null_mut(), 1, MOD_NOREPEAT, VK_F10.into()) } == 0 {
            return Err("F10 emergency stop unavailable; replay blocked".into());
        }
        Ok(Self)
    }

    fn pressed(&self) -> bool {
        let mut message = MSG::default();
        unsafe { PeekMessageW(&mut message, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 }
    }
}

impl Drop for StopHotkey {
    fn drop(&mut self) {
        unsafe { UnregisterHotKey(null_mut(), 1) };
    }
}

fn geometry(window: &WebviewWindow) -> Result<(i32, i32, u32, u32, u32), String> {
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let size = window.outer_size().map_err(|error| error.to_string())?;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    let dpi = unsafe { GetDpiForWindow(hwnd.0) };
    if dpi == 0 {
        return Err("window DPI unavailable".into());
    }
    Ok((position.x, position.y, size.width, size.height, dpi))
}

#[tauri::command]
pub async fn run_fixture_replay(
    window: WebviewWindow,
    replay: State<'_, Replay>,
    approved: bool,
) -> Result<(), String> {
    if !approved || window.label() != "main" {
        return Err("explicit approval in the test window is required".into());
    }
    if replay.0.swap(true, Ordering::AcqRel) {
        return Err("replay already active".into());
    }
    let _active = Active(&replay.0);
    let initial = geometry(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _probe = crate::windows_probe_lock::DesktopProbeLock::acquire()?;
        let stop = StopHotkey::register()?;
        let hwnd = window.hwnd().map_err(|error| error.to_string())?;
        for step in 1..=3 {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                if stop.pressed() {
                    return Err("Stopped with F10".into());
                }
                if unsafe { GetForegroundWindow() } != hwnd.0 || geometry(&window)? != initial {
                    return Err(
                        "Stopped because the test window lost focus or changed geometry".into(),
                    );
                }
                if Instant::now() >= deadline {
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            // Deliver only the fixture's semantic action to its own WebView.
            window
                .emit_to(window.label(), "fixture-replay-step", step)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}
