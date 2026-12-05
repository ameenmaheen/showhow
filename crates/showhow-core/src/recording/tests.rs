use super::*;
use crate::{Action, InputBatch, InputSample, RecordingOutcome, SessionLease, Shortcut};
use std::collections::VecDeque;

#[derive(Default)]
struct Fake {
    ready_fails: AtomicBool,
    target_lost: AtomicBool,
    fail_close: AtomicBool,
    fail_indicator: AtomicBool,
    panic_poll: AtomicBool,
    poll_gate: Mutex<Option<(SyncSender<()>, Receiver<()>)>>,
    leased: AtomicBool,
    opened: AtomicBool,
    batches: Mutex<VecDeque<InputBatch>>,
    events: Mutex<Vec<RecordingEvent>>,
}

struct Adapter(Arc<Fake>);
struct Lease(Arc<Fake>);

impl WindowCatalog for Fake {
    fn discover(&self) -> Result<Vec<RecordingTarget>, AppError> {
        Ok(vec![RecordingTarget {
            id: target(),
            display_name: "Fixture".into(),
        }])
    }
}

impl NativeInput for Adapter {
    fn open(&self, id: &TargetId) -> Result<Box<dyn InputListener>, AppError> {
        if *id != target() {
            return Err(AppError::INVALID_TARGET);
        }
        Ok(Box::new(Self(self.0.clone())))
    }
}

impl InputListener for Adapter {
    fn initialize(&mut self) -> Result<(), AppError> {
        self.0.opened.store(true, Ordering::Release);
        if self.0.ready_fails.load(Ordering::Acquire) {
            return Err(AppError::LISTENER);
        }
        Ok(())
    }

    fn validate_target(&self) -> Result<(), AppError> {
        if self.0.target_lost.load(Ordering::Acquire) {
            return Err(AppError::INVALID_TARGET);
        }
        Ok(())
    }

    fn poll(&mut self, _: bool) -> InputBatch {
        assert!(
            !self.0.panic_poll.load(Ordering::Acquire),
            "test listener panic"
        );
        let gate = lock(&self.0.poll_gate).take();
        if let Some((entered, resume)) = gate {
            let _ = entered.send(());
            let _ = resume.recv();
        }
        lock(&self.0.batches).pop_front().unwrap_or_default()
    }

    fn indicate(&mut self, _: SessionState, _: usize) -> Result<(), AppError> {
        if self.0.fail_indicator.load(Ordering::Acquire) {
            Err(AppError::INDICATOR)
        } else {
            Ok(())
        }
    }

    fn close(&mut self) -> Result<(), AppError> {
        if self.0.fail_close.load(Ordering::Acquire) {
            return Err(AppError::CLEANUP);
        }
        self.0.opened.store(false, Ordering::Release);
        Ok(())
    }
}

impl SessionLock for Adapter {
    fn acquire(&self) -> Result<Box<dyn SessionLease>, AppError> {
        if self.0.leased.swap(true, Ordering::AcqRel) {
            return Err(AppError::LOCK_BUSY);
        }
        Ok(Box::new(Lease(self.0.clone())))
    }
}

impl SessionLease for Lease {
    fn release(&mut self) -> Result<(), AppError> {
        assert!(!self.0.opened.load(Ordering::Acquire));
        self.0.leased.store(false, Ordering::Release);
        Ok(())
    }

    fn abandon(&mut self) {}
}

impl RecordingEvents for Fake {
    fn publish(&self, event: RecordingEvent) {
        lock(&self.events).push(event);
    }
}

fn target() -> TargetId {
    TargetId("fixture-target".into())
}

fn setup() -> (RecordingService, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    (with_fake(&fake), fake)
}

fn with_fake(fake: &Arc<Fake>) -> RecordingService {
    RecordingService::new(
        SessionCoordinator::default(),
        fake.clone(),
        Arc::new(Adapter(fake.clone())),
        Arc::new(Adapter(fake.clone())),
        fake.clone(),
    )
}

