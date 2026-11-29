use crate::windows_probe_lock::DesktopProbeLock;
use enigo::{Button, Coordinate, Direction, Enigo, Key, Keyboard, Mouse, Settings};
use std::{
    error::Error,
    io,
    ptr::{null, null_mut},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetProcessDpiAwarenessContext,
        },
        Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_F8, VK_F10},
        WindowsAndMessaging::*,
    },
};

const TITLE: &str = "ShowHow External Input Fixture";
const READ_COUNTER: u32 = WM_APP + 1;
const FIXTURE_INPUT_TAG: usize = 0x5348_4f57;
static CLICKS: AtomicUsize = AtomicUsize::new(0);
static KEYS: AtomicUsize = AtomicUsize::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn target_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        READ_COUNTER => {
            return if w == 0 {
                CLICKS.load(Relaxed)
            } else {
                KEYS.load(Relaxed)
            } as LRESULT;
        }
        WM_LBUTTONDOWN => {
            let count = CLICKS.fetch_add(1, Relaxed) + 1;
            let tagged = unsafe { GetMessageExtraInfo() } as usize == FIXTURE_INPUT_TAG;
            let message_time = unsafe { GetMessageTime() } as u32;
            eprintln!("Target click {count}: fixture_tag={tagged} message_time_ms={message_time}");
        }
        WM_KEYDOWN if w == usize::from(VK_F8) => {
            KEYS.fetch_add(1, Relaxed);
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    let title = wide(&format!(
        "{TITLE} | Clicks: {} | F8: {}",
        CLICKS.load(Relaxed),
        KEYS.load(Relaxed)
    ));
    unsafe { SetWindowTextW(hwnd, title.as_ptr()) };
    0
}

fn set_dpi_awareness() -> Result<(), Box<dyn Error>> {
    if unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}

