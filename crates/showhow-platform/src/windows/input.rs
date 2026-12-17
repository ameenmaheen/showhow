use super::{
    catalog::{ExternalReplayTarget, Identity, TargetProcess, WindowsRecording, recording_profile},
    indicator::Indicator,
    replay::{external_click_at, target_click_dpi},
};
use showhow_core::{
    Action, AppError, CoordinateSpace, InputBatch, InputListener, InputSample, MouseButton,
    NativeInput, RecordingControl, ScrollAxis, SessionState, Shortcut, TargetId, TargetPoint,
};
use std::{cell::RefCell, ptr::null_mut, time::Instant};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_F6, VK_F7, VK_F8, VK_F9, VK_LWIN, VK_MENU, VK_RWIN,
            VK_SHIFT,
        },
        WindowsAndMessaging::*,
    },
};

const CAPACITY: usize = 64;

thread_local! {
    static CALLBACK: RefCell<Option<CallbackState>> = const { RefCell::new(None) };
}

struct CallbackState {
    target: Identity,
    click_profile: Option<ExternalReplayTarget>,
    accepting: bool,
    recording: bool,
    armed_since: Option<u32>,
    lost: bool,
    held: u8,
    indicator_bounds: Option<RECT>,
    batch: InputBatch,
}

impl CallbackState {
    fn push(&mut self, action: Action) {
        if !self.accepting
            || self.lost
            || self.batch.control.is_some()
            || self.batch.fault.is_some()
        {
            return;
        }
        if self.batch.actions.len() == CAPACITY {
            self.batch.fault = Some(AppError::OVERFLOW);
            self.accepting = false;
            return;
        }
        self.batch.actions.push(InputSample {
            action,
            observed_at: Instant::now(),
            target_matches: true,
        });
    }
}

struct Listener {
    target: Identity,
    keyboard: HHOOK,
    mouse: HHOOK,
    destroy: HWINEVENTHOOK,
    process: TargetProcess,
    indicator: Indicator,
}

impl NativeInput for WindowsRecording {
    fn open(&self, target: &TargetId) -> Result<Box<dyn InputListener>, AppError> {
        let target = self.resolve(target)?;
        Ok(Box::new(Listener {
            target,
            process: target.open_process()?,
            indicator: Indicator::default(),
            keyboard: null_mut(),
            mouse: null_mut(),
            destroy: null_mut(),
        }))
    }
}