fn wait(mut condition: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(3);
    while !condition() {
        assert!(
            Instant::now() < until,
            "worker did not reach expected state"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn start(service: &RecordingService) -> SessionSnapshot {
    let starting = service
        .start(target(), service.snapshot().revision, false)
        .unwrap();
    assert_eq!(starting.state, SessionState::Starting);
    wait(|| service.snapshot().state == SessionState::Recording);
    service.snapshot()
}

fn command(snapshot: SessionSnapshot) -> SessionCommand {
    SessionCommand {
        session_id: snapshot.session_id.unwrap(),
        revision: snapshot.revision,
    }
}

fn sample(matches: bool) -> InputSample {
    InputSample {
        action: Action::Shortcut { key: Shortcut::F8 },
        observed_at: Instant::now(),
        target_matches: matches,
    }
}

fn push(fake: &Fake, batch: InputBatch) {
    lock(&fake.batches).push_back(batch);
}

#[test]
fn transitions_require_matching_identity_revision_and_state() {
    let (service, fake) = setup();
    let recording = start(&service);
    assert_eq!(
        service.start(target(), recording.revision, false),
        Err(AppError::BUSY)
    );
    assert_eq!(
        service.control(command(recording), RecordingControl::Resume),
        Err(AppError::INVALID_STATE)
    );
    let paused = service
        .control(command(recording), RecordingControl::Pause)
        .unwrap();
    assert_eq!(paused.state, SessionState::Paused);
    assert_eq!(
        service.control(command(recording), RecordingControl::Stop),
        Err(AppError::STALE)
    );
    let resumed = service
        .control(command(paused), RecordingControl::Resume)
        .unwrap();
    assert_eq!(resumed.state, SessionState::Recording);
    let stopped = service
        .control(command(resumed), RecordingControl::Stop)
        .unwrap();
    assert_eq!(stopped.state, SessionState::Stopping);
    wait(|| service.snapshot().state == SessionState::Idle);
    wait(|| lock(&service.worker).as_ref().unwrap().join.is_finished());
    let next = start(&service);
    assert_ne!(resumed.session_id, next.session_id);
    assert!(next.revision > resumed.revision);
    assert_eq!(
        service.control(command(resumed), RecordingControl::Stop),
        Err(AppError::STALE)
    );
    service.shutdown().unwrap();
    assert!(!fake.opened.load(Ordering::Acquire));
    assert!(!fake.leased.load(Ordering::Acquire));
}

#[test]
fn samples_respect_target_pause_order_and_native_controls() {
    let (service, fake) = setup();
    start(&service);
    push(
        &fake,
        InputBatch {
            actions: vec![sample(true), sample(false), sample(true)],
            control: Some(RecordingControl::Pause),
            fault: None,
        },
    );
    wait(|| service.snapshot().state == SessionState::Paused);
    push(
        &fake,
        InputBatch {
            actions: vec![sample(true)],
            control: Some(RecordingControl::Resume),
            fault: None,
        },
    );
    wait(|| service.snapshot().state == SessionState::Recording);
    push(
        &fake,
        InputBatch {
            actions: vec![sample(true)],
            control: Some(RecordingControl::Stop),
            fault: None,
        },
    );
    wait(|| service.snapshot().state == SessionState::Idle);
    let draft = service.draft().unwrap();
    assert_eq!(draft.outcome, Some(RecordingOutcome::Complete));
    assert_eq!(
        draft
            .actions
            .iter()
            .map(|action| action.sequence)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(
        draft
            .actions
            .windows(2)
            .all(|pair| pair[0].elapsed_ms <= pair[1].elapsed_ms)
    );
}

#[test]
fn incompatible_target_and_startup_failure_clean_up() {
    let (service, fake) = setup();
    service
        .start(TargetId("unlisted".into()), 0, false)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Idle);
    assert_eq!(service.snapshot().error, Some(AppError::INVALID_TARGET));
    assert!(service.draft().is_none());
    wait(|| lock(&service.worker).as_ref().unwrap().join.is_finished());
    fake.ready_fails.store(true, Ordering::Release);
    service
        .start(target(), service.snapshot().revision, false)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Idle);
    assert!(!fake.opened.load(Ordering::Acquire));
    assert!(!fake.leased.load(Ordering::Acquire));
    assert_eq!(service.snapshot().error, Some(AppError::LISTENER));
    assert!(service.draft().is_none());
}

#[test]
fn target_loss_and_overflow_end_with_incomplete_outcomes() {
    for error in [AppError::INVALID_TARGET, AppError::OVERFLOW] {
        let (service, fake) = setup();
        start(&service);
        if error == AppError::INVALID_TARGET {
            fake.target_lost.store(true, Ordering::Release);
        } else {
            push(
                &fake,
                InputBatch {
                    fault: Some(error),
                    ..InputBatch::default()
                },
            );
        }
        wait(|| service.snapshot().state == SessionState::Idle);
        assert_eq!(
            service.draft().unwrap().outcome,
            Some(RecordingOutcome::Incomplete { error })
        );
        assert!(lock(&fake.events).iter().any(|event| matches!(
            event, RecordingEvent::Failed { error: actual, .. } if *actual == error
        )));
    }
}

#[test]
fn competing_service_and_cleanup_failure_do_not_release_ownership_early() {
    let (service, fake) = setup();
    let recording = start(&service);
    let competitor = with_fake(&fake);
    competitor.start(target(), 0, false).unwrap();
    wait(|| competitor.snapshot().state == SessionState::Idle);
    assert_eq!(competitor.snapshot().error, Some(AppError::LOCK_BUSY));
    assert!(competitor.draft().is_none());
    fake.fail_close.store(true, Ordering::Release);
    service
        .control(command(recording), RecordingControl::Stop)
        .unwrap();
    wait(|| {
        service.draft().unwrap().outcome
            == Some(RecordingOutcome::Incomplete {
                error: AppError::CLEANUP,
            })
    });
    assert_eq!(service.snapshot().state, SessionState::Stopping);
    assert!(fake.leased.load(Ordering::Acquire));
    assert_eq!(
        service.start(target(), service.snapshot().revision, false),
        Err(AppError::BUSY)
    );
    fake.fail_close.store(false, Ordering::Release);
    wait(|| service.snapshot().state == SessionState::Idle);
    assert!(!fake.leased.load(Ordering::Acquire));
}

#[test]
fn delayed_samples_cannot_cross_session_identity() {
    let mut coordinator = SessionCoordinator::default();
    let first = coordinator.reserve(0, false).unwrap();
    coordinator.transition(SessionState::Stopping);
    coordinator.finish();
    let second = coordinator
        .reserve(coordinator.snapshot().revision, false)
        .unwrap();
    coordinator.activate(second);
    assert!(
        !coordinator
            .record(first, Instant::now(), sample(true))
            .unwrap()
    );
    assert!(
        coordinator
            .record(second, Instant::now(), sample(true))
            .unwrap()
    );
    assert_eq!(coordinator.snapshot().action_count, 1);
}

fn await_worker(service: &RecordingService) {
    wait(|| {
        lock(&service.worker)
            .as_ref()
            .is_some_and(|worker| worker.join.is_finished())
    });
}

fn completed_draft(service: &RecordingService, fake: &Fake) -> RecordingDraft {
    start(service);
    push(
        fake,
        InputBatch {
            actions: vec![sample(true)],
            control: Some(RecordingControl::Stop),
            fault: None,
        },
    );
    await_worker(service);
    let draft = service.draft().unwrap();
    assert_eq!(draft.outcome, Some(RecordingOutcome::Complete));
    assert_eq!(draft.actions.len(), 1);
    draft
}

#[test]
fn approved_failed_startups_preserve_the_previous_completed_draft() {
    for error in [
        AppError::INVALID_TARGET,
        AppError::LOCK_BUSY,
        AppError::LISTENER,
        AppError::INDICATOR,
    ] {
        let (service, fake) = setup();
        let previous = completed_draft(&service, &fake);
        fake.leased
            .store(error == AppError::LOCK_BUSY, Ordering::Release);
        fake.ready_fails
            .store(error == AppError::LISTENER, Ordering::Release);
        fake.fail_indicator
            .store(error == AppError::INDICATOR, Ordering::Release);
        let id = if error == AppError::INVALID_TARGET {
            TargetId("invalid".into())
        } else {
            target()
        };
        service
            .start(id, service.snapshot().revision, true)
            .unwrap();
        await_worker(&service);
        assert_eq!(service.snapshot().state, SessionState::Idle);
        assert_eq!(service.snapshot().error, Some(error));
        let retained = service.draft().unwrap();
        assert_eq!(retained.session_id, previous.session_id);
        assert_eq!(retained.outcome, previous.outcome);
        assert_eq!(retained.actions[0].action, previous.actions[0].action);
        assert!(!fake.opened.load(Ordering::Acquire));
    }
}

#[test]
fn replacement_requires_explicit_approval_bound_to_idle_revision() {
    let (service, fake) = setup();
    let previous = completed_draft(&service, &fake);
    let revision = service.snapshot().revision;
    assert_eq!(
        service.start(target(), revision, false),
        Err(AppError::REPLACE_REQUIRED)
    );
    assert_eq!(
        service.start(target(), revision - 1, true),
        Err(AppError::STALE)
    );
    assert_eq!(service.draft().unwrap().session_id, previous.session_id);
    service.start(target(), revision, true).unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    let current = service.draft().unwrap();
    assert_ne!(current.session_id, previous.session_id);
    assert!(current.actions.is_empty());
    assert_eq!(current.outcome, None);
}

#[test]
fn terminal_target_loss_or_batch_fault_precedes_pending_ui_stop() {
    for error in [AppError::INVALID_TARGET, AppError::OVERFLOW] {
        let (service, fake) = setup();
        let active = start(&service);
        let (entered, pumping) = mpsc::sync_channel(1);
        let (resume, gate) = mpsc::sync_channel(1);
        *lock(&fake.poll_gate) = Some((entered, gate));
        pumping.recv_timeout(Duration::from_secs(3)).unwrap();
        let (reply, _result) = mpsc::sync_channel(1);
        lock(&service.worker)
            .as_ref()
            .unwrap()
            .sender
            .try_send(Request {
                command: command(active),
                control: RecordingControl::Stop,
                reply,
                deadline: Instant::now() + Duration::from_secs(2),
            })
            .ok()
            .unwrap();
        if error == AppError::INVALID_TARGET {
            fake.target_lost.store(true, Ordering::Release);
        } else {
            push(
                &fake,
                InputBatch {
                    fault: Some(error),
                    control: Some(RecordingControl::Stop),
                    ..InputBatch::default()
                },
            );
        }
        resume.send(()).unwrap();
        await_worker(&service);
        assert_eq!(
            service.draft().unwrap().outcome,
            Some(RecordingOutcome::Incomplete { error })
        );
    }
}

#[test]
fn shutdown_during_failed_cleanup_keeps_the_first_fault_and_never_releases_early() {
    let (service, fake) = setup();
    start(&service);
    fake.fail_close.store(true, Ordering::Release);
    push(
        &fake,
        InputBatch {
            fault: Some(AppError::OVERFLOW),
            ..InputBatch::default()
        },
    );
    wait(|| {
        lock(&fake.events).iter().any(|event| {
            matches!(
                event,
                RecordingEvent::Failed {
                    error: AppError::CLEANUP,
                    ..
                }
            )
        })
    });
    assert_eq!(service.shutdown(), Err(AppError::CLEANUP));
    assert_eq!(service.snapshot().state, SessionState::Stopping);
    assert!(fake.leased.load(Ordering::Acquire));
    assert_eq!(
        service.draft().unwrap().outcome,
        Some(RecordingOutcome::Incomplete {
            error: AppError::OVERFLOW
        })
    );
}

#[test]
fn listener_unwind_marks_incomplete_and_checks_cleanup_before_idle() {
    let (service, fake) = setup();
    start(&service);
    fake.panic_poll.store(true, Ordering::Release);
    await_worker(&service);
    assert_eq!(service.snapshot().state, SessionState::Idle);
    assert!(!fake.opened.load(Ordering::Acquire));
    assert!(!fake.leased.load(Ordering::Acquire));
    assert_eq!(
        service.draft().unwrap().outcome,
        Some(RecordingOutcome::Incomplete {
            error: AppError::INTERNAL
        })
    );
}
