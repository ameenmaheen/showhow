use showhow_core::{
    ReplayDispatch, ReplayError, ReplayInput, ReplayInputEdge, ReplayInputExpectation,
    ReplayIntervention, ReplayMonitorEvent, ReplayMonitorPhase, ReplayPointerExpectation, TargetId,
};
use std::{
    cell::{Cell, RefCell},
    num::NonZeroUsize,
    ptr::{null, null_mut},
    sync::Arc,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{COLOR_WINDOW, ClientToScreen},
        System::{
            LibraryLoader::GetModuleHandleW, RemoteDesktop::*, Threading::GetCurrentThreadId,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    w,
};

mod display;
use super::catalog::{ExternalReplayTarget, TargetProcess};
use display::{DisplayConfiguration, observe_configuration};

pub const RECEIVER_TARGET: &str = "showhow-controlled-receiver";
const RECEIVER_CLASS: windows_sys::core::PCWSTR = w!("ShowHowControlledReplayReceiver");
const DEADLINE: Duration = Duration::from_millis(300);
const DISPLAY_POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
struct Geometry {
    origin: (i32, i32),
    size: (i32, i32),
    dpi: u32,
}

struct Monitor {
    #[cfg(test)]
    physical_f10: u16,
    latch: Arc<ReplayIntervention>,
    phase: ReplayMonitorPhase,
    pointer: Option<ReplayPointerExpectation>,
    pair: Option<ReplayInputExpectation>,
    receipt: Option<ReplayInputExpectation>,
    observed: u8,
    delivered: u8,
    receiver_mismatch: bool,
    clicks: u16,
    shortkeys: u16,
    receiver_clicks: u16,
    receiver_f8: u16,
    #[cfg(test)]
    first_unexpected_input: Option<ReplayMonitorEvent>,
}

thread_local! {
    static MONITOR: RefCell<Option<Monitor>> = const { RefCell::new(None) };
    static WATCHED_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
}

unsafe extern "system" fn target_destroyed(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if !hwnd.is_null() && object == OBJID_WINDOW && child == 0 && WATCHED_WINDOW.get() == hwnd {
        observe(ReplayMonitorEvent::TargetIdentityOrGeometryChanged);
    }
}

fn observe(event: ReplayMonitorEvent) {
    MONITOR.with_borrow(|slot| {
        if let Some(m) = slot {
            m.latch.observe(m.phase, event);
        }
    });
}

fn observed_input(
    injected: bool,
    tag: usize,
    edge: Option<ReplayInputEdge>,
    physical: ReplayMonitorEvent,
) {
    MONITOR.with_borrow_mut(|slot| {
        let Some(m) = slot else { return };
        let event = if injected {
            match (m.pointer.as_mut(), m.pair.as_mut(), edge) {
                (Some(pointer), _, Some(ReplayInputEdge::PointerMoved { x, y })) => {
                    pointer.classify_injected(tag, x, y)
                }
                (_, Some(pair), edge) => pair.classify_injected(tag, edge),
                _ => ReplayMonitorEvent::ExternalSyntheticInput,
            }
        } else {
            physical
        };
        if event == ReplayMonitorEvent::ExpectedReplayInput {
            m.observed = m.observed.saturating_add(1);
        }
        #[cfg(test)]
        if m.phase == ReplayMonitorPhase::Dispatching
            && event != ReplayMonitorEvent::ExpectedReplayInput
            && m.first_unexpected_input.is_none()
        {
            m.first_unexpected_input = Some(event);
        }
        m.latch.observe(m.phase, event);
    });
}

unsafe extern "system" fn keyboard(code: i32, message: WPARAM, raw: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // A low-level hook supplies a KBDLLHOOKSTRUCT for HC_ACTION.
        let key = unsafe { &*(raw as *const KBDLLHOOKSTRUCT) };
        let injected = key.flags & LLKHF_INJECTED != 0;
        let up = key.flags & LLKHF_UP != 0;
        if !injected && key.vkCode == u32::from(VK_F10) && !up {
            #[cfg(test)]
            MONITOR.with_borrow_mut(|slot| {
                if let Some(monitor) = slot {
                    monitor.physical_f10 = monitor.physical_f10.saturating_add(1);
                }
            });
            observe(ReplayMonitorEvent::EmergencyStop);
        }
        let edge = (key.vkCode == u32::from(VK_F8)).then_some(if up {
            ReplayInputEdge::F8Up
        } else {
            ReplayInputEdge::F8Down
        });
        observed_input(
            injected,
            key.dwExtraInfo,
            edge,
            ReplayMonitorEvent::Keyboard,
        );
    }
    // Always pass input along, including F10.
    unsafe { CallNextHookEx(null_mut(), code, message, raw) }
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, raw: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // A low-level hook supplies an MSLLHOOKSTRUCT for HC_ACTION.
        let event = unsafe { &*(raw as *const MSLLHOOKSTRUCT) };
        let (edge, physical) = match message as u32 {
            WM_MOUSEMOVE => (
                Some(ReplayInputEdge::PointerMoved {
                    x: event.pt.x,
                    y: event.pt.y,
                }),
                ReplayMonitorEvent::MouseMoved,
            ),
            WM_LBUTTONDOWN => (
                Some(ReplayInputEdge::LeftDown),
                ReplayMonitorEvent::MouseButton,
            ),
            WM_LBUTTONUP => (
                Some(ReplayInputEdge::LeftUp),
                ReplayMonitorEvent::MouseButton,
            ),
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => (None, ReplayMonitorEvent::MouseWheel),
            _ => (None, ReplayMonitorEvent::MouseButton),
        };
        observed_input(
            event.flags & LLMHF_INJECTED != 0,
            event.dwExtraInfo,
            edge,
            physical,
        );
    }
    unsafe { CallNextHookEx(null_mut(), code, message, raw) }
}