impl InputListener for Listener {
    fn initialize(&mut self) -> Result<(), AppError> {
        self.target.validate()?;
        // This dedicated worker owns the DPI context, message queue and hooks.
        unsafe {
            if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).is_null() {
                return Err(AppError::LISTENER);
            }
            PeekMessageW(&mut MSG::default(), null_mut(), 0, 0, PM_NOREMOVE);
        }
        CALLBACK.with_borrow_mut(|state| {
            *state = Some(CallbackState {
                target: self.target,
                click_profile: recording_profile(self.target),
                accepting: false,
                recording: false,
                armed_since: None,
                lost: false,
                held: 0,
                indicator_bounds: None,
                batch: InputBatch {
                    actions: Vec::with_capacity(CAPACITY),
                    ..InputBatch::default()
                },
            });
        });
        // Callbacks only access thread-local state on the installing worker.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            if module.is_null() {
                return Err(AppError::LISTENER);
            }
            self.destroy = SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_DESTROY,
                null_mut(),
                Some(destroy_event),
                self.target.pid,
                self.target.thread,
                WINEVENT_OUTOFCONTEXT,
            );
            self.keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_event), module, 0);
            self.mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_event), module, 0);
        }
        if self.destroy.is_null() || self.keyboard.is_null() || self.mouse.is_null() {
            return Err(AppError::LISTENER);
        }
        self.validate_target()
    }

    fn validate_target(&self) -> Result<(), AppError> {
        if !self.process.alive()
            || CALLBACK.with_borrow(|state| state.as_ref().is_some_and(|state| state.lost))
        {
            return Err(AppError::INVALID_TARGET);
        }
        self.target.validate()
    }

    fn poll(&mut self, accepting: bool) -> InputBatch {
        // Hook timestamps and GetTickCount use the same wrapping Windows tick domain.
        let now = unsafe { GetTickCount() };
        with_state(|state| {
            state.armed_since = if accepting {
                state.armed_since.or(Some(now))
            } else {
                None
            };
            state.accepting = accepting;
            state.recording = accepting;
        });
        // PeekMessage delivers pending low-level callbacks. Limit dispatched
        // messages per poll so the worker checks cancellation between batches.
        for _ in 0..CAPACITY {
            let mut message = MSG::default();
            unsafe {
                if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if message.message == WM_QUIT {
                    with_state(|state| state.batch.fault = Some(AppError::LISTENER));
                    break;
                }
                DispatchMessageW(&message);
            }
        }
        CALLBACK.with_borrow_mut(|slot| {
            let Some(state) = slot else {
                return InputBatch {
                    fault: Some(AppError::LISTENER),
                    ..InputBatch::default()
                };
            };
            state.accepting = false;
            if state.lost {
                state.batch.fault.get_or_insert(AppError::INVALID_TARGET);
            }
            if !self.indicator.visible() {
                state.batch.fault.get_or_insert(AppError::INDICATOR);
            }
            std::mem::replace(
                &mut state.batch,
                InputBatch {
                    actions: Vec::with_capacity(CAPACITY),
                    ..InputBatch::default()
                },
            )
        })
    }

    fn indicate(&mut self, state: SessionState, count: usize) -> Result<(), AppError> {
        let bounds = self.indicator.show(self.target.hwnd(), state, count)?;
        with_state(|callback| callback.indicator_bounds = Some(bounds));
        Ok(())
    }

    fn screenshot(
        &self,
        action: Action,
    ) -> Result<Box<dyn showhow_core::ScreenshotCapture>, showhow_core::CaptureFailure> {
        self.validate_target()
            .map_err(|_| showhow_core::CaptureFailure::TargetIdentity)?;
        super::capture::WindowCapture::prepare(self.target, action, self.indicator.hwnd())
    }

    fn close(&mut self) -> Result<(), AppError> {
        CALLBACK.with_borrow_mut(|slot| *slot = None);
        self.indicator.stopping();
        // Each hook is removed on its installing worker. Keep failed handles for retry.
        unsafe {
            for hook in [&mut self.keyboard, &mut self.mouse] {
                if !hook.is_null() && UnhookWindowsHookEx(*hook) != 0 {
                    *hook = null_mut();
                }
            }
            if !self.destroy.is_null() && UnhookWinEvent(self.destroy) != 0 {
                self.destroy = null_mut();
            }
        }
        if self.keyboard.is_null() && self.mouse.is_null() && self.destroy.is_null() {
            self.indicator.close()
        } else {
            Err(AppError::CLEANUP)
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

fn with_state(update: impl FnOnce(&mut CallbackState)) {
    CALLBACK.with_borrow_mut(|slot| {
        if let Some(state) = slot {
            update(state);
        }
    });
}

fn after_arm(event_tick: u32, arm_tick: u32) -> bool {
    (event_tick.wrapping_sub(arm_tick) as i32) > 0
}

fn active_target(event_tick: u32) -> Option<Identity> {
    CALLBACK.with_borrow(|slot| {
        slot.as_ref()
            .filter(|state| {
                state.accepting
                    && !state.lost
                    && state.batch.control.is_none()
                    && state
                        .armed_since
                        .is_some_and(|tick| after_arm(event_tick, tick))
            })
            .map(|state| state.target)
    })
}

unsafe extern "system" fn destroy_event(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object == 0 && child == 0 {
        with_state(|state| {
            if hwnd == state.target.hwnd() {
                state.lost = true;
                state.accepting = false;
            }
        });
    }
}

#[derive(Clone, Copy)]
enum Key {
    Control(RecordingControl),
    Action,
}

fn classify_key(key: u32) -> Option<(Key, u8)> {
    match u16::try_from(key).ok()? {
        VK_F6 => Some((Key::Control(RecordingControl::Pause), 1)),
        VK_F7 => Some((Key::Control(RecordingControl::Resume), 2)),
        VK_F8 => Some((Key::Action, 4)),
        VK_F9 => Some((Key::Control(RecordingControl::Stop), 8)),
        _ => None,
    }
}

unsafe extern "system" fn keyboard_event(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && data != 0 {
        // Windows provides a readable KBDLLHOOKSTRUCT during HC_ACTION.
        let event = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        if event.flags & LLKHF_INJECTED == 0
            && let Some((key, mask)) = classify_key(event.vkCode)
        {
            on_key(key, mask, message as u32, event.flags, event.time);
        }
    }
    // Never consume or modify desktop input.
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

fn on_key(key: Key, mask: u8, message: u32, flags: u32, event_tick: u32) {
    if matches!(message, WM_KEYUP | WM_SYSKEYUP) {
        with_state(|state| state.held &= !mask);
        return;
    }
    if !matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return;
    }
    let mut first = false;
    with_state(|state| {
        first = state.held & mask == 0;
        state.held |= mask;
    });
    if !first || flags & LLKHF_ALTDOWN != 0 || modifiers_held() {
        return;
    }
    match key {
        Key::Control(control) => with_state(|state| {
            let permitted = match control {
                RecordingControl::Pause => state.recording,
                RecordingControl::Resume => !state.recording,
                RecordingControl::Stop => true,
            };
            if permitted && (control == RecordingControl::Stop || state.batch.control.is_none()) {
                state.batch.control = Some(control);
                state.accepting = false;
            }
        }),
        Key::Action => {
            if active_target(event_tick).is_some_and(foreground_matches) {
                with_state(|state| state.push(Action::Shortcut { key: Shortcut::F8 }));
            }
        }
    }
}

fn modifiers_held() -> bool {
    // Query only modifier state; never translate keys to text.
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|modifier| unsafe { GetAsyncKeyState(i32::from(modifier)) } < 0)
}

unsafe extern "system" fn mouse_event(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && data != 0
        && matches!(
            message as u32,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEWHEEL | WM_MOUSEHWHEEL
        )
    {
        // Windows owns this hook payload for the duration of HC_ACTION.
        let event = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        if event.flags & LLMHF_INJECTED == 0
            && let Some(target) = active_target(event.time)
            && let Some(point) = local_point(target, event.pt, message as u32 == WM_LBUTTONDOWN)
            && let Some(action) = mouse_action(message as u32, event.mouseData, point)
        {
            with_state(|state| state.push(action));
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

fn foreground_matches(target: Identity) -> bool {
    // HWND is compared with the current foreground identity at callback time.
    (unsafe { GetForegroundWindow() == target.hwnd() && IsIconic(target.hwnd()) == 0 })
        && target.matches()
}

fn local_point(target: Identity, mut point: POINT, left_click: bool) -> Option<TargetPoint> {
    let mut rect = RECT::default();
    let over_indicator = CALLBACK.with_borrow(|slot| {
        slot.as_ref()
            .and_then(|state| state.indicator_bounds)
            .is_some_and(|bounds| {
                (bounds.left..bounds.right).contains(&point.x)
                    && (bounds.top..bounds.bottom).contains(&point.y)
            })
    });
    if over_indicator || !foreground_matches(target) {
        return None;
    }
    let profile = CALLBACK.with_borrow(|slot| slot.as_ref().and_then(|state| state.click_profile));
    let qualification = profile
        .filter(|profile| {
            left_click
                && !modifiers_held()
                && profile.matches_content()
                && external_click_at(*profile, point)
        })
        .and_then(|profile| target_click_dpi(target.hwnd(), profile.profile()));
    // Hit test the event's supplied position, then map it into the selected client.
    let fits = unsafe {
        let hit = WindowFromPoint(point);
        !hit.is_null()
            && GetAncestor(hit, GA_ROOT) == target.hwnd()
            && ScreenToClient(target.hwnd(), &mut point) != 0
            && GetClientRect(target.hwnd(), &mut rect) != 0
    };
    if !fits
        || !foreground_matches(target)
        || !(0..rect.right).contains(&point.x)
        || !(0..rect.bottom).contains(&point.y)
    {
        return None;
    }
    Some(TargetPoint {
        qualification: qualification
            .filter(|stamp| target_click_dpi(target.hwnd(), stamp.profile) == Some(*stamp)),
        space: CoordinateSpace::TargetClientPixels,
        x: point.x,
        y: point.y,
        width: rect.right,
        height: rect.bottom,
    })
}

fn mouse_action(message: u32, data: u32, point: TargetPoint) -> Option<Action> {
    let delta = (data >> 16) as i16;
    match message {
        WM_LBUTTONDOWN => Some(Action::Click {
            button: MouseButton::Left,
            point,
        }),
        WM_RBUTTONDOWN => Some(Action::Click {
            button: MouseButton::Right,
            point,
        }),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL if delta != 0 => Some(Action::Scroll {
            axis: if message == WM_MOUSEWHEEL {
                ScrollAxis::Vertical
            } else {
                ScrollAxis::Horizontal
            },
            delta,
            point,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_input_from_before_arming_is_rejected_even_across_tick_wrap() {
        assert!(!after_arm(90, 100));
        assert!(!after_arm(100, 100));
        assert!(after_arm(101, 100));
        assert!(!after_arm(u32::MAX, 1));
        assert!(after_arm(1, u32::MAX));
    }

    #[test]
    fn only_f8_is_a_workflow_key() {
        assert!(matches!(
            classify_key(u32::from(VK_F8)),
            Some((Key::Action, _))
        ));
        for key in [VK_F6, VK_F7, VK_F9] {
            assert!(matches!(
                classify_key(u32::from(key)),
                Some((Key::Control(_), _))
            ));
        }
        for key in [0x41, 0x30, 0x20, 0x0d, 0x79, u32::MAX] {
            assert!(classify_key(key).is_none());
        }
    }

    #[test]
    fn mouse_actions_keep_signed_wheel_delta_and_ignore_motion() {
        let point = TargetPoint {
            qualification: None,
            space: CoordinateSpace::TargetClientPixels,
            x: 10,
            y: 20,
            width: 100,
            height: 100,
        };
        let data = u32::from((-120_i16) as u16) << 16;
        assert_eq!(
            mouse_action(WM_MOUSEWHEEL, data, point),
            Some(Action::Scroll {
                axis: ScrollAxis::Vertical,
                delta: -120,
                point,
            })
        );
        assert!(mouse_action(WM_MOUSEMOVE, data, point).is_none());
    }
}
