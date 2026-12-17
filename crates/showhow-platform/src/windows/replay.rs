use showhow_core::{
    ClickProfile, ClickQualification, NativeReplayStage, ReplayClickContext, ReplayDispatch,
    ReplayError, ReplayInput, ReplayInputEdge, ReplayInputExpectation, ReplayIntervention,
    ReplayMonitorEvent, ReplayMonitorPhase, ReplayPointerExpectation, TargetId,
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
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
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
const HANDOFF_QUIET: Duration = Duration::from_millis(250);
const TAG_SEED_MASK: usize = (1 << 30) - 1;
const MAX_WIRE_TAG: usize = i32::MAX as usize;

#[derive(Default)]
struct Handoff {
    armed: bool,
    stable_since: Option<Instant>,
}

impl Handoff {
    fn arm(&mut self) {
        self.armed = true;
        self.activity();
    }

    fn activity(&mut self) {
        self.stable_since = None;
    }

    fn stable(&mut self, focused_and_released: bool, now: Instant) -> bool {
        if !self.armed || !focused_and_released {
            self.activity();
            return false;
        }
        now.saturating_duration_since(*self.stable_since.get_or_insert(now)) >= HANDOFF_QUIET
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Geometry {
    origin: (i32, i32),
    size: (i32, i32),
    dpi: u32,
}

#[cfg(debug_assertions)]
type HookTraceEntry = (
    u32,
    NativeReplayStage,
    &'static str,
    bool,
    &'static str,
    ReplayMonitorEvent,
    u8,
);

#[cfg(debug_assertions)]
struct HookTrace {
    since: Instant,
    entries: std::collections::VecDeque<HookTraceEntry>,
}

#[cfg(debug_assertions)]
impl HookTrace {
    const LIMIT: usize = 48;

    fn new() -> Self {
        Self {
            since: Instant::now(),
            entries: std::collections::VecDeque::with_capacity(Self::LIMIT),
        }
    }

    fn push(&mut self, entry: HookTraceEntry) {
        if self.entries.len() == Self::LIMIT {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }
}

struct Monitor {
    #[cfg(test)]
    physical_f10: u16,
    latch: Arc<ReplayIntervention>,
    phase: ReplayMonitorPhase,
    stage: NativeReplayStage,
    active_tag: Option<NonZeroUsize>,
    low_bits_match: bool,
    #[cfg(debug_assertions)]
    probe: Option<HookTrace>,
    handoff: Handoff,
    pointer: Option<ReplayPointerExpectation>,
    pointer_tag: Option<NonZeroUsize>,
    pair: Option<ReplayInputExpectation>,
    receipt: Option<ReplayInputExpectation>,
    observed: u8,
    delivered: u8,
    receiver_mismatch: bool,
    clicks: u16,
    shortkeys: u16,
    receiver_clicks: u16,
    #[cfg(test)]
    receiver_click_releases: u16,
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

unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if WATCHED_WINDOW.get() != hwnd {
        observe(ReplayMonitorEvent::TargetFocusChanged);
    }
}

fn observe(event: ReplayMonitorEvent) {
    MONITOR.with_borrow_mut(|slot| {
        if let Some(m) = slot {
            if m.phase == ReplayMonitorPhase::Interactive
                && event == ReplayMonitorEvent::TargetFocusChanged
            {
                m.handoff.activity();
            }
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
        if m.phase == ReplayMonitorPhase::Interactive {
            // Reset the quiet interval even for a key or button release.
            m.handoff.activity();
        }
        let event = if injected {
            match (m.pointer.as_mut(), m.pair.as_mut()) {
                (Some(pointer), _) => pointer.classify_injected(tag, edge),
                (_, Some(_))
                    if m.pointer_tag
                        .is_some_and(|pointer_tag| pointer_tag.get() == tag) =>
                {
                    ReplayMonitorEvent::SyntheticEdgeMismatch
                }
                (_, Some(pair)) => pair.classify_injected(tag, edge),
                _ => ReplayMonitorEvent::ExternalSyntheticInput,
            }
        } else {
            physical
        };
        if event == ReplayMonitorEvent::ExpectedReplayInput {
            m.observed = m.observed.saturating_add(1);
        }
        let first_tag_mismatch = m.phase == ReplayMonitorPhase::Dispatching
            && event == ReplayMonitorEvent::SyntheticTagMismatch
            && m.latch.check().is_ok();
        #[cfg(test)]
        if m.phase == ReplayMonitorPhase::Dispatching
            && event != ReplayMonitorEvent::ExpectedReplayInput
            && m.first_unexpected_input.is_none()
        {
            m.first_unexpected_input = Some(event);
        }
        m.latch.observe(m.phase, event);
        if first_tag_mismatch {
            m.low_bits_match = m.active_tag.is_some_and(|expected| {
                expected.get() > u32::MAX as usize && tag as u32 == expected.get() as u32
            });
        }
        #[cfg(debug_assertions)]
        if let Some(probe) = &mut m.probe {
            let kind = match edge {
                Some(ReplayInputEdge::PointerMoved { .. }) => "move",
                Some(ReplayInputEdge::LeftDown) => "left-down",
                Some(ReplayInputEdge::LeftUp) => "left-up",
                Some(ReplayInputEdge::F8Down | ReplayInputEdge::F8Up) => "f8-edge",
                None if physical == ReplayMonitorEvent::Keyboard => "key-other",
                None => "other",
            };
            let relation = if m.active_tag.is_some_and(|active| active.get() == tag) {
                "active"
            } else if m.pointer_tag.is_some_and(|pointer| pointer.get() == tag) {
                "retired-pointer"
            } else if tag == 0 {
                "zero"
            } else {
                "other"
            };
            let elapsed_ms = probe.since.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
            probe.push((
                elapsed_ms, m.stage, kind, injected, relation, event, m.observed,
            ));
        }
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
                    #[cfg(test)]
                    WM_LBUTTONUP => {
                        m.receiver_click_releases = m.receiver_click_releases.saturating_add(1)
                    }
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
    foreground_hook: HWINEVENTHOOK,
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
            foreground_hook: null_mut(),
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
            // The pointer-sized SendInput field can lose its upper bits before
            // reaching a low-level hook. Generate positive 31-bit tags up front,
            // leaving half the range for one-use stages. Never mask observations.
            tag: seed & TAG_SEED_MASK,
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
            device.foreground_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(foreground_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            WATCHED_WINDOW.set(device.target_window());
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
            }
        }
        if !device.subscribed
            || device.keyboard.is_null()
            || device.mouse.is_null()
            || device.foreground_hook.is_null()
        {
            return Err(ReplayError::InvalidState);
        }
        MONITOR.with_borrow_mut(|slot| {
            *slot = Some(Monitor {
                latch,
                phase: ReplayMonitorPhase::Interactive,
                stage: NativeReplayStage::BeforeSubmission,
                active_tag: None,
                low_bits_match: false,
                #[cfg(debug_assertions)]
                probe: std::env::var_os("SHOWHOW_TEST_APPROVAL_TRACE").map(|_| HookTrace::new()),
                handoff: Handoff::default(),
                pointer: None,
                pointer_tag: None,
                pair: None,
                receipt: None,
                observed: 0,
                delivered: 0,
                receiver_mismatch: false,
                clicks: 0,
                shortkeys: 0,
                receiver_clicks: 0,
                #[cfg(test)]
                receiver_click_releases: 0,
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
        self.external
            .as_ref()
            .is_none_or(|(external, _, _)| match external.calculator_content() {
                Some(content) => calculator_focus(target, content),
                None => excel_sheet_focus(target).is_some(),
            })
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

    pub fn external_click_mismatch(
        &self,
        point: showhow_core::TargetPoint,
    ) -> Option<showhow_core::ReplayClickMismatch> {
        let (target, _, _) = self.external.as_ref()?;
        let geometry = self.target_geometry().ok()?;
        let qualification = target_click_dpi(target.hwnd(), target.profile())?;
        showhow_core::ReplayClickMismatch::measure(
            point,
            Some(ReplayClickContext {
                width: geometry.size.0,
                height: geometry.size.1,
                qualification,
            }),
        )
    }

    pub fn ready_for_handoff(&self) -> bool {
        self.ready_to_dispatch() && Self::inputs_released()
    }

    pub fn inputs_released() -> bool {
        !(1..=254).any(|vk| unsafe { GetAsyncKeyState(vk) } < 0)
    }

    /// Request activation only from the visible, foreground ShowHow owner.
    /// Windows may refuse. Dispatch still requires the normal quiet handoff.
    pub fn request_target_focus(&self, owner: usize, latch: &ReplayIntervention) {
        let owner = owner as HWND;
        let target = self.target_window();
        if self.target_geometry().ok() == Some(self.geometry)
            && self.verify_display().is_ok()
            && latch.check().is_ok()
            && Self::inputs_released()
            && valid_focus_owner(owner)
        {
            request_focus_from(owner, target);
        }
    }

    /// Offer outcome confirmation only after external dispatch has completed.
    /// Do not draw focus away from an intervening third window.
    pub fn request_confirmation_focus(&self, owner: usize, latch: &ReplayIntervention) {
        let owner = owner as HWND;
        if self.external.is_some()
            && self.target_geometry().ok() == Some(self.geometry)
            && latch.check().is_ok()
            && Self::inputs_released()
            && valid_focus_owner(owner)
        {
            request_focus_from(self.target_window(), owner);
        }
    }

    pub fn arm_handoff(&self) {
        MONITOR.with_borrow_mut(|slot| {
            if let Some(m) = slot {
                m.handoff.arm();
            }
        });
    }

    pub fn handoff_is_stable(&self) -> bool {
        self.poll();
        let ready = self.ready_for_handoff();
        MONITOR.with_borrow_mut(|slot| {
            slot.as_mut()
                .is_some_and(|m| m.handoff.stable(ready, Instant::now()))
        })
    }

    fn begin_submission(
        &self,
        latch: &ReplayIntervention,
        stage: NativeReplayStage,
        tag: NonZeroUsize,
    ) -> Result<(), ReplayError> {
        // No message pump between the phase change and native submission.
        // The preceding guard drained queued handoff work while interactive.
        let ready = self.ready_for_handoff();
        latch.check()?;
        MONITOR.with_borrow_mut(|slot| {
            let m = slot.as_mut().ok_or(ReplayError::InvalidState)?;
            if !ready && m.phase == ReplayMonitorPhase::Dispatching {
                return Err(ReplayError::TargetChanged);
            }
            if m.phase == ReplayMonitorPhase::Interactive {
                if m.handoff.armed && !m.handoff.stable(ready, Instant::now()) {
                    return Err(ReplayError::HandoffUnstable);
                }
                if !ready {
                    return Err(ReplayError::TargetChanged);
                }
                m.phase = ReplayMonitorPhase::Dispatching;
            }
            m.stage = stage;
            m.active_tag = Some(tag);
            Ok(())
        })
    }

    fn guard(
        &self,
        point: Option<POINT>,
        intervention: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        self.poll();
        intervention.check()?;
        // The window identity is owned by the adapter and bound to the plan.
        if !self.ready_to_dispatch()
            || unsafe { IsIconic(self.target_window()) != 0 }
            || self.target_geometry()? != self.geometry
        {
            return Err(ReplayError::TargetChanged);
        }
        if point.is_some_and(|point| !self.hit_matches(point)) {
            return Err(ReplayError::TargetChanged);
        }
        // Refuse any currently held physical input, including modifiers and mouse buttons.
        if !Self::inputs_released() {
            return Err(ReplayError::HeldInput);
        }
        if !self.ready_to_dispatch() {
            return Err(ReplayError::TargetChanged);
        }
        intervention.check()
    }

    fn hit_matches(&self, point: POINT) -> bool {
        let hwnd = self.target_window();
        if let Some((target, _, _)) = &self.external {
            #[cfg(test)]
            if target.is_fixture() {
                return root_hit(hwnd, point);
            }
            return external_click_at(*target, point);
        }
        root_hit(hwnd, point)
    }

    fn next_tag(&mut self) -> Result<NonZeroUsize, ReplayError> {
        self.tag = self
            .tag
            .checked_add(1)
            .filter(|tag| *tag <= MAX_WIRE_TAG)
            .ok_or(ReplayError::InvalidState)?;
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
            Some((_, _, id)) => id == target,
            None => target.0 == RECEIVER_TARGET,
        };
        if !allowed {
            return Err(ReplayError::TargetChanged);
        }
        let result = self.dispatch(input, latch);
        MONITOR.with_borrow_mut(|slot| {
            if let Some(m) = slot {
                let result =
                    result.map_err(|error| error.with_native_stage(m.stage, m.low_bits_match));
                #[cfg(debug_assertions)]
                if let Some(probe) = &mut m.probe {
                    eprintln!("Handoff trace (elapsed ms, stage, edge category, injected, tag relation, classification, count): {:?}", probe.entries);
                    probe.entries.clear();
                    probe.since = Instant::now();
                }
                m.phase = ReplayMonitorPhase::Interactive;
                m.stage = NativeReplayStage::BeforeSubmission;
                m.active_tag = None;
                m.low_bits_match = false;
                m.handoff = Handoff::default();
                m.pointer = None;
                m.pointer_tag = None;
                m.pair = None;
                m.receipt = None;
                m.receiver_mismatch = false;
                return result;
            }
            result
        })
    }
}

impl WindowsReplay {
    fn dispatch(
        &mut self,
        input: ReplayInput,
        latch: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        if matches!(input, ReplayInput::F8)
            && self
                .external
                .as_ref()
                .is_some_and(|(target, _, _)| target.calculator_content().is_some())
        {
            return Err(ReplayError::TargetChanged);
        }
        let point = match input {
            ReplayInput::F8 => None,
            ReplayInput::LeftClick(client) => {
                let qualification = if let Some((target, _, _)) = &self.external {
                    Some(
                        target_click_dpi(target.hwnd(), target.profile())
                            .ok_or(ReplayError::TargetChanged)?,
                    )
                } else {
                    None
                };
                Some(map_click(client, self.geometry, qualification)?)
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
                        m.pointer_tag = Some(tag);
                    }
                });
                self.verify_display()?;
                self.guard_dispatch(input, point, latch)?;
                self.begin_submission(latch, NativeReplayStage::PointerMovement, tag)?;
                if submit(&[movement]) != 1 {
                    return Err(ReplayError::SubmissionRejected);
                }
                self.wait_for_counts(1, 0, point, latch)?;
                MONITOR.with_borrow_mut(|slot| {
                    if let Some(m) = slot {
                        m.stage = NativeReplayStage::BeforeClickPair;
                    }
                });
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
        self.guard_dispatch(input, point, latch)?;
        if let Some(point) = point {
            let mut cursor = POINT::default();
            if unsafe { GetCursorPos(&mut cursor) } == 0
                || (cursor.x, cursor.y) != (point.x, point.y)
            {
                return Err(ReplayError::TargetChanged);
            }
        }
        let stage = if point.is_some() {
            NativeReplayStage::ClickPair
        } else {
            NativeReplayStage::KeyboardPair
        };
        self.begin_submission(latch, stage, tag)?;
        submit_pair(&pair, submit)?;
        self.wait_for_counts(2, if self.external.is_some() { 0 } else { 2 }, None, latch)
    }

    fn guard_dispatch(
        &self,
        input: ReplayInput,
        point: Option<POINT>,
        latch: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        if let Some((target, _, _)) = &self.external
            && let ReplayInput::LeftClick(client) = input
        {
            let qualification = target_click_dpi(target.hwnd(), target.profile())
                .ok_or(ReplayError::TargetChanged)?;
            if client.qualification != Some(qualification) {
                return Err(ReplayError::TargetChanged);
            }
        }
        self.guard(point, latch)
    }
}

fn valid_focus_owner(owner: HWND) -> bool {
    let mut pid = 0;
    unsafe {
        !owner.is_null()
            && GetWindowThreadProcessId(owner, &mut pid) != 0
            && pid == std::process::id()
            && GetAncestor(owner, GA_ROOT) == owner
            && IsWindowVisible(owner) != 0
            && IsIconic(owner) == 0
    }
}

fn focus_source_matches(current: HWND, from: HWND, to: HWND) -> bool {
    !current.is_null() && current == from && from != to && !to.is_null()
}

fn request_focus_from(from: HWND, to: HWND) {
    // This is an ordinary activation request. Windows arbitrates foreground
    // permission. Never attach input queues, simulate Alt or retry.
    unsafe {
        if focus_source_matches(GetForegroundWindow(), from, to) {
            SetForegroundWindow(to);
        }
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

impl ExternalReplayTarget {
    pub fn replay_click_context(self) -> Option<ReplayClickContext> {
        let hwnd = self.hwnd();
        // Scope the caller's DPI context to the read-only preview measurement.
        // The replay worker makes a fresh measurement under the same context.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.is_null() {
            return None;
        }
        let geometry = client_geometry(hwnd);
        let qualification = target_click_dpi(hwnd, self.profile());
        if unsafe { SetThreadDpiAwarenessContext(previous) }.is_null() {
            return None;
        }
        let Geometry {
            size: (width, height),
            ..
        } = geometry.ok()?;
        Some(ReplayClickContext {
            width,
            height,
            qualification: qualification?,
        })
    }
}

fn map_click(
    client: showhow_core::TargetPoint,
    geometry: Geometry,
    qualification: Option<ClickQualification>,
) -> Result<POINT, ReplayError> {
    let (width, height) = geometry.size;
    if (client.width, client.height) != (width, height)
        || !(0..width).contains(&client.x)
        || !(0..height).contains(&client.y)
        || qualification.is_some_and(|qualification| {
            qualification.dpi != geometry.dpi
                || !client.qualifies_for(ReplayClickContext {
                    width,
                    height,
                    qualification,
                })
        })
    {
        return Err(ReplayError::TargetChanged);
    }
    Ok(POINT {
        x: geometry
            .origin
            .0
            .checked_add(client.x)
            .ok_or(ReplayError::TargetChanged)?,
        y: geometry
            .origin
            .1
            .checked_add(client.y)
            .ok_or(ReplayError::TargetChanged)?,
    })
}

pub(super) fn target_click_dpi(hwnd: HWND, profile: ClickProfile) -> Option<ClickQualification> {
    // A single active monitor and stable window/system DPI are required.
    // These values can differ even on one monitor. Compare both to recording.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let system_dpi = unsafe { GetDpiForSystem() };
    (dpi != 0 && system_dpi != 0 && unsafe { GetSystemMetrics(SM_CMONITORS) == 1 }).then_some(
        ClickQualification {
            profile,
            dpi,
            system_dpi,
        },
    )
}

fn root_hit(hwnd: HWND, point: POINT) -> bool {
    let hit = unsafe { WindowFromPoint(point) };
    !hit.is_null() && unsafe { GetAncestor(hit, GA_ROOT) == hwnd }
}

pub(super) fn external_click_at(target: ExternalReplayTarget, point: POINT) -> bool {
    match target.calculator_content() {
        Some(content) => {
            calculator_focus(target.hwnd(), content) && unsafe { WindowFromPoint(point) == content }
        }
        None => excel_worksheet_at(target.hwnd(), point),
    }
}

fn calculator_focus(root: HWND, content: HWND) -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // The foreground queue must be active for the verified root and focused
    // on its packaged content surface, without capture or a modal/menu loop.
    unsafe {
        GetAncestor(content, GA_ROOT) == root
            && GetGUIThreadInfo(0, &mut info) != 0
            && info.hwndActive == root
            && info.hwndFocus == content
            && info.hwndCapture.is_null()
            && info.flags == 0
    }
}

fn excel_worksheet_at(hwnd: HWND, point: POINT) -> bool {
    excel_sheet_focus(hwnd).is_some_and(|sheet| unsafe { WindowFromPoint(point) == sheet })
}

fn excel_sheet_focus(hwnd: HWND) -> Option<HWND> {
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
            return None;
        }
        let mut focus_pid = 0;
        (GetWindowThreadProcessId(info.hwndFocus, &mut focus_pid) == thread
            && focus_pid == pid
            && GetClassNameW(info.hwndFocus, class.as_mut_ptr(), class.len() as i32) == 6
            && class[..6].iter().copied().eq("EXCEL7".encode_utf16()))
        .then_some(info.hwndFocus)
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
    Ok(mouse_input(
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
        normalize_absolute_axis(point.x, width),
        normalize_absolute_axis(point.y, height),
        tag,
    ))
}

fn normalize_absolute_axis(pixel: i32, size: i32) -> i32 {
    // Select the first normalized integer in the requested pixel's bucket.
    ((i64::from(pixel) * 65_536 + i64::from(size) - 1) / i64::from(size)) as i32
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
        WATCHED_WINDOW.set(null_mut());
        unsafe {
            if !self.foreground_hook.is_null() {
                UnhookWinEvent(self.foreground_hook);
            }
            if !self.lifetime_hook.is_null() {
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
    // Fractional client positions away from the static instruction, the
    // screen center, the client border and each other.
    const CLICK_SAMPLES: [(i32, i32); 9] = [
        (3, 37),
        (11, 39),
        (19, 48),
        (28, 58),
        (37, 68),
        (49, 76),
        (61, 82),
        (73, 85),
        (91, 89),
    ];

    #[test]
    fn absolute_normalization_selects_the_exact_pixel_bucket() {
        for size in [1, 768, 1080, 1366, 1440, 1920, 2560, 3840, 65_536] {
            for pixel in 0..size {
                let normalized = normalize_absolute_axis(pixel, size);
                assert!((0..65_536).contains(&normalized));
                assert_eq!(
                    i64::from(normalized) * i64::from(size) / 65_536,
                    i64::from(pixel)
                );
            }
        }
    }

    #[test]
    #[ignore = "separate process for the external replay desktop test"]
    fn external_replay_fixture_child() {
        let mode = std::env::var("SHOWHOW_TEST_EXTERNAL_FIXTURE").unwrap();
        let expected = if mode == "click" {
            (CLICK_SAMPLES.len() as u16, CLICK_SAMPLES.len() as u16, 0)
        } else {
            (0, 0, 1)
        };
        let receiver = WindowsReplay::open(Arc::new(ReplayIntervention::default()), 10).unwrap();
        // The client-area instruction sits above the point counted by the test.
        unsafe {
            SetWindowTextW(
                receiver.hwnd,
                w!("ShowHow controlled replay receiver - Focus this test window"),
            );
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(
                    "Focus this receiver using its title bar or Alt+Tab. Release all keys and buttons, then leave the mouse still."
                ),
                WS_CHILD | WS_VISIBLE,
                20,
                25,
                570,
                70,
                receiver.hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
        }
        let counts = || {
            MONITOR.with_borrow(|slot| {
                let monitor = slot.as_ref().unwrap();
                (
                    monitor.receiver_clicks,
                    monitor.receiver_click_releases,
                    monitor.receiver_f8,
                )
            })
        };
        let timeout = Instant::now() + Duration::from_secs(115);
        while counts() != expected && Instant::now() < timeout {
            receiver.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        let settle = Instant::now() + Duration::from_millis(500);
        while Instant::now() < settle {
            receiver.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counts(), expected);
    }

    #[test]
    #[ignore = "requires the interactive Windows desktop and focus on its synthetic fixture"]
    fn live_external_fixture_exact_counts() {
        live_external_fixture(false);
    }

    #[test]
    #[ignore = "requires the interactive Windows desktop and focus on its synthetic fixture"]
    fn live_external_click_fixture_exact_counts() {
        live_external_fixture(true);
    }

    fn live_external_fixture(click: bool) {
        use showhow_core::SessionLock;
        let mut lease = super::super::WindowsSessionLock.acquire().unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["external_replay_fixture_child", "--ignored", "--nocapture"])
            .env(
                "SHOWHOW_TEST_EXTERNAL_FIXTURE",
                if click { "click" } else { "f8" },
            )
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
                let _ = child.kill();
                let _ = child.wait();
                panic!("external fixture window missing");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let target = ExternalReplayTarget::fixture(hwnd).unwrap();
        let latch = Arc::new(ReplayIntervention::default());
        let id = TargetId("fixture-external".into());
        // The earlier fixture's small seed hid the production-width failure.
        let seed = 0x1234_5678_d5e6_0123u64 as usize;
        let mut replay =
            WindowsReplay::open_external(Arc::clone(&latch), seed, target, id.clone()).unwrap();
        // Standalone test only. Production requires user-controlled focus restoration.
        unsafe {
            SetForegroundWindow(hwnd);
        }
        eprintln!(
            "Focus the ShowHow controlled replay receiver using its title bar or Alt+Tab. Release all inputs and leave the mouse still."
        );
        replay.arm_handoff();
        let deadline = Instant::now() + Duration::from_secs(90);
        while !replay.handoff_is_stable() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "fixture handoff timeout; foreground: {}; released and ready: {}",
                    replay.ready_to_dispatch(),
                    replay.ready_for_handoff()
                );
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if click {
            let (width, height) = replay.geometry.size;
            let mut point = TargetPoint {
                qualification: target_click_dpi(hwnd, ClickProfile::ExcelWorksheet),
                space: CoordinateSpace::TargetClientPixels,
                x: width / 2,
                y: height / 2,
                width,
                height,
            };
            let good = point.qualification.unwrap();
            point.qualification = Some(ClickQualification {
                dpi: good.dpi + 1,
                ..good
            });
            assert_eq!(
                replay.dispatch_once(&id, ReplayInput::LeftClick(point), &latch),
                Err(ReplayError::TargetChanged)
            );
            point.qualification = Some(good);
            let display = replay.display.unwrap();
            eprintln!("fixture display: {display:?}");
            for (x, y) in CLICK_SAMPLES {
                point.x = width * x / 100;
                point.y = height * y / 100;
                let input = ReplayInput::LeftClick(point);
                assert_eq!(
                    replay.dispatch_once(&TargetId("wrong-target".into()), input, &latch),
                    Err(ReplayError::TargetChanged)
                );
                replay.arm_handoff();
                let quiet_deadline = Instant::now() + Duration::from_secs(5);
                while !replay.handoff_is_stable() {
                    assert!(Instant::now() < quiet_deadline, "fixture lost stable focus");
                    std::thread::sleep(Duration::from_millis(10));
                }
                let screen_expected = (
                    replay.geometry.origin.0 + point.x,
                    replay.geometry.origin.1 + point.y,
                );
                if let Err(error) = replay.dispatch_once(&id, input, &latch) {
                    let mut cursor = POINT::default();
                    let read = unsafe { GetCursorPos(&mut cursor) } != 0;
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!(
                        "off-center fixture dispatch failed at {screen_expected:?}: {error:?}; cursor: {:?}",
                        read.then_some((cursor.x, cursor.y))
                    );
                }
                eprintln!("verified exact pointer at {screen_expected:?}");
            }
        } else {
            assert_eq!(
                replay.dispatch_once(&TargetId("wrong-target".into()), ReplayInput::F8, &latch),
                Err(ReplayError::TargetChanged)
            );
            replay.dispatch_once(&id, ReplayInput::F8, &latch).unwrap();
        }
        assert!(
            child.wait().unwrap().success(),
            "external fixture must count only the selected action"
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
    fn activation_request_cannot_take_focus_from_an_unrelated_window() {
        let owner = 1usize as HWND;
        let target = 2usize as HWND;
        let unrelated = 3usize as HWND;
        assert!(focus_source_matches(owner, owner, target));
        assert!(focus_source_matches(target, target, owner));
        assert!(!focus_source_matches(unrelated, owner, target));
        assert!(!focus_source_matches(unrelated, target, owner));
        assert!(!focus_source_matches(null_mut(), owner, target));
        assert!(!focus_source_matches(target, target, target));
    }

    #[test]
    fn alt_tab_release_and_late_hook_activity_restart_the_quiet_handoff() {
        let mut handoff = Handoff::default();
        let latch = ReplayIntervention::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        handoff.arm();
        assert!(!handoff.stable(false, at(0))); // Other window focused.
        assert!(!handoff.stable(false, at(80))); // Excel focused, Alt still held.
        assert!(!handoff.stable(true, at(100)));
        handoff.activity(); // Delayed Alt/Tab release observed by the hook.
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::Keyboard,
        );
        assert!(!handoff.stable(true, at(200)));
        assert!(!handoff.stable(true, at(449)));
        assert!(handoff.stable(true, at(450)));
        assert!(latch.check().is_ok());
        handoff.activity(); // A focus loss or a late input before submission.
        assert!(!handoff.stable(true, at(451)));
        latch.observe(
            ReplayMonitorPhase::Dispatching,
            ReplayMonitorEvent::Keyboard,
        );
        assert_eq!(
            latch.check(),
            Err(ReplayError::Interrupted("unexpected_keyboard"))
        );
    }

    #[test]
    fn delayed_mouse_release_restarts_handoff_and_an_armed_release_cancels() {
        let mut handoff = Handoff::default();
        let latch = ReplayIntervention::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        handoff.arm();
        assert!(!handoff.stable(false, at(0)));
        assert!(!handoff.stable(true, at(20)));
        handoff.activity(); // The hook receives the approval button release late.
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::MouseButton,
        );
        assert!(!handoff.stable(true, at(250)));
        assert!(!handoff.stable(true, at(499)));
        assert!(handoff.stable(true, at(500)));
        assert_eq!(latch.check(), Ok(()));
        latch.observe(
            ReplayMonitorPhase::Dispatching,
            ReplayMonitorEvent::MouseButton,
        );
        assert_eq!(
            latch.check(),
            Err(ReplayError::Interrupted("unexpected_mouse_button"))
        );
    }

    #[test]
    fn external_mapping_uses_exact_client_pixels_and_rejects_unverifiable_input() {
        let geometry = Geometry {
            origin: (-13, 80),
            size: (600, 400),
            dpi: 120,
        };
        let point = TargetPoint {
            qualification: Some(ClickQualification {
                profile: ClickProfile::ExcelWorksheet,
                dpi: 120,
                system_dpi: 96,
            }),
            space: CoordinateSpace::TargetClientPixels,
            x: 599,
            y: 399,
            width: 600,
            height: 400,
        };
        let mapped = map_click(point, geometry, point.qualification).unwrap();
        assert_eq!((mapped.x, mapped.y), (586, 479));
        for wrong in [
            TargetPoint { x: 600, ..point },
            TargetPoint { y: -1, ..point },
            TargetPoint {
                width: 601,
                ..point
            },
            TargetPoint {
                qualification: None,
                ..point
            },
        ] {
            assert!(matches!(
                map_click(wrong, geometry, point.qualification),
                Err(ReplayError::TargetChanged)
            ));
        }
        assert!(matches!(
            map_click(
                point,
                Geometry {
                    dpi: 96,
                    ..geometry
                },
                point.qualification
            ),
            Err(ReplayError::TargetChanged)
        ));
        assert!(matches!(
            map_click(
                point,
                Geometry {
                    origin: (i32::MAX, 0),
                    ..geometry
                },
                point.qualification
            ),
            Err(ReplayError::TargetChanged)
        ));
        assert!(
            map_click(
                TargetPoint {
                    qualification: None,
                    ..point
                },
                geometry,
                None
            )
            .is_ok()
        );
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
        let error = receiver
            .dispatch_once(&TargetId(RECEIVER_TARGET.into()), ReplayInput::F8, &latch)
            .unwrap_err();
        assert_eq!(
            error.as_app_error().code,
            latch.check().unwrap_err().as_app_error().code
        );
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
            qualification: None,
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
