use crate::foundation::AppState;
use showhow_core::{AppError, ReplayApproval, ReplayError, ReplayPlan, ReplayRevision, TargetId};
use std::sync::Mutex;
use tauri::State;

#[cfg(windows)]
use showhow_core::{
    ApprovedReplay, ReplayIntervention, ReplayLease, ReplayMonitorEvent, ReplayMonitorPhase,
    SessionLock,
};
#[cfg(windows)]
use std::{
    sync::{Arc, mpsc},
    thread::JoinHandle,
    time::{Duration, Instant},
};
#[cfg(windows)]
use tauri::{Emitter, Manager};

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStatus {
    pub target_name: Option<String>,
    pub plan_id: Option<u64>,
    pub approval: Option<ReplayApproval>,
    pub confirmation: Option<ReplayApproval>,
    pub external: bool,
    pub outcome: Option<Outcome>,
    pub manual: bool,
    pub step: Option<showhow_core::ReplayStep>,
    phase: Phase,
    pub error: Option<AppError>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_mismatch: Option<showhow_core::ReplayClickMismatch>,
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    SubmittedAndObserved,
    UserConfirmed,
    FailedOrUncertain,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
enum Phase {
    #[default]
    Idle,
    #[cfg(windows)]
    Starting,
    #[cfg(windows)]
    Waiting,
    #[cfg(windows)]
    FocusReceiver,
    #[cfg(windows)]
    AwaitingOutcome,
    #[cfg(windows)]
    Paused,
    #[cfg(windows)]
    Complete,
    #[cfg(windows)]
    Stopped,
}

#[derive(Default)]
pub struct Replay {
    prepared: Mutex<Option<Prepared>>,
    #[cfg(windows)]
    catalog: showhow_platform::ReplayCatalog,
    #[cfg(windows)]
    worker: Mutex<Option<Worker>>,
    #[cfg(windows)]
    status: Arc<Mutex<ReplayStatus>>,
}

struct Prepared {
    plan: ReplayPlan,
    #[cfg(windows)]
    target_name: String,
    #[cfg(windows)]
    external: Option<(TargetId, showhow_platform::ExternalReplayTarget)>,
}

#[cfg(windows)]
struct Worker {
    commands: mpsc::SyncSender<Control>,
    latch: Arc<ReplayIntervention>,
    join: JoinHandle<()>,
}

#[cfg(windows)]
enum Control {
    Step(ReplayApproval),
    Outcome(ReplayApproval, bool),
    Pause,
    Resume,
}

#[tauri::command]
pub fn discover_replay_targets(
    replay: State<'_, Replay>,
) -> Result<Vec<showhow_core::RecordingTarget>, AppError> {
    #[cfg(windows)]
    {
        replay.catalog.discover()
    }
    #[cfg(not(windows))]
    {
        let _ = replay;
        Ok(Vec::new())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[tauri::command]
pub fn prepare_replay(
    state: State<'_, AppState>,
    replay: State<'_, Replay>,
    revision: ReplayRevision,
    target: TargetId,
) -> Result<ReplayPreview, AppError> {
    #[cfg(windows)]
    let external = if matches!(
        target.0.as_str(),
        showhow_platform::RECEIVER_TARGET | "showhow-manual-review"
    ) {
        None
    } else {
        Some((target.clone(), replay.catalog.resolve(&target)?))
    };
    let service = state
        .recording
        .as_ref()
        .ok_or(ReplayError::InvalidState.as_app_error())?;
    let mut prepared = lock(&replay.prepared);
    #[cfg(windows)]
    let manual = target.0 == "showhow-manual-review";
    let plan = service.prepare_replay_plan(revision, target)?;
    #[cfg(windows)]
    let target_name = external
        .as_ref()
        .map_or(
            if manual {
                "Manual review"
            } else {
                "ShowHow controlled receiver"
            },
            |(_, selected)| selected.display_name(),
        )
        .to_owned();
    #[cfg(windows)]
    let plan = if let Some((_, selected)) = &external {
        plan.for_external_profile(
            selected.replay_click_context(),
            selected.profile() == showhow_core::ClickProfile::ExcelWorksheet,
        )
    } else if manual {
        plan.for_manual_review()
    } else {
        plan
    };
    let preview = ReplayPreview {
        id: plan.id(),
        steps: plan.steps().to_vec(),
    };
    *prepared = Some(Prepared {
        plan,
        #[cfg(windows)]
        external,
        #[cfg(windows)]
        target_name,
    });
    Ok(preview)
}

#[derive(serde::Serialize)]
pub struct ReplayPreview {
    id: u64,
    steps: Vec<showhow_core::ReplayStep>,
}

#[tauri::command]
pub fn approve_replay(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    replay: State<'_, Replay>,
    id: u64,
) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        let service = state
            .recording
            .as_ref()
            .ok_or(ReplayError::InvalidState.as_app_error())?;
        let mut worker = lock(&replay.worker);
        if worker
            .as_ref()
            .is_some_and(|active| !active.join.is_finished())
        {
            return Err(AppError::BUSY);
        }
        if let Some(previous) = worker.take()
            && previous.join.join().is_err()
        {
            return Err(ReplayError::InvalidState.as_app_error());
        }
        let Prepared {
            plan,
            external,
            target_name,
        } = {
            let mut prepared = lock(&replay.prepared);
            if prepared.as_ref().map(|value| value.plan.id()) != Some(id) {
                return Err(AppError::STALE);
            }
            prepared.take().ok_or(AppError::STALE)?
        };
        if let Some((ref target, selected)) = external
            && replay.catalog.resolve(target)? != selected
        {
            return Err(AppError::STALE);
        }
        let is_external = external.is_some();
        let owner = app
            .get_webview_window("main")
            .and_then(|window| window.hwnd().ok())
            .map_or(0, |hwnd| hwnd.0 as usize);
        let (approved, runtime) = service.reserve_replay(plan, id)?;
        let latch = Arc::new(ReplayIntervention::default());
        let (commands, receiver) = mpsc::sync_channel(4);
        let task_latch = Arc::clone(&latch);
        let status = Arc::clone(&replay.status);
        publish(
            &app,
            &status,
            ReplayStatus {
                plan_id: Some(id),
                phase: Phase::Starting,
                target_name: Some(target_name),
                external: is_external,
                ..ReplayStatus::default()
            },
        );
        let result = std::thread::Builder::new()
            .name("showhow-replay".into())
            .spawn(move || {
                let outcome = run(
                    approved,
                    runtime,
                    receiver,
                    task_latch,
                    &app,
                    &status,
                    (id, external, owner),
                );
                let (last_outcome, click_mismatch) = {
                    let snapshot = lock(&status);
                    (snapshot.outcome, snapshot.click_mismatch)
                };
                publish(
                    &app,
                    &status,
                    ReplayStatus {
                        plan_id: Some(id),
                        phase: if outcome.is_ok() {
                            Phase::Complete
                        } else {
                            Phase::Stopped
                        },
                        error: outcome.err(),
                        click_mismatch,
                        external: is_external,
                        outcome: if is_external && outcome.is_err() {
                            Some(Outcome::FailedOrUncertain)
                        } else {
                            last_outcome
                        },
                        ..ReplayStatus::default()
                    },
                );
            });
        match result {
            Ok(join) => {
                *worker = Some(Worker {
                    commands,
                    latch,
                    join,
                })
            }
            Err(_) => {
                let error = ReplayError::InvalidState.as_app_error();
                *lock(&replay.status) = ReplayStatus {
                    plan_id: Some(id),
                    phase: Phase::Stopped,
                    error: Some(error),
                    ..ReplayStatus::default()
                };
                return Err(error);
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (app, state, replay, id);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

#[tauri::command]
pub fn get_replay_status(replay: State<'_, Replay>) -> ReplayStatus {
    #[cfg(windows)]
    {
        lock(&replay.status).clone()
    }
    #[cfg(not(windows))]
    {
        let _ = replay;
        ReplayStatus::default()
    }
}

#[tauri::command]
pub fn approve_replay_step(
    replay: State<'_, Replay>,
    approval: ReplayApproval,
) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        replay.send(approval.plan_id, Control::Step(approval))
    }
    #[cfg(not(windows))]
    {
        let _ = (replay, approval);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

#[tauri::command]
pub fn confirm_replay_outcome(
    replay: State<'_, Replay>,
    confirmation: ReplayApproval,
    confirmed: bool,
) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        replay.send(
            confirmation.plan_id,
            Control::Outcome(confirmation, confirmed),
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (replay, confirmation, confirmed);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

#[tauri::command]
pub fn pause_replay(replay: State<'_, Replay>, id: u64) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        replay.send(id, Control::Pause)
    }
    #[cfg(not(windows))]
    {
        let _ = (replay, id);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

#[tauri::command]
pub fn resume_replay(replay: State<'_, Replay>, id: u64) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        replay.send(id, Control::Resume)
    }
    #[cfg(not(windows))]
    {
        let _ = (replay, id);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

#[tauri::command]
pub fn cancel_replay(replay: State<'_, Replay>, id: u64) -> Result<(), AppError> {
    #[cfg(windows)]
    {
        let mut prepared = lock(&replay.prepared);
        if prepared.as_ref().map(|value| value.plan.id()) == Some(id) {
            prepared.take();
            return Ok(());
        }
        drop(prepared);
        let worker = lock(&replay.worker);
        if lock(&replay.status).plan_id != Some(id) {
            return Err(AppError::STALE);
        }
        let worker = worker.as_ref().ok_or(AppError::STALE)?;
        worker.latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::UserStop,
        );
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (replay, id);
        Err(ReplayError::InvalidState.as_app_error())
    }
}

impl Replay {
    pub fn request_stop(&self) {
        #[cfg(windows)]
        if let Some(worker) = lock(&self.worker).as_ref() {
            worker.latch.observe(
                ReplayMonitorPhase::Interactive,
                ReplayMonitorEvent::Shutdown,
            );
        }
    }
    #[cfg(windows)]
    fn send(&self, id: u64, control: Control) -> Result<(), AppError> {
        let worker = lock(&self.worker);
        let status = lock(&self.status);
        if status.plan_id != Some(id) {
            return Err(AppError::STALE);
        }
        if let Control::Step(approval) = control
            && status.approval != Some(approval)
        {
            return Err(AppError::STALE);
        }
        if let Control::Outcome(confirmation, _) = control
            && status.confirmation != Some(confirmation)
        {
            return Err(AppError::STALE);
        }
        let worker = worker.as_ref().ok_or(AppError::STALE)?;
        worker
            .commands
            .try_send(control)
            .map_err(|_| AppError::BUSY)
    }

    pub fn shutdown(&self) {
        #[cfg(windows)]
        if let Some(worker) = lock(&self.worker).take() {
            worker.latch.observe(
                ReplayMonitorPhase::Interactive,
                ReplayMonitorEvent::Shutdown,
            );
            let _ = worker.join.join();
        }
    }
}

#[cfg(windows)]
fn publish(app: &tauri::AppHandle, state: &Mutex<ReplayStatus>, mut value: ReplayStatus) {
    {
        let mut current = lock(state);
        if value.target_name.is_none() && value.plan_id == current.plan_id {
            value.target_name.clone_from(&current.target_name);
        }
        *current = value.clone();
    }
    let _ = app.emit_to("main", "showhow:replay-progress", value);
}

#[cfg(windows)]
fn run(
    mut approved: ApprovedReplay,
    _runtime: ReplayLease,
    commands: mpsc::Receiver<Control>,
    latch: Arc<ReplayIntervention>,
    app: &tauri::AppHandle,
    status: &Mutex<ReplayStatus>,
    destination: (
        u64,
        Option<(TargetId, showhow_platform::ExternalReplayTarget)>,
        usize,
    ),
) -> Result<(), AppError> {
    let (id, external, owner) = destination;
    let is_external = external.is_some();
    let mut desktop = showhow_platform::WindowsSessionLock.acquire()?;
    let seed = (uuid::Uuid::new_v4().as_u128() as usize) >> 1;
    let mut receiver = match external {
        Some((target_id, target)) => showhow_platform::WindowsReplay::open_external(
            Arc::clone(&latch),
            seed,
            target,
            target_id,
        ),
        None => showhow_platform::WindowsReplay::open(Arc::clone(&latch), seed),
    }
    .map_err(ReplayError::as_app_error)?;
    let result = run_steps(
        &mut approved,
        &commands,
        &latch,
        &mut receiver,
        owner,
        |phase, approved, outcome| {
            if phase == Phase::Complete {
                let mut current = lock(status);
                current.outcome = outcome;
                current.confirmation = None;
                return;
            }
            let waiting = phase == Phase::Waiting;
            publish(
                app,
                status,
                ReplayStatus {
                    plan_id: Some(id),
                    phase,
                    approval: waiting.then(|| approved.next_approval()).flatten(),
                    confirmation: approved.outcome_confirmation(),
                    external: is_external,
                    outcome,
                    manual: waiting && approved.is_manual(),
                    step: approved.current_step().cloned(),
                    error: None,
                    click_mismatch: None,
                    target_name: None,
                },
            );
        },
    );
    if matches!(result, Err(error) if matches!(error.code, "geometry_change" | "display_change" | "replay_target"))
        && let Some(showhow_core::ReplayStep {
            operation: showhow_core::ReplayOperation::LeftClick { point },
            ..
        }) = approved.current_step()
    {
        let mismatch = receiver.external_click_mismatch(*point);
        lock(status).click_mismatch = mismatch;
    }
    drop(receiver);
    let cleanup = desktop.release();
    result.and(cleanup)
}

#[cfg(windows)]
fn run_steps(
    approved: &mut ApprovedReplay,
    commands: &mpsc::Receiver<Control>,
    latch: &ReplayIntervention,
    receiver: &mut showhow_platform::WindowsReplay,
    owner: usize,
    update: impl Fn(Phase, &ApprovedReplay, Option<Outcome>),
) -> Result<(), AppError> {
    use showhow_core::ReplayState;
    let mut pending = None;
    let mut focus_deadline = None;
    let mut focus_requested = false;
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut outcome = None;
    update(Phase::Waiting, approved, outcome);
    loop {
        receiver.poll();
        latch.check().map_err(ReplayError::as_app_error)?;
        if Instant::now() >= deadline {
            return Err(ReplayError::SessionTimeout.as_app_error());
        }
        match commands.try_recv() {
            Ok(Control::Step(step))
                if pending.is_none() && approved.next_approval() == Some(step) =>
            {
                pending = Some(step);
                focus_requested = false;
                focus_deadline = Some(Instant::now() + Duration::from_secs(10));
                outcome = None;
                if !approved.is_manual() {
                    receiver.arm_handoff();
                    update(Phase::FocusReceiver, approved, outcome);
                }
            }
            Ok(Control::Pause) if approved.pause().is_ok() => {
                pending = None;
                focus_deadline = None;
                update(Phase::Paused, approved, outcome);
            }
            Ok(Control::Resume) if approved.resume().is_ok() => {
                let phase = if approved.state() == ReplayState::AwaitingOutcome {
                    Phase::AwaitingOutcome
                } else {
                    Phase::Waiting
                };
                update(phase, approved, outcome);
            }
            Ok(Control::Outcome(token, confirmed))
                if approved.outcome_confirmation() == Some(token) =>
            {
                if !confirmed {
                    return Err(ReplayError::UncertainDelivery.as_app_error());
                }
                approved
                    .confirm_outcome(token, latch)
                    .map_err(ReplayError::as_app_error)?;
                outcome = Some(Outcome::UserConfirmed);
                let complete = approved.state() == ReplayState::Complete;
                update(
                    if complete {
                        Phase::Complete
                    } else {
                        Phase::Waiting
                    },
                    approved,
                    outcome,
                );
                if complete {
                    return Ok(());
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(ReplayError::Cancelled.as_app_error());
            }
            _ => {}
        }
        if let Some(step) = pending {
            if focus_deadline.is_some_and(|expires| Instant::now() >= expires) {
                return Err(ReplayError::FocusTimeout.as_app_error());
            }
            if !approved.is_manual()
                && !focus_requested
                && showhow_platform::WindowsReplay::inputs_released()
            {
                focus_requested = true;
                receiver.request_target_focus(owner, latch);
            }
            if approved.is_manual() || receiver.handoff_is_stable() {
                approved
                    .approve_step(step, receiver, latch)
                    .map_err(ReplayError::as_app_error)?;
                if approved.state() == ReplayState::Complete {
                    return Ok(());
                }
                pending = None;
                focus_deadline = None;
                let phase = if approved.state() == ReplayState::AwaitingOutcome {
                    outcome = Some(Outcome::SubmittedAndObserved);
                    Phase::AwaitingOutcome
                } else {
                    Phase::Waiting
                };
                update(phase, approved, outcome);
                if phase == Phase::AwaitingOutcome {
                    receiver.request_confirmation_focus(owner, latch);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use showhow_core::{Action, Shortcut, StoredSource, StoredStep, WorkflowData};
    use tauri::Manager;
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            FindWindowW, GetWindowThreadProcessId, SetForegroundWindow,
        },
        w,
    };

    #[test]
    #[ignore = "requires an explicitly supplied disposable blank Excel workbook on the Windows desktop"]
    fn live_tauri_external_excel_click_handoff() {
        use showhow_core::{
            ClickProfile, ClickQualification, CoordinateSpace, MouseButton, TargetPoint,
        };
        use windows_sys::Win32::{
            Foundation::{HWND, POINT, RECT},
            Graphics::Gdi::ClientToScreen,
            UI::{
                HiDpi::{GetDpiForSystem, GetDpiForWindow},
                Input::KeyboardAndMouse::{
                    KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VK_MENU, VK_RETURN,
                    VK_TAB, keybd_event, mouse_event,
                },
                WindowsAndMessaging::{
                    GA_ROOT, GUITHREADINFO, GetAncestor, GetClientRect, GetCursorPos,
                    GetForegroundWindow, GetGUIThreadInfo, SetCursorPos, WindowFromPoint,
                },
            },
        };
        let workbook = std::env::var("SHOWHOW_TEST_BLANK_EXCEL_HWND")
            .unwrap()
            .parse::<usize>()
            .unwrap();
        let hwnd = workbook as HWND;
        assert_eq!(unsafe { FindWindowW(w!("XLMAIN"), std::ptr::null()) }, hwnd);
        assert_eq!(
            showhow_platform::ReplayCatalog::default()
                .discover()
                .unwrap()
                .len(),
            1,
            "the disposable workbook must be the only eligible Excel window"
        );
        let thread = unsafe { GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) };
        assert_ne!(thread, 0);
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let mut sheet = RECT::default();
        let mut client = RECT::default();
        let mut sheet_origin = POINT::default();
        let mut client_origin = POINT::default();
        let mut cursor = POINT::default();
        let point = unsafe {
            assert_ne!(GetGUIThreadInfo(thread, &mut info), 0);
            assert!(!info.hwndFocus.is_null());
            assert_eq!(GetAncestor(info.hwndFocus, GA_ROOT), hwnd);
            assert_ne!(GetClientRect(info.hwndFocus, &mut sheet), 0);
            assert_ne!(GetClientRect(hwnd, &mut client), 0);
            assert_ne!(ClientToScreen(info.hwndFocus, &mut sheet_origin), 0);
            assert_ne!(ClientToScreen(hwnd, &mut client_origin), 0);
            assert_ne!(GetCursorPos(&mut cursor), 0);
            let mut offset_x = sheet.right / 3;
            let offset_y = sheet.bottom / 3;
            if (sheet_origin.x + offset_x, sheet_origin.y + offset_y) == (cursor.x, cursor.y) {
                offset_x = sheet.right * 2 / 3;
            }
            TargetPoint {
                space: CoordinateSpace::TargetClientPixels,
                x: sheet_origin.x - client_origin.x + offset_x,
                y: sheet_origin.y - client_origin.y + offset_y,
                width: client.right,
                height: client.bottom,
                qualification: Some(ClickQualification {
                    profile: ClickProfile::ExcelWorksheet,
                    dpi: GetDpiForWindow(hwnd),
                    system_dpi: GetDpiForSystem(),
                }),
            }
        };
        let app = crate::build_app(Arc::new(crate::recording::DesktopEvents::default())).unwrap();
        let handle = app.handle().clone();
        let service = handle.state::<AppState>().recording.clone().unwrap();
        service
            .import_package(
                service.snapshot().revision,
                false,
                WorkflowData {
                    title: "Disposable Excel click probe".into(),
                    description: String::new(),
                    next_step_id: 2,
                    steps: vec![StoredStep {
                        id: 1,
                        instruction: "Select a blank cell".into(),
                        image: None,
                        source: StoredSource::Recorded {
                            sequence: 1,
                            action: Action::Click {
                                button: MouseButton::Left,
                                point,
                            },
                        },
                    }],
                },
            )
            .unwrap();
        let webview = handle.get_webview_window("main").unwrap();
        let driver = std::thread::spawn(move || {
            let run = || -> Result<(), String> {
                // Use the actual bundled React controls and the registered production IPC.
                webview.eval(r#"(() => {
                    const click = name => {
                        const b = [...document.querySelectorAll('button')].find(
                            x => !x.disabled && (x.getAttribute('aria-label') || x.textContent.trim()) === name);
                        if (!b) return false;
                        b.click();
                        return true;
                    };
                    const actions = [
                        () => click('Replay'), () => click('Find external windows'),
                        () => {
                            const choice = document.querySelector('option[value^="external-excel-"]');
                            if (!choice) return false;
                            const select = choice.parentElement;
                            select.value = choice.value;
                            select.dispatchEvent(new Event('change', { bubbles: true }));
                            return true;
                        },
                        () => click('Prepare replay plan'), () => click('Review plan approval'),
                        () => click('Continue'),
                    ];
                    let i = 0;
                    const timer = setInterval(() => {
                        if (actions[i]()) i++;
                        if (i === actions.length) clearInterval(timer);
                    }, 100);
                    setTimeout(() => clearInterval(timer), 15000);
                })()"#).map_err(|error| error.to_string())?;
                let approval_mode = std::env::var("SHOWHOW_TEST_NATIVE_APPROVAL").ok();
                let approval_probe = r#"(nativeApproval => {
                        const timer = setInterval(() => {
                            const button = [...document.querySelectorAll('button')].find(
                                element => !element.disabled && element.textContent.trim() === 'Approve this input');
                            if (!button) return;
                            clearInterval(timer);
                            if (!nativeApproval) { button.click(); return; }
                            button.scrollIntoView({block:'center'});
                            button.focus();
                            const r = button.getBoundingClientRect();
                            const x = Math.round((r.left + r.width / 2) * devicePixelRatio);
                            const y = Math.round((r.top + r.height / 2) * devicePixelRatio);
                            location.hash = 'probe-approve-' + x + '-' + y;
                        }, 100);
                        setTimeout(() => clearInterval(timer), 15000);
                    })"#;
                webview
                    .eval(format!("{approval_probe}({})", approval_mode.is_some()))
                    .map_err(|error| error.to_string())?;
                let replay = handle.state::<Replay>();
                let deadline = Instant::now() + Duration::from_secs(23);
                let mut requested_focus = false;
                let mut approved = false;
                while Instant::now() < deadline {
                    let status = lock(&replay.status).clone();
                    if !approved
                        && let Ok(url) = webview.url()
                        && let Some(point) = url
                            .fragment()
                            .and_then(|hash| hash.strip_prefix("probe-approve-"))
                    {
                        eprintln!("Approval control located via bundled UI");
                        if approval_mode.is_some() {
                            let app_hwnd = webview.hwnd().map_err(|error| error.to_string())?.0;
                            if unsafe { GetForegroundWindow() } != app_hwnd {
                                let _ = webview.set_focus();
                                std::thread::sleep(Duration::from_millis(80));
                            }
                            if unsafe { GetForegroundWindow() } != app_hwnd {
                                return Err(
                                    "ShowHow approval window did not have foreground focus".into(),
                                );
                            }
                            match approval_mode.as_deref() {
                                Some("keyboard") => unsafe {
                                    keybd_event(VK_RETURN as u8, 0, 0, 0);
                                    keybd_event(VK_RETURN as u8, 0, KEYEVENTF_KEYUP, 0);
                                },
                                Some("mouse") => {
                                    let (x, y) = point.split_once('-').ok_or("Invalid UI point")?;
                                    let mut point = POINT {
                                        x: x.parse().map_err(|_| "Invalid UI x coordinate")?,
                                        y: y.parse().map_err(|_| "Invalid UI y coordinate")?,
                                    };
                                    unsafe {
                                        if ClientToScreen(app_hwnd, &mut point) == 0
                                            || GetAncestor(WindowFromPoint(point), GA_ROOT)
                                                != app_hwnd
                                            || SetCursorPos(point.x, point.y) == 0
                                        {
                                            return Err(
                                                "Test approval point is outside the ShowHow window"
                                                    .into(),
                                            );
                                        }
                                        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                                        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                                    }
                                }
                                _ => return Err("Unknown native approval mode".into()),
                            }
                        }
                        approved = true;
                    }
                    if let Some(error) = status.error {
                        return Err(format!("{}: {}", error.code, error.message));
                    }
                    if matches!(status.outcome, Some(Outcome::SubmittedAndObserved)) {
                        return Ok(());
                    }
                    if status.phase == Phase::FocusReceiver && !requested_focus {
                        let hwnd = workbook as HWND;
                        if unsafe { FindWindowW(w!("XLMAIN"), std::ptr::null()) } != hwnd {
                            return Err("The disposable workbook identity changed".into());
                        }
                        // Test handoff only. No keyboard or focus bypass is used.
                        if unsafe { GetForegroundWindow() } == hwnd {
                            eprintln!("Automatic handoff already focused the disposable workbook.");
                        } else if std::env::var_os("SHOWHOW_TEST_NATIVE_ALT_TAB").is_some() {
                            let app_hwnd = webview.hwnd().map_err(|error| error.to_string())?.0;
                            if unsafe { GetForegroundWindow() } != app_hwnd {
                                return Err(
                                    "ShowHow must be foreground for the test Alt+Tab chord".into(),
                                );
                            }
                            unsafe {
                                keybd_event(VK_MENU as u8, 0, 0, 0);
                                keybd_event(VK_TAB as u8, 0, 0, 0);
                                keybd_event(VK_TAB as u8, 0, KEYEVENTF_KEYUP, 0);
                                keybd_event(VK_MENU as u8, 0, KEYEVENTF_KEYUP, 0);
                            }
                        } else if std::env::var_os("SHOWHOW_TEST_MANUAL_FOCUS").is_none() {
                            unsafe {
                                SetForegroundWindow(hwnd);
                            }
                        } else {
                            eprintln!(
                                "Switch to the disposable blank Excel workbook with Alt+Tab, then release input."
                            );
                        }
                        requested_focus = true;
                        eprintln!(
                            "Excel handoff requested; foreground: {}",
                            unsafe { GetForegroundWindow() } == hwnd
                        );
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
                let status = lock(&replay.status).clone();
                Err(format!(
                    "Integrated Excel click did not reach outcome confirmation (approval sent: {approved}, plan active: {}, token present: {}, prepared: {}, hash present: {})",
                    status.plan_id.is_some(),
                    status.approval.is_some(),
                    lock(&replay.prepared).is_some(),
                    webview
                        .url()
                        .ok()
                        .and_then(|url| url.fragment().map(str::to_owned))
                        .is_some()
                ))
            };
            std::thread::sleep(Duration::from_secs(2));
            let result = run();
            handle.state::<Replay>().request_stop();
            handle.exit(0);
            result
        });
        let cleanup = app.handle().clone();
        app.run_return(|_, _| {});
        cleanup.state::<Replay>().shutdown();
        let result = driver.join().unwrap();
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    #[ignore = "opt-in local visual test with synthetic data"]
    fn live_ux_visual_fixture() {
        let app = crate::build_app(Arc::new(crate::recording::DesktopEvents::default())).unwrap();
        let handle = app.handle().clone();
        let (width, height) = match std::env::var("SHOWHOW_VISUAL_SIZE").as_deref() {
            Ok("880x700") => (880, 700),
            Ok("1280x800") => (1280, 800),
            _ => panic!("visual fixture requires an explicit supported size"),
        };
        handle
            .get_webview_window("main")
            .unwrap()
            .set_size(tauri::LogicalSize::new(width, height))
            .unwrap();
        let done = std::path::PathBuf::from(std::env::var_os("SHOWHOW_VISUAL_DONE").unwrap());
        let driver = std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(50);
            while !done.is_file() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(100));
            }
            handle.exit(0);
        });
        app.run_return(|handle, event| {
            if matches!(event, tauri::RunEvent::Ready) {
                use showhow_core::{
                    CoordinateSpace, MouseButton, ScreenshotEncoder, ScreenshotFrame, TargetPoint,
                };
                let sample = showhow_infra::PngPreviewEncoder
                    .encode(ScreenshotFrame {
                        click_marker: Some([64, 90]),
                        rgba: [225, 237, 248, 255].repeat(320 * 180),
                        width: 320,
                        height: 180,
                        dpi: 96,
                    })
                    .unwrap();
                let service = handle.state::<AppState>().recording.clone().unwrap();
                let library = handle.state::<crate::persistence::Library>();
                let repository = library.0.as_ref().unwrap();
                let existing = repository.list().unwrap();
                if !existing.is_empty() {
                    assert_eq!(existing.len(), 3);
                    let saved = existing
                        .iter()
                        .find(|entry| entry.title.as_deref() == Some("Synthetic workflow 3"))
                        .unwrap();
                    assert_eq!(
                        saved.revision,
                        Some(2),
                        "first app process must have updated the same record"
                    );
                    service
                        .load_workflow(
                            repository.as_ref(),
                            &saved.id,
                            service.snapshot().revision,
                            false,
                        )
                        .unwrap();
                    return;
                }
                for index in 1..=3 {
                    service
                        .import_package(
                            service.snapshot().revision,
                            true,
                            WorkflowData {
                                title: format!("Synthetic workflow {index}"),
                                description: String::new(),
                                next_step_id: 25,
                                steps: (1..=24)
                                    .map(|id| StoredStep {
                                        id,
                                        instruction: format!(
                                            "Review sample step {id} in the controlled receiver."
                                        ),
                                        source: StoredSource::Recorded {
                                            sequence: id as usize,
                                            action: if id == 8 {
                                                Action::Click {
                                                    button: MouseButton::Left,
                                                    point: TargetPoint {
                                                        space: CoordinateSpace::TargetClientPixels,
                                                        x: 64,
                                                        y: 90,
                                                        width: 320,
                                                        height: 180,
                                                        qualification: None,
                                                    },
                                                }
                                            } else {
                                                Action::Shortcut { key: Shortcut::F8 }
                                            },
                                        },
                                        image: (id == 8).then(|| sample.clone()),
                                    })
                                    .collect(),
                            },
                        )
                        .unwrap();
                    let status = service.persistence_status();
                    service
                        .save_workflow(
                            repository.as_ref(),
                            status.revision,
                            status.content_revision,
                            None,
                        )
                        .unwrap();
                }
            }
        });
        driver.join().unwrap();
    }

    #[test]
    #[ignore = "requires local Windows 11 WebView and controlled receiver"]
    fn live_tauri_replays_unsaved_f8_workflow() {
        let app = crate::build_app(Arc::new(crate::recording::DesktopEvents::default())).unwrap();
        let handle = app.handle().clone();
        let service = handle.state::<AppState>().recording.clone().unwrap();
        service
            .import_package(
                service.snapshot().revision,
                false,
                WorkflowData {
                    title: "Synthetic F8 acceptance".into(),
                    description: String::new(),
                    next_step_id: 3,
                    steps: (1..=2)
                        .map(|sequence| StoredStep {
                            id: sequence as u64,
                            instruction: if sequence == 1 {
                                "First synthetic F8"
                            } else {
                                "Second synthetic F8"
                            }
                            .into(),
                            source: StoredSource::Recorded {
                                sequence,
                                action: Action::Shortcut { key: Shortcut::F8 },
                            },
                            image: None,
                        })
                        .collect(),
                },
            )
            .unwrap();
        assert!(service.persistence_status().stored.is_none());
        let webview = handle.get_webview_window("main").unwrap();

        let driver = std::thread::spawn(move || {
            let run = || -> Result<(), String> {
                // Operate the actual bundled React UI and IPC. No private
                // library records, test commands, or browser debugging port.
                let script = r#"(() => {
                    const button = (name) => [...document.querySelectorAll('button')]
                        .find((element) => (element.getAttribute("aria-label") || element.textContent.trim()) === name);
                    const click = (name) => {
                        const element = button(name);
                        if (!element || element.disabled) return false;
                        element.click();
                        return true;
                    };
                    const actions = [
                        () => click('Editor'),
                        () => {
                            const input = document.querySelector('input[maxlength="160"]');
                            if (!input) return false;
                            Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')
                                .set.call(input, 'Edited synthetic F8 acceptance');
                            input.dispatchEvent(new Event('input', { bubbles: true }));
                            return true;
                        },
                        () => !!button('Save All Changes') && !button('Save All Changes').disabled && click('Replay'),
                        () => !!button('Prepare replay plan') &&
                            button('Prepare replay plan').disabled && click('Editor'),
                        () => click('Save All Changes'),
                        () => Boolean(document.querySelector('dialog:modal')?.textContent.includes('Changes applied')) && click('OK'),
                        () => !!button('Save All Changes') && button('Save All Changes').disabled && click('Replay'),
                        () => click('Prepare replay plan'),
                        () => click('Review plan approval'),
                        () => click('Continue'),
                        () => click('Approve this input'),
                        () => !!button('Approve this input') && button('Approve this input').parentElement.textContent.includes('Second synthetic F8') && click('Approve this input'),
                    ];
                    let index = 0;
                    const driver = setInterval(() => {
                        if (actions[index]()) index++;
                        if (index === actions.length) clearInterval(driver);
                    }, 100);
                    setTimeout(() => clearInterval(driver), 15000);
                })()"#;
                let deadline = Instant::now() + Duration::from_secs(20);
                let replay = handle.state::<Replay>();
                let mut driven = false;
                while Instant::now() < deadline {
                    // Startup rendering and IPC initialization may take a
                    // moment. Reinstalling is avoided after the first eval.
                    if !driven {
                        std::thread::sleep(Duration::from_secs(2));
                        webview.eval(script).map_err(|error| error.to_string())?;
                        driven = true;
                    }
                    let status = lock(&replay.status).clone();
                    if let Some(error) = status.error {
                        return Err(format!("{}: {}", error.code, error.message));
                    }
                    if status.phase == Phase::Complete {
                        if service.persistence_status().stored.is_some() {
                            return Err("Replay unexpectedly depended on library storage".into());
                        }
                        let old_revision = service.snapshot().content_revision;
                        webview
                            .eval(
                                r#"(() => {
                            const names = ['Library', 'Save Workflow', 'OK', 'Open Workflow', 'Continue'];
                            let i = 0;
                            const timer = setInterval(() => {
                                const button = [...document.querySelectorAll('button')]
                                  .find(x => !x.disabled && (x.getAttribute("aria-label") || x.textContent.trim()) === names[i]);
                                if (button) { i++; button.click(); }
                                if (i === names.length) clearInterval(timer);
                            }, 100);
                            setTimeout(() => clearInterval(timer), 12000);
                        })()"#,
                            )
                            .map_err(|error| error.to_string())?;
                        let until = Instant::now() + Duration::from_secs(12);
                        while Instant::now() < until {
                            if service.persistence_status().stored.is_some()
                                && service.snapshot().content_revision > old_revision
                            {
                                let reopened = service.snapshot().content_revision;
                                webview.eval(r#"(() => {
                                    const names = ['Library', 'Delete', 'Continue'];
                                    let i = 0;
                                    const timer = setInterval(() => {
                                        const button = [...document.querySelectorAll('button')]
                                            .find(x => !x.disabled && (x.getAttribute("aria-label") || x.textContent.trim()) === names[i]);
                                        if (button) { i++; button.click(); }
                                        if (i === names.length) clearInterval(timer);
                                    }, 100);
                                    setTimeout(() => clearInterval(timer), 5000);
                                })()"#).map_err(|error| error.to_string())?;
                                let until = Instant::now() + Duration::from_secs(5);
                                while Instant::now() < until {
                                    let status = service.persistence_status();
                                    if status.stored.is_none() && !status.busy {
                                        if !status.dirty || status.content_revision != reopened {
                                            return Err(
                                                "Library deletion did not preserve the open draft"
                                                    .into(),
                                            );
                                        }
                                        return Ok(());
                                    }
                                    std::thread::sleep(Duration::from_millis(50));
                                }
                                return Err("Confirmed library deletion did not finish".into());
                            }
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        return Err("Saved entry did not reopen from the actual library UI".into());
                    }
                    if status.phase == Phase::FocusReceiver
                        && std::env::var_os("SHOWHOW_TEST_MANUAL_FOCUS").is_none()
                    {
                        // Focus only this process's test receiver. Production
                        // keeps user-driven focus restoration.
                        let window = unsafe {
                            FindWindowW(w!("ShowHowControlledReplayReceiver"), std::ptr::null())
                        };
                        let mut pid = 0;
                        if !window.is_null()
                            && unsafe { GetWindowThreadProcessId(window, &mut pid) } != 0
                            && pid == std::process::id()
                        {
                            unsafe {
                                SetForegroundWindow(window);
                            }
                        }
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err("Integrated workflow did not complete before the deadline".into())
            };
            let result = run();
            handle.state::<Replay>().request_stop();
            handle.exit(0);
            result
        });
        let cleanup = app.handle().clone();
        app.run_return(|_, _| {});
        cleanup.state::<Replay>().shutdown();
        let result = driver.join().unwrap();
        assert!(result.is_ok(), "{result:?}");
    }
}