unsafe extern "system" fn receiver(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_WTSSESSION_CHANGE if wparam == WTS_SESSION_LOCK as usize => {
            observe(ReplayMonitorEvent::DesktopLocked)
        }
        WM_POWERBROADCAST if wparam == PBT_APMSUSPEND as usize => {
            observe(ReplayMonitorEvent::Suspend)
        }
        WM_ACTIVATE if wparam & 0xffff == 0 => observe(ReplayMonitorEvent::TargetFocusChanged),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE | WM_DEVICECHANGE => {
            observe(ReplayMonitorEvent::DisplayChanged)
        }
        WM_MOVE | WM_SIZE | WM_DESTROY => {
            observe(ReplayMonitorEvent::TargetIdentityOrGeometryChanged)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_KEYDOWN | WM_KEYUP => {
            // Correlate delivery at the receiver, not merely at the global hook.
            let tag = unsafe { GetMessageExtraInfo() } as usize;
            MONITOR.with_borrow_mut(|slot| {
                let Some(m) = slot else { return };
                match msg {
                    WM_LBUTTONDOWN => m.receiver_clicks = m.receiver_clicks.saturating_add(1),
                    WM_KEYDOWN if wparam == usize::from(VK_F8) => {
                        m.receiver_f8 = m.receiver_f8.saturating_add(1);
                    }
                    _ => {}
                }
                if m.phase != ReplayMonitorPhase::Dispatching {
                    return;
                }
                if let Some(receipt) = &mut m.receipt {
                    let edge = match msg {
                        WM_LBUTTONDOWN => Some(ReplayInputEdge::LeftDown),
                        WM_LBUTTONUP => Some(ReplayInputEdge::LeftUp),
                        WM_KEYDOWN if wparam == usize::from(VK_F8) => Some(ReplayInputEdge::F8Down),
                        WM_KEYUP if wparam == usize::from(VK_F8) => Some(ReplayInputEdge::F8Up),
                        _ => None,
                    };
                    let event = receipt.classify_injected(tag, edge);
                    if event == ReplayMonitorEvent::ExpectedReplayInput {
                        m.delivered = m.delivered.saturating_add(1);
                        match edge {
                            Some(ReplayInputEdge::LeftDown) => m.clicks += 1,
                            Some(ReplayInputEdge::F8Down) => m.shortkeys += 1,
                            _ => {}
                        }
                    } else {
                        m.receiver_mismatch = true;
                        m.latch.observe(m.phase, event);
                    }
                }
            });
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub struct WindowsReplay {
    hwnd: HWND,
    external: Option<(ExternalReplayTarget, TargetProcess, TargetId)>,
    lifetime_hook: HWINEVENTHOOK,
    keyboard: HHOOK,
    mouse: HHOOK,
    subscribed: bool,
    geometry: Geometry,
    display: Option<DisplayConfiguration>,
    next_display_poll: Cell<Instant>,
    tag: usize,
}

impl WindowsReplay {
    pub fn open(latch: Arc<ReplayIntervention>, seed: usize) -> Result<Self, ReplayError> {
        Self::open_target(latch, seed, None)
    }

    pub fn open_external(
        latch: Arc<ReplayIntervention>,
        seed: usize,
        target: ExternalReplayTarget,
        id: TargetId,
    ) -> Result<Self, ReplayError> {
        let process = target.open().map_err(|_| ReplayError::TargetChanged)?;
        Self::open_target(latch, seed, Some((target, process, id)))
    }

    fn open_target(
        latch: Arc<ReplayIntervention>,
        seed: usize,
        external: Option<(ExternalReplayTarget, TargetProcess, TargetId)>,
    ) -> Result<Self, ReplayError> {
        let mut device = Self {
            hwnd: null_mut(),
            external,
            lifetime_hook: null_mut(),
            keyboard: null_mut(),
            mouse: null_mut(),
            subscribed: false,
            geometry: Geometry {
                origin: (0, 0),
                size: (0, 0),
                dpi: 0,
            },
            display: None,
            next_display_poll: Cell::new(Instant::now() + DISPLAY_POLL_INTERVAL),
            tag: seed,
        };
        // All resources belong to this dedicated Windows message-pump thread.
        unsafe {
            if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_null() {
                return Err(ReplayError::TargetChanged);
            }
            let module = GetModuleHandleW(null());
            if module.is_null() {
                return Err(ReplayError::InvalidState);
            }
            let class = WNDCLASSW {
                lpfnWndProc: Some(receiver),
                hInstance: module,
                lpszClassName: RECEIVER_CLASS,
                hbrBackground: (COLOR_WINDOW + 1) as _,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(ReplayError::InvalidState);
            }
            device.hwnd = CreateWindowExW(
                0,
                RECEIVER_CLASS,
                w!("ShowHow controlled replay receiver · F10 stops"),
                WS_OVERLAPPEDWINDOW,
                40,
                80,
                680,
                410,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if device.hwnd.is_null() {
                return Err(ReplayError::InvalidState);
            }
            if device.external.is_none() {
                ShowWindow(device.hwnd, SW_SHOWNOACTIVATE);
            }
            device.geometry = device.target_geometry()?;
            device.display = Some(DisplayConfiguration::read(device.target_window())?);
            device.subscribed =
                WTSRegisterSessionNotification(device.hwnd, NOTIFY_FOR_THIS_SESSION) != 0;
            device.keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0);
            device.mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
            if let Some((target, _, _)) = &device.external {
                let (pid, thread) = target.thread_identity();
                device.lifetime_hook = SetWinEventHook(
                    EVENT_OBJECT_DESTROY,
                    EVENT_OBJECT_DESTROY,
                    null_mut(),
                    Some(target_destroyed),
                    pid,
                    thread,
                    WINEVENT_OUTOFCONTEXT,
                );
                if device.lifetime_hook.is_null() {
                    return Err(ReplayError::InvalidState);
                }
                WATCHED_WINDOW.set(target.hwnd());
            }
        }
        if !device.subscribed || device.keyboard.is_null() || device.mouse.is_null() {
            return Err(ReplayError::InvalidState);
        }
        MONITOR.with_borrow_mut(|slot| {
            *slot = Some(Monitor {
                latch,
                phase: ReplayMonitorPhase::Interactive,
                pointer: None,
                pair: None,
                receipt: None,
                observed: 0,
                delivered: 0,
                receiver_mismatch: false,
                clicks: 0,
                shortkeys: 0,
                receiver_clicks: 0,
                receiver_f8: 0,
                #[cfg(test)]
                physical_f10: 0,
                #[cfg(test)]
                first_unexpected_input: None,
            });
        });
        Ok(device)
    }

    pub fn poll(&self) {
        // Bounded pump work, including when IPC is stalled.
        for _ in 0..128 {
            let mut message = MSG::default();
            unsafe {
                if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if message.message == WM_QUIT {
                    observe(ReplayMonitorEvent::MonitoringFailed);
                    break;
                }
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if self.target_geometry().ok() != Some(self.geometry) {
            observe(ReplayMonitorEvent::TargetIdentityOrGeometryChanged);
        }
        if Instant::now() >= self.next_display_poll.get() {
            let _ = self.verify_display();
        }
    }

    fn verify_display(&self) -> Result<(), ReplayError> {
        self.next_display_poll
            .set(Instant::now() + DISPLAY_POLL_INTERVAL);
        let expected = self.display.ok_or(ReplayError::TargetChanged)?;
        if let Some(event) =
            observe_configuration(expected, DisplayConfiguration::read(self.target_window()))
        {
            observe(event);
            return Err(ReplayError::Interrupted("display_change"));
        }
        Ok(())
    }

    pub fn ready_to_dispatch(&self) -> bool {
        let target = self.target_window();
        if unsafe { GetForegroundWindow() } != target {
            return false;
        }
        #[cfg(test)]
        if self
            .external
            .as_ref()
            .is_some_and(|(target, _, _)| target.is_fixture())
        {
            return true;
        }
        self.external.is_none() || excel_sheet_focus(target)
    }

    fn target_window(&self) -> HWND {
        self.external
            .as_ref()
            .map_or(self.hwnd, |(target, _, _)| target.hwnd())
    }

    fn target_geometry(&self) -> Result<Geometry, ReplayError> {
        match &self.external {
            Some((target, process, _)) if process.alive() && target.validate() => {
                client_geometry(target.hwnd())
            }
            Some(_) => Err(ReplayError::TargetChanged),
            None => geometry(self.hwnd),
        }
    }

    pub fn ready_for_handoff(&self) -> bool {
        self.ready_to_dispatch() && !(1..=254).any(|vk| unsafe { GetAsyncKeyState(vk) } < 0)
    }

    fn guard(
        &self,
        point: Option<POINT>,
        intervention: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        self.poll();
        intervention.check()?;
        // The receiver HWND is created and retained by this worker. No client HWND is used.
        if !self.ready_to_dispatch()
            || unsafe { IsIconic(self.target_window()) != 0 }
            || self.target_geometry()? != self.geometry
        {
            return Err(ReplayError::TargetChanged);
        }
        if let Some(point) = point {
            let hit = unsafe { WindowFromPoint(point) };
            if hit.is_null() || unsafe { GetAncestor(hit, GA_ROOT) } != self.hwnd {
                return Err(ReplayError::TargetChanged);
            }
        }
        // Refuse any currently held physical input, including modifiers and mouse buttons.
        if (1..=254).any(|vk| unsafe { GetAsyncKeyState(vk) } < 0) {
            return Err(ReplayError::HeldInput);
        }
        if !self.ready_to_dispatch() {
            return Err(ReplayError::TargetChanged);
        }
        intervention.check()
    }

    fn next_tag(&mut self) -> Result<NonZeroUsize, ReplayError> {
        self.tag = self.tag.checked_add(1).ok_or(ReplayError::InvalidState)?;
        NonZeroUsize::new(self.tag).ok_or(ReplayError::InvalidState)
    }

    fn wait_for_counts(
        &self,
        hooked: u8,
        delivered: u8,
        point: Option<POINT>,
        latch: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        let deadline = Instant::now() + DEADLINE;
        loop {
            self.poll();
            let counts = MONITOR.with_borrow(|slot| {
                slot.as_ref()
                    .map(|m| (m.observed, m.delivered, m.receiver_mismatch))
            });
            if counts.is_some_and(|(_, _, mismatch)| mismatch) {
                return Err(ReplayError::ReceiverMismatch);
            }
            latch.check()?;
            if !self.ready_to_dispatch() {
                return Err(ReplayError::TargetChanged);
            }
            if counts == Some((hooked, delivered, false)) {
                if let Some(point) = point {
                    let mut cursor = POINT::default();
                    if unsafe { GetCursorPos(&mut cursor) } == 0
                        || (cursor.x, cursor.y) != (point.x, point.y)
                    {
                        return Err(ReplayError::UncertainDelivery);
                    }
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(delivery_timeout(
                    counts.map(|(observed, _, _)| observed),
                    hooked,
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

impl ReplayDispatch for WindowsReplay {
    fn dispatch_once(
        &mut self,
        target: &TargetId,
        input: ReplayInput,
        latch: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        let allowed = match &self.external {
            Some((_, _, id)) => id == target && input == ReplayInput::F8,
            None => target.0 == RECEIVER_TARGET,
        };
        if !allowed {
            return Err(ReplayError::TargetChanged);
        }
        MONITOR.with_borrow_mut(|slot| {
            if let Some(m) = slot {
                m.phase = ReplayMonitorPhase::Dispatching;
            }
        });
        let result = self.dispatch(input, latch);
        MONITOR.with_borrow_mut(|slot| {
            if let Some(m) = slot {
                m.phase = ReplayMonitorPhase::Interactive;
                m.pointer = None;
                m.pair = None;
                m.receipt = None;
                m.receiver_mismatch = false;
            }
        });
        result
    }
}

impl WindowsReplay {
    fn dispatch(
        &mut self,
        input: ReplayInput,
        latch: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        let point = match input {
            ReplayInput::F8 => None,
            ReplayInput::LeftClick(client) => {
                if (client.width, client.height) != self.geometry.size
                    || !(0..client.width).contains(&client.x)
                    || !(0..client.height).contains(&client.y)
                {
                    return Err(ReplayError::TargetChanged);
                }
                Some(POINT {
                    x: self.geometry.origin.0 + client.x,
                    y: self.geometry.origin.1 + client.y,
                })
            }
        };
        self.guard(point, latch)?;
        if let Some(pos) = point {
            let mut cursor = POINT::default();
            if unsafe { GetCursorPos(&mut cursor) } == 0 {
                return Err(ReplayError::TargetChanged);
            }
            if (cursor.x, cursor.y) != (pos.x, pos.y) {
                let tag = self.next_tag()?;
                let size = self.display.ok_or(ReplayError::TargetChanged)?.size;
                let movement = absolute_move(pos, size, tag.get())?;
                MONITOR.with_borrow_mut(|slot| {
                    if let Some(m) = slot {
                        m.observed = 0;
                        m.delivered = 0;
                        m.pointer = Some(ReplayPointerExpectation::new(tag, pos.x, pos.y));
                    }
                });
                self.verify_display()?;
                self.guard(point, latch)?;
                if submit(&[movement]) != 1 {
                    return Err(ReplayError::SubmissionRejected);
                }
                self.wait_for_counts(1, 0, point, latch)?;
            }
        }
        let tag = self.next_tag()?;
        let pair = input_pair(input, tag.get());
        MONITOR.with_borrow_mut(|slot| {
            if let Some(m) = slot {
                m.observed = 0;
                m.delivered = 0;
                m.pointer = None;
                m.pair = Some(ReplayInputExpectation::new(tag, input));
                m.receipt = self
                    .external
                    .is_none()
                    .then(|| ReplayInputExpectation::new(tag, input));
            }
        });
        self.verify_display()?;
        self.guard(point, latch)?;
        if let Some(point) = point {
            let mut cursor = POINT::default();
            if unsafe { GetCursorPos(&mut cursor) } == 0
                || (cursor.x, cursor.y) != (point.x, point.y)
            {
                return Err(ReplayError::TargetChanged);
            }
        }
        latch.check()?;
        submit_pair(&pair, submit)?;
        self.wait_for_counts(2, if self.external.is_some() { 0 } else { 2 }, None, latch)
    }
}

fn submit(events: &[INPUT]) -> u32 {
    // Only internal fixed, initialized arrays reach SendInput.
    unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    }
}

fn submit_pair(
    pair: &[INPUT; 2],
    mut send: impl FnMut(&[INPUT]) -> u32,
) -> Result<(), ReplayError> {
    match send(pair) {
        2 => Ok(()),
        1 => {
            // The first event was a down. Attempt only its corresponding up.
            let _ = send(&pair[1..]);
            Err(ReplayError::SubmissionPartial)
        }
        _ => Err(ReplayError::SubmissionRejected),
    }
}

fn delivery_timeout(observed: Option<u8>, expected: u8) -> ReplayError {
    if observed == Some(expected) {
        ReplayError::ReceiverTimeout
    } else {
        ReplayError::HookTimeout
    }
}

fn geometry(hwnd: HWND) -> Result<Geometry, ReplayError> {
    let mut pid = 0;
    if unsafe { GetWindowThreadProcessId(hwnd, &mut pid) != GetCurrentThreadId() }
        || pid != std::process::id()
    {
        return Err(ReplayError::TargetChanged);
    }
    client_geometry(hwnd)
}

fn client_geometry(hwnd: HWND) -> Result<Geometry, ReplayError> {
    let mut origin = POINT::default();
    let mut rect = RECT::default();
    unsafe {
        if GetAncestor(hwnd, GA_ROOT) != hwnd
            || IsWindowVisible(hwnd) == 0
            || GetClientRect(hwnd, &mut rect) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
        {
            return Err(ReplayError::TargetChanged);
        }
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return Err(ReplayError::TargetChanged);
        }
        Ok(Geometry {
            origin: (origin.x, origin.y),
            size: (rect.right, rect.bottom),
            dpi,
        })
    }
}

fn excel_sheet_focus(hwnd: HWND) -> bool {
    let mut pid = 0;
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let mut class = [0u16; 32];
    // The worksheet must own keyboard focus. Dialogs, menus and other panes
    // are outside the qualified context even when the workbook is foreground.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, &mut pid);
        if thread == 0
            || GetGUIThreadInfo(thread, &mut info) == 0
            || info.hwndActive != hwnd
            || info.hwndFocus.is_null()
            || GetAncestor(info.hwndFocus, GA_ROOT) != hwnd
            || !info.hwndCapture.is_null()
            || info.flags != 0
        {
            return false;
        }
        let mut focus_pid = 0;
        GetWindowThreadProcessId(info.hwndFocus, &mut focus_pid) == thread
            && focus_pid == pid
            && GetClassNameW(info.hwndFocus, class.as_mut_ptr(), class.len() as i32) == 6
            && class[..6].iter().copied().eq("EXCEL7".encode_utf16())
    }
}

fn mouse_input(flags: u32, dx: i32, dy: i32, tag: usize) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                dwFlags: flags,
                dwExtraInfo: tag,
                ..Default::default()
            },
        },
    }
}

fn absolute_move(
    point: POINT,
    (width, height): (i32, i32),
    tag: usize,
) -> Result<INPUT, ReplayError> {
    if !(0..width).contains(&point.x)
        || !(0..height).contains(&point.y)
        || width > 65_536
        || height > 65_536
    {
        return Err(ReplayError::TargetChanged);
    }
    let normalize = |value: i32, size: i32| {
        ((i64::from(value) * 65_536 + i64::from(size) - 1) / i64::from(size)) as i32
    };
    Ok(mouse_input(
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
        normalize(point.x, width),
        normalize(point.y, height),
        tag,
    ))
}

fn input_pair(input: ReplayInput, tag: usize) -> [INPUT; 2] {
    match input {
        ReplayInput::LeftClick(_) => [
            mouse_input(MOUSEEVENTF_LEFTDOWN, 0, 0, tag),
            mouse_input(MOUSEEVENTF_LEFTUP, 0, 0, tag),
        ],
        ReplayInput::F8 => [0, KEYEVENTF_KEYUP].map(|flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_F8,
                    dwFlags: flags,
                    dwExtraInfo: tag,
                    ..Default::default()
                },
            },
        }),
    }
}

impl Drop for WindowsReplay {
    fn drop(&mut self) {
        MONITOR.with_borrow_mut(|slot| *slot = None);
        unsafe {
            if !self.lifetime_hook.is_null() {
                WATCHED_WINDOW.set(null_mut());
                UnhookWinEvent(self.lifetime_hook);
            }
            if !self.keyboard.is_null() {
                UnhookWindowsHookEx(self.keyboard);
            }
            if !self.mouse.is_null() {
                UnhookWindowsHookEx(self.mouse);
            }
            if self.subscribed {
                WTSUnRegisterSessionNotification(self.hwnd);
            }
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use showhow_core::{CoordinateSpace, TargetPoint};

    #[test]
    #[ignore = "separate process for the external replay desktop test"]
    fn external_replay_fixture_child() {
        assert!(std::env::var_os("SHOWHOW_TEST_EXTERNAL_FIXTURE").is_some());
        let receiver = WindowsReplay::open(Arc::new(ReplayIntervention::default()), 10).unwrap();
        let counts = || {
            MONITOR.with_borrow(|slot| {
                let monitor = slot.as_ref().unwrap();
                (monitor.receiver_clicks, monitor.receiver_f8)
            })
        };
        let timeout = Instant::now() + Duration::from_secs(25);
        while counts().1 == 0 && Instant::now() < timeout {
            receiver.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let settle = Instant::now() + Duration::from_millis(500);
        while Instant::now() < settle {
            receiver.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counts(), (0, 1));
    }

    #[test]
    #[ignore = "requires the interactive Windows desktop and focus on its synthetic fixture"]
    fn live_external_fixture_exact_counts() {
        use showhow_core::SessionLock;
        let mut lease = super::super::WindowsSessionLock.acquire().unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["external_replay_fixture_child", "--ignored", "--nocapture"])
            .env("SHOWHOW_TEST_EXTERNAL_FIXTURE", "1")
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let hwnd = loop {
            let hwnd = unsafe { FindWindowW(RECEIVER_CLASS, null()) };
            let mut pid = 0;
            if !hwnd.is_null()
                && unsafe { GetWindowThreadProcessId(hwnd, &mut pid) } != 0
                && pid == child.id()
            {
                break hwnd;
            }
            if Instant::now() >= deadline {
                assert!(
                    child.wait().unwrap().success(),
                    "external fixture never became available"
                );
                panic!("external fixture window missing");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let target = ExternalReplayTarget::fixture(hwnd).unwrap();
        let latch = Arc::new(ReplayIntervention::default());
        let id = TargetId("fixture-external".into());
        let mut replay =
            WindowsReplay::open_external(Arc::clone(&latch), 100, target, id.clone()).unwrap();
        // Standalone test only. Production requires user-controlled focus restoration.
        unsafe {
            SetForegroundWindow(hwnd);
        }
        while !replay.ready_for_handoff() && Instant::now() < deadline {
            replay.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            replay.ready_for_handoff(),
            "focus the external fixture window"
        );
        replay.dispatch_once(&id, ReplayInput::F8, &latch).unwrap();
        assert!(
            child.wait().unwrap().success(),
            "external fixture must count one F8 and no clicks"
        );
        replay.poll();
        assert!(matches!(
            latch.check(),
            Err(ReplayError::Interrupted("geometry_change"))
        ));
        drop(replay);
        lease.release().unwrap();
    }

    #[test]
    fn timeout_diagnostics_separate_hook_and_receipt_stages() {
        assert_eq!(delivery_timeout(Some(0), 2), ReplayError::HookTimeout);
        assert_eq!(delivery_timeout(Some(1), 2), ReplayError::HookTimeout);
        assert_eq!(delivery_timeout(Some(2), 2), ReplayError::ReceiverTimeout);
        assert_eq!(delivery_timeout(None, 2), ReplayError::HookTimeout);
    }

    #[test]
    #[ignore = "requires an interactive display and the controlled receiver"]
    fn live_display_notifications_cancel_unchanged_receiver() {
        use showhow_core::SessionLock;
        let _lease = super::super::WindowsSessionLock.acquire().unwrap();
        for message in [
            WM_DISPLAYCHANGE,
            WM_DPICHANGED,
            WM_SETTINGCHANGE,
            WM_DEVICECHANGE,
        ] {
            let latch = Arc::new(ReplayIntervention::default());
            let mut receiver = WindowsReplay::open(Arc::clone(&latch), 0x50012).unwrap();
            let before = geometry(receiver.hwnd).unwrap();
            let mut rect = RECT::default();
            // Synthetic notification to our own window. No OS setting is changed.
            unsafe {
                assert_ne!(GetWindowRect(receiver.hwnd, &mut rect), 0);
                let detail = if message == WM_DPICHANGED {
                    (&rect as *const RECT) as LPARAM
                } else {
                    0
                };
                SendMessageW(receiver.hwnd, message, 0, detail);
            }
            assert!(geometry(receiver.hwnd).unwrap() == before);
            assert!(matches!(latch.check(), Err(ReplayError::Interrupted(_))));
            assert!(matches!(
                receiver.dispatch_once(&TargetId(RECEIVER_TARGET.into()), ReplayInput::F8, &latch),
                Err(ReplayError::Interrupted(_))
            ));
        }
    }

    #[test]
    #[ignore = "use SHOWHOW_TEST_REPLAY_INTERVENTION with the controlled receiver"]
    fn live_unexpected_input_latches_before_submission() {
        use showhow_core::SessionLock;
        let _lease = super::super::WindowsSessionLock.acquire().unwrap();
        let scenario = std::env::var("SHOWHOW_TEST_REPLAY_INTERVENTION").unwrap();
        let expected = match scenario.as_str() {
            "move" => ReplayMonitorEvent::MouseMoved,
            "click" => ReplayMonitorEvent::MouseButton,
            "wheel" => ReplayMonitorEvent::MouseWheel,
            "key" => ReplayMonitorEvent::Keyboard,
            "external" => ReplayMonitorEvent::ExternalSyntheticInput,
            _ => panic!("unknown controlled intervention scenario"),
        };
        let latch = Arc::new(ReplayIntervention::default());
        let mut receiver = WindowsReplay::open(Arc::clone(&latch), 0x61234).unwrap();
        // Test fixture only. Normal product execution never requests focus.
        unsafe {
            SetForegroundWindow(receiver.hwnd);
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        while !receiver.ready_to_dispatch() {
            assert!(Instant::now() < deadline, "focus the controlled receiver");
            receiver.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        let ready = Instant::now() + Duration::from_secs(2);
        while Instant::now() < ready {
            receiver.poll();
            std::thread::sleep(Duration::from_millis(8));
        }
        receiver.guard(None, &latch).unwrap();
        MONITOR
            .with_borrow_mut(|slot| slot.as_mut().unwrap().phase = ReplayMonitorPhase::Dispatching);
        eprintln!("DISPATCH GATE ARMED: {scenario}");
        if scenario == "external" {
            let (left, top) = receiver.geometry.origin;
            let point = POINT {
                x: left + 50,
                y: top + 50,
            };
            receiver.guard(Some(point), &latch).unwrap();
            receiver.verify_display().unwrap();
            let input = absolute_move(point, receiver.display.unwrap().size, 0x71234).unwrap();
            assert_eq!(submit(&[input]), 1);
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        while latch.check().is_ok() {
            assert!(
                Instant::now() < deadline,
                "perform only the requested intervention"
            );
            receiver.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            MONITOR.with_borrow(|slot| slot.as_ref().unwrap().first_unexpected_input),
            Some(expected)
        );
        assert!(matches!(
            receiver.dispatch_once(&TargetId(RECEIVER_TARGET.into()), ReplayInput::F8, &latch),
            Err(ReplayError::Interrupted(_))
        ));
        assert_eq!(
            MONITOR.with_borrow(|slot| slot.as_ref().unwrap().shortkeys),
            0
        );
    }

    #[test]
    fn partial_submission_attempts_only_the_release() {
        for submitted in [0, 1, 2] {
            let pair = input_pair(ReplayInput::F8, 123);
            let mut calls = Vec::new();
            let result = submit_pair(&pair, |batch| {
                calls.push((batch.len(), unsafe { batch[0].Anonymous.ki.dwFlags }));
                if calls.len() == 1 { submitted } else { 1 }
            });
            assert_eq!(result.is_ok(), submitted == 2);
            assert_eq!(calls[0], (2, 0));
            if submitted == 1 {
                assert_eq!(calls, [(2, 0), (1, KEYEVENTF_KEYUP)]);
            } else {
                assert_eq!(calls.len(), 1);
            }
        }
    }

    #[test]
    #[ignore = "requires an interactive desktop and exclusively uses the ShowHow receiver"]
    fn live_controlled_receiver_exact_counts() {
        use showhow_core::SessionLock;
        let mut lease = super::super::WindowsSessionLock.acquire().unwrap();
        let latch = Arc::new(ReplayIntervention::default());
        let mut receiver = WindowsReplay::open(Arc::clone(&latch), 0x51234).unwrap();
        let instructions = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                WS_CHILD | WS_VISIBLE,
                20,
                25,
                570,
                85,
                receiver.hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        assert!(!instructions.is_null(), "create receiver test instructions");
        let show = |message: &str| {
            let wide: Vec<u16> = message.encode_utf16().chain([0]).collect();
            unsafe {
                SetWindowTextW(instructions, wide.as_ptr());
            }
            eprintln!("{message}");
        };
        show(
            "Waiting for focus. Select this receiver using its title bar or the taskbar, then release all inputs.",
        );
        // Test fixture only. The production path awaits user-controlled focus.
        unsafe {
            SetForegroundWindow(receiver.hwnd);
        }
        let deadline = Instant::now() + Duration::from_secs(90);
        while !receiver.ready_for_handoff() {
            receiver.poll();
            assert!(
                latch.check().is_ok(),
                "interrupted while waiting for focus: {:?}",
                latch.check()
            );
            assert!(
                Instant::now() < deadline,
                "focus timeout; receiver foreground: {}",
                receiver.ready_to_dispatch()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(250));
        let target = TargetId(RECEIVER_TARGET.into());
        let (width, height) = receiver.geometry.size;
        let click = ReplayInput::LeftClick(TargetPoint {
            space: CoordinateSpace::TargetClientPixels,
            x: width / 2,
            y: height / 2,
            width,
            height,
        });
        let counts = || {
            MONITOR.with_borrow(|slot| {
                let monitor = slot.as_ref().unwrap();
                (
                    monitor.clicks,
                    monitor.shortkeys,
                    monitor.receiver_clicks,
                    monitor.receiver_f8,
                )
            })
        };
        receiver.poll();
        let (_, _, starting_clicks, starting_f8) = counts();
        receiver.dispatch_once(&target, click, &latch).unwrap();
        assert_eq!(counts(), (1, 0, starting_clicks + 1, starting_f8));

        let physical_f10 = std::env::var_os("SHOWHOW_TEST_PHYSICAL_F10").is_some();
        let latched_stop = std::env::var_os("SHOWHOW_TEST_REPLAY_STOP_LATCH").is_some();
        if physical_f10 || latched_stop {
            assert!(
                !(latched_stop && physical_f10),
                "disable the latch probe for physical F10 acceptance"
            );
            let f10_count = || MONITOR.with_borrow(|slot| slot.as_ref().unwrap().physical_f10);
            let initial_f10 = f10_count();
            show("Click delivered — press physical F10 now. Keep this receiver open and focused.");
            if latched_stop {
                latch.observe(
                    ReplayMonitorPhase::Interactive,
                    ReplayMonitorEvent::EmergencyStop,
                );
            }
            let deadline = Instant::now() + Duration::from_secs(90);
            while latch.check().is_ok() {
                assert!(
                    Instant::now() < deadline,
                    "F10 timeout; physical key-down count: {}; receiver foreground: {}; counts: {:?}",
                    f10_count(),
                    receiver.ready_to_dispatch(),
                    counts()
                );
                receiver.poll();
                std::thread::sleep(Duration::from_millis(10));
            }
            if physical_f10 {
                assert!(
                    f10_count() > initial_f10,
                    "physical F10 was not observed by the hook"
                );
            }
            assert!(
                matches!(latch.check(), Err(ReplayError::Interrupted("f10"))),
                "first cancellation: {:?}",
                latch.check()
            );
            assert!(matches!(
                receiver.dispatch_once(&target, ReplayInput::F8, &latch),
                Err(ReplayError::Interrupted("f10"))
            ));
            assert_eq!(counts(), (1, 0, starting_clicks + 1, starting_f8));
            if physical_f10 {
                show("F10 received. Final replay counts: 1 additional click, 0 F8 events.");
                let deadline = Instant::now() + Duration::from_secs(3);
                while Instant::now() < deadline {
                    receiver.poll();
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        } else {
            receiver
                .dispatch_once(&target, ReplayInput::F8, &latch)
                .unwrap();
            assert_eq!(counts(), (1, 1, starting_clicks + 1, starting_f8 + 1));
        }
        drop(receiver);
        lease.release().unwrap();
    }

    #[test]
    #[ignore = "subprocess probe invoked only by the desktop lease test"]
    fn replay_desktop_lock_probe() {
        use showhow_core::SessionLock;
        assert!(std::env::var_os("SHOWHOW_TEST_DESKTOP_LOCK_PROBE").is_some());
        assert!(matches!(
            super::super::WindowsSessionLock.acquire(),
            Err(showhow_core::AppError::LOCK_BUSY)
        ));
    }

    #[test]
    fn replay_worker_excludes_a_competing_process() {
        use showhow_core::SessionLock;
        let mut lease = super::super::WindowsSessionLock.acquire().unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["replay_desktop_lock_probe", "--ignored"])
            .env("SHOWHOW_TEST_DESKTOP_LOCK_PROBE", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        lease.release().unwrap();
    }
}
