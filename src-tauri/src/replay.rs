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
use tauri::Emitter;

#[derive(Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStatus {
    pub plan_id: Option<u64>,
    pub approval: Option<ReplayApproval>,
    pub confirmation: Option<ReplayApproval>,
    pub external: bool,
    pub outcome: Option<Outcome>,
    pub manual: bool,
    pub step: Option<showhow_core::ReplayStep>,
    phase: Phase,
    pub error: Option<AppError>,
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
    let external = if target.0 == showhow_platform::RECEIVER_TARGET {
        None
    } else {
        Some((target.clone(), replay.catalog.resolve(&target)?))
    };
    let service = state
        .recording
        .as_ref()
        .ok_or(ReplayError::InvalidState.as_app_error())?;
    let mut prepared = lock(&replay.prepared);
    let plan = service.prepare_replay_plan(revision, target)?;
    #[cfg(windows)]
    let plan = if external.is_some() {
        plan.for_external_target()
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
        let Prepared { plan, external } = {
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
                    (id, external),
                );
                let last_outcome = lock(&status).outcome;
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
fn publish(app: &tauri::AppHandle, state: &Mutex<ReplayStatus>, value: ReplayStatus) {
    *lock(state) = value.clone();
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
    ),
) -> Result<(), AppError> {
    let (id, external) = destination;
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
                },
            );
        },
    );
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
    update: impl Fn(Phase, &ApprovedReplay, Option<Outcome>),
) -> Result<(), AppError> {
    use showhow_core::ReplayState;
    let mut pending = None;
    let mut focus_deadline = None;
    let mut focused_since = None;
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
                focus_deadline = Some(Instant::now() + Duration::from_secs(10));
                focused_since = None;
                outcome = None;
                update(Phase::FocusReceiver, approved, outcome);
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
        if !receiver.ready_for_handoff() {
            focused_since = None;
        }
        if let Some(step) = pending {
            if focus_deadline.is_some_and(|expires| Instant::now() >= expires) {
                return Err(ReplayError::FocusTimeout.as_app_error());
            }
            let ready = receiver.ready_for_handoff()
                && focused_since.get_or_insert_with(Instant::now).elapsed()
                    >= Duration::from_millis(250);
            if approved.is_manual() || ready {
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
                                            action: Action::Shortcut { key: Shortcut::F8 },
                                        },
                                        image: None,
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
                        () => !!button('Prepare for controlled receiver') &&
                            button('Prepare for controlled receiver').disabled && click('Editor'),
                        () => click('Save All Changes'),
                        () => Boolean(document.querySelector('dialog:modal')?.textContent.includes('Changes applied')) && click('OK'),
                        () => !!button('Save All Changes') && button('Save All Changes').disabled && click('Replay'),
                        () => click('Prepare for controlled receiver'),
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