pub fn target(token: &str) -> Result<(), Box<dyn Error>> {
    set_dpi_awareness()?;
    let class = wide(token);
    let instance = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSW {
        lpfnWndProc: Some(target_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        hbrBackground: (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as _,
        ..Default::default()
    };
    if unsafe { RegisterClassW(&wc) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let title = wide(&format!("{TITLE} | Clicks: 0 | F8: 0"));
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            620,
            400,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    let mut msg = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } {
            -1 => return Err(io::Error::last_os_error().into()),
            0 => return Ok(()),
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

struct Stop;
impl Drop for Stop {
    fn drop(&mut self) {
        unsafe { UnregisterHotKey(null_mut(), 1) };
    }
}

fn stopped() -> bool {
    let mut msg = MSG::default();
    unsafe { PeekMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0 }
}

fn geometry(hwnd: HWND) -> Result<([i32; 4], u32), Box<dyn Error>> {
    let mut rect = RECT::default();
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 || unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err("target geometry unavailable".into());
    }
    Ok(([rect.left, rect.top, rect.right, rect.bottom], dpi))
}

fn counters(hwnd: HWND) -> Result<[usize; 2], Box<dyn Error>> {
    let mut counts = [0; 2];
    for (index, count) in counts.iter_mut().enumerate() {
        if unsafe {
            SendMessageTimeoutW(
                hwnd,
                READ_COUNTER,
                index,
                0,
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                500,
                count,
            )
        } == 0
        {
            return Err("Target counter response unavailable".into());
        }
    }
    Ok(counts)
}

pub fn replay() -> Result<(), Box<dyn Error>> {
    set_dpi_awareness()?;
    println!(
        "Preview: launch a separate ShowHow counter window; inject one left click, then one F8. Type YES to approve."
    );
    let mut approval = String::new();
    io::stdin().read_line(&mut approval)?;
    if approval.trim() != "YES" {
        return Err("Replay not approved".into());
    }
    let _lock = DesktopProbeLock::acquire()?;
    if unsafe { RegisterHotKey(null_mut(), 1, MOD_NOREPEAT, VK_F10.into()) } == 0 {
        return Err("F10 emergency stop unavailable".into());
    }
    let _stop = Stop;
    let token = format!("ShowHowExternalFixture-{}", std::process::id());
    let class = wide(&token);
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .args(["--external-target", &token])
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(12);
    let hwnd = loop {
        if stopped() {
            return Err("Stopped with F10".into());
        }
        if child.try_wait()?.is_some() {
            return Err("External fixture exited".into());
        }
        let hwnd = unsafe { FindWindowW(class.as_ptr(), null()) };
        if !hwnd.is_null() && unsafe { GetForegroundWindow() } == hwnd {
            break hwnd;
        }
        if Instant::now() >= deadline {
            return Err("External fixture did not get focus".into());
        }
        thread::sleep(Duration::from_millis(25));
    };
    let initial = geometry(hwnd)?;
    let baseline = counters(hwnd)?;
    println!(
        "Target-observed baseline: clicks={} f8={}",
        baseline[0], baseline[1]
    );
    if baseline != [0, 0] {
        return Err("Counter baseline changed before replay; retry hands-free".into());
    }
    let guard = || -> Result<(), Box<dyn Error>> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if stopped() {
            return Err("Stopped with F10".into());
        }
        if pid != child.id() || unsafe { FindWindowW(class.as_ptr(), null()) } != hwnd {
            return Err("Stopped because target identity changed".into());
        }
        let current = geometry(hwnd)?;
        if current != initial {
            return Err(format!(
                "Stopped because target geometry changed: initial={initial:?}, current={current:?}"
            )
            .into());
        }
        if unsafe { GetForegroundWindow() } != hwnd {
            return Err("Stopped because target focus changed".into());
        }
        Ok(())
    };
    let delay = || -> Result<(), Box<dyn Error>> {
        for _ in 0..120 {
            guard()?;
            thread::sleep(Duration::from_millis(25));
        }
        guard()
    };
    println!("REPLAY ACTIVE. F10 stops. Click in about 3 seconds; F8 about 3 seconds later.");
    let run = || -> Result<(), Box<dyn Error>> {
        let mut enigo = Enigo::new(&Settings {
            windows_dw_extra_info: Some(FIXTURE_INPUT_TAG),
            ..Settings::default()
        })?;
        delay()?;
        let [left, top, right, bottom] = initial.0;
        let point = POINT {
            x: left + (right - left) / 2,
            y: top + (bottom - top) / 2,
        };
        if unsafe { WindowFromPoint(point) } != hwnd {
            return Err("Click point is obscured".into());
        }
        guard()?;
        enigo.move_mouse(point.x, point.y, Coordinate::Abs)?;
        guard()?;
        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) } == 0
            || cursor.x.abs_diff(point.x) > 2
            || cursor.y.abs_diff(point.y) > 2
            || unsafe { WindowFromPoint(cursor) } != hwnd
        {
            return Err("Cursor no longer over the target point".into());
        }
        guard()?;
        enigo.button(Button::Left, Direction::Click)?;
        println!("Left click injected");
        delay()?;
        guard()?;
        enigo.key(Key::F8, Direction::Click)?;
        println!("F8 injected");
        Ok(())
    };
    let result = run();
    // Input is queued independently of SendMessageTimeoutW. Give the fixture
    // time to dispatch it before asking the receiving process for its totals.
    let deadline = Instant::now() + Duration::from_secs(1);
    let observed = loop {
        let observed = counters(hwnd);
        if matches!(observed, Ok([1, 1])) || observed.is_err() || Instant::now() >= deadline {
            break observed;
        }
        thread::sleep(Duration::from_millis(25));
    };
    match &observed {
        Ok([clicks, f8]) => println!("Target-observed final: clicks={clicks} f8={f8}"),
        Err(error) => eprintln!("{error}"),
    }
    result?;
    if observed? != [1, 1] {
        return Err("Replay counter verification failed; expected clicks=1 f8=1".into());
    }
    Ok(())
}
