use super::*;
use crate::{Action, InputBatch, InputSample, RecordingOutcome, SessionLease, Shortcut};
use std::collections::VecDeque;

#[derive(Default)]
struct Fake {
    ready_fails: AtomicBool,
    target_lost: AtomicBool,
    fail_close: AtomicBool,
    fail_indicator: AtomicBool,
    capture_calls: std::sync::atomic::AtomicUsize,
    capture_gate: Mutex<Option<(SyncSender<()>, Receiver<()>)>>,
    preparation: Mutex<Option<PreparationGate>>,
    capture_failure: Mutex<Option<crate::CaptureFailure>>,
    panic_poll: AtomicBool,
    poll_gate: Mutex<Option<(SyncSender<()>, Receiver<()>)>>,
    leased: AtomicBool,
    opened: AtomicBool,
    batches: Mutex<VecDeque<InputBatch>>,
    events: Mutex<Vec<RecordingEvent>>,
}

struct PreparationGate {
    entered: SyncSender<()>,
    resume: Receiver<()>,
    decision: SyncSender<Result<(), crate::CaptureFailure>>,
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

    fn screenshot(
        &self,
        _: Action,
    ) -> Result<Box<dyn crate::ScreenshotCapture>, crate::CaptureFailure> {
        Ok(Box::new(Adapter(self.0.clone())))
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
    let idle_revision = service.snapshot().revision;
    assert_eq!(
        service.start(target(), idle_revision, false),
        Err(AppError::REPLACE_REQUIRED)
    );
    service.start(target(), idle_revision, true).unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    let next = service.snapshot();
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
        assert!(service.snapshot().startup_failed);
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

impl crate::ScreenshotCapture for Adapter {
    fn capture(
        &self,
        authorization: &dyn crate::CaptureAuthorization,
    ) -> Result<crate::ScreenshotFrame, crate::CaptureFailure> {
        let preparation = lock(&self.0.preparation).take();
        if let Some(gate) = &preparation {
            let _ = gate.entered.send(());
            let _ = gate.resume.recv();
        }
        let decision = authorization.check();
        if let Some(gate) = preparation {
            let _ = gate.decision.send(decision);
        }
        decision?;
        self.0.capture_calls.fetch_add(1, Ordering::AcqRel);
        let gate = lock(&self.0.capture_gate).take();
        if let Some((entered, release)) = gate {
            let _ = entered.send(());
            let _ = release.recv();
        }
        if let Some(error) = *lock(&self.0.capture_failure) {
            return Err(error);
        }
        Ok(crate::ScreenshotFrame {
            click_marker: None,
            rgba: vec![0; 4],
            dpi: 96,
            width: 1,
            height: 1,
        })
    }
}

struct Encoder;
impl crate::ScreenshotEncoder for Encoder {
    fn thumbnail(
        &self,
        asset: &crate::ScreenshotAsset,
        _: u32,
        _: u32,
    ) -> Result<Vec<u8>, crate::CaptureFailure> {
        Ok(asset.rgba.clone())
    }
    fn encode(
        &self,
        _: crate::ScreenshotFrame,
    ) -> Result<crate::EncodedPreview, crate::CaptureFailure> {
        Ok(crate::EncodedPreview {
            bytes: vec![1, 2, 3],
            asset: test_asset(1, 1),
            width: 1,
            height: 1,
        })
    }
}

fn capture_service(fake: &Arc<Fake>, enabled: bool) -> RecordingService {
    let service = with_fake(fake).with_screenshots(Arc::new(Encoder));
    service
        .start_with_capture(target(), 0, false, enabled)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    service
}

fn one_sample(fake: &Fake, matches: bool) {
    push(
        fake,
        InputBatch {
            actions: vec![sample(matches)],
            ..InputBatch::default()
        },
    );
}

#[test]
fn only_accepted_enabled_actions_capture_and_previews_require_the_current_draft() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    one_sample(&fake, false);
    let active = service.snapshot();
    service
        .control(command(active), RecordingControl::Pause)
        .unwrap();
    one_sample(&fake, true);
    wait(|| lock(&fake.batches).is_empty());
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 0);
    assert!(service.draft().unwrap().actions.is_empty());
    service
        .control(command(service.snapshot()), RecordingControl::Resume)
        .unwrap();
    let initial_revision = service.snapshot().content_revision;
    one_sample(&fake, true);
    wait(|| {
        matches!(
            service
                .draft()
                .unwrap()
                .actions
                .first()
                .and_then(|action| action.capture.clone()),
            Some(crate::CaptureState::Captured { .. })
        )
    });
    let draft = service.draft().unwrap();
    assert_eq!(draft.actions[0].sequence, 1);
    assert_eq!(draft.actions[0].session_id, draft.session_id);
    assert!(service.snapshot().content_revision > initial_revision);
    let Some(crate::CaptureState::Captured { image_id, .. }) = &draft.actions[0].capture else {
        panic!("expected preview")
    };
    assert_eq!(
        service
            .preview(draft.session_id, image_id)
            .unwrap()
            .as_ref(),
        &[1, 2, 3]
    );
    assert!(
        service
            .preview(SessionId(draft.session_id.0 + 1), image_id)
            .is_err()
    );
    assert!(service.preview(draft.session_id, "invalid").is_err());
    service
        .control(command(service.snapshot()), RecordingControl::Stop)
        .unwrap();
    await_worker(&service);
    service
        .start_with_capture(target(), service.snapshot().revision, true, true)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    assert!(service.preview(draft.session_id, image_id).is_err());
}

#[test]
fn screenshot_disabled_recording_has_actions_without_requests() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, false);
    one_sample(&fake, true);
    wait(|| service.snapshot().action_count == 1);
    assert!(service.draft().unwrap().actions[0].capture.is_none());
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 0);
}

#[test]
fn target_mismatch_and_capture_failure_keep_order_and_actions() {
    for (error, skipped) in [
        (crate::CaptureFailure::TargetChanged, true),
        (crate::CaptureFailure::TargetMonitorBounds, true),
        (crate::CaptureFailure::Unavailable, false),
    ] {
        let fake = Arc::new(Fake::default());
        *lock(&fake.capture_failure) = Some(error);
        let service = capture_service(&fake, true);
        for sequence in 1..=2 {
            one_sample(&fake, true);
            let expected = if skipped {
                crate::CaptureState::Skipped { reason: error }
            } else {
                crate::CaptureState::Failed { reason: error }
            };
            wait(|| {
                service
                    .draft()
                    .unwrap()
                    .actions
                    .get(sequence - 1)
                    .is_some_and(|action| action.capture.as_ref() == Some(&expected))
            });
            assert_eq!(
                service.draft().unwrap().actions[sequence - 1].sequence,
                sequence
            );
        }
        assert_eq!(service.snapshot().state, SessionState::Recording);
    }
}

#[test]
fn pending_results_are_cancelled_by_pause_stop_and_shutdown_without_waiting_for_capture() {
    for control in [
        Some(RecordingControl::Pause),
        Some(RecordingControl::Stop),
        None,
    ] {
        let fake = Arc::new(Fake::default());
        let service = capture_service(&fake, true);
        let (entered, observed) = mpsc::sync_channel(1);
        let (release, gate) = mpsc::sync_channel(1);
        *lock(&fake.capture_gate) = Some((entered, gate));
        one_sample(&fake, true);
        observed.recv_timeout(Duration::from_secs(3)).unwrap();
        if let Some(control) = control {
            service
                .control(command(service.snapshot()), control)
                .unwrap();
        } else {
            service.shutdown().unwrap();
        }
        assert_eq!(
            service.draft().unwrap().actions[0].capture,
            Some(crate::CaptureState::Skipped {
                reason: crate::CaptureFailure::Cancelled
            })
        );
        release.send(()).unwrap();
        assert_eq!(
            service.draft().unwrap().actions[0].capture,
            Some(crate::CaptureState::Skipped {
                reason: crate::CaptureFailure::Cancelled
            })
        );
    }
}

#[test]
fn bounded_capture_queue_skips_overload_without_dropping_actions() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    let (entered, observed) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    *lock(&fake.capture_gate) = Some((entered, gate));
    one_sample(&fake, true);
    observed.recv_timeout(Duration::from_secs(3)).unwrap();
    for count in 2..=4 {
        one_sample(&fake, true);
        wait(|| service.snapshot().action_count == count);
    }
    wait(|| {
        service.draft().unwrap().actions[3].capture
            == Some(crate::CaptureState::Skipped {
                reason: crate::CaptureFailure::QueueFull,
            })
    });
    let draft = service.draft().unwrap();
    assert!(draft.actions[..3].iter().all(|action| action.capture
        == Some(crate::CaptureState::Skipped {
            reason: crate::CaptureFailure::Superseded
        })));
    release.send(()).unwrap();
}

#[test]
fn encoded_preview_limits_reject_excess_bytes_without_affecting_actions() {
    use crate::capture::{MAX_IMAGE_BYTES, MAX_PREVIEW_BYTES};
    let mut coordinator = SessionCoordinator::default();
    let id = coordinator.reserve(0, false).unwrap();
    coordinator.activate(id);
    for size in [0, MAX_IMAGE_BYTES + 1]
        .into_iter()
        .chain(std::iter::repeat_n(
            MAX_IMAGE_BYTES,
            MAX_PREVIEW_BYTES / MAX_IMAGE_BYTES + 1,
        ))
    {
        coordinator
            .record(id, Instant::now(), sample(true))
            .unwrap();
        let key = coordinator.authorize_capture(id);
        coordinator.complete_capture(
            key,
            Ok(crate::EncodedPreview {
                bytes: vec![0; size],
                asset: test_asset(1, 1),
                width: 1,
                height: 1,
            }),
        );
    }
    let draft = coordinator.draft().unwrap();
    assert_eq!(draft.actions.len(), MAX_PREVIEW_BYTES / MAX_IMAGE_BYTES + 3);
    for action in [
        &draft.actions[0],
        &draft.actions[1],
        draft.actions.last().unwrap(),
    ] {
        assert_eq!(
            action.capture,
            Some(crate::CaptureState::Skipped {
                reason: crate::CaptureFailure::Limit
            })
        );
    }
    assert!(matches!(
        draft.actions[2].capture,
        Some(crate::CaptureState::Captured { .. })
    ));
}

#[test]
fn stale_completion_cannot_attach_to_new_sequence_or_replaced_draft() {
    let mut coordinator = SessionCoordinator::default();
    let first = coordinator.reserve(0, false).unwrap();
    coordinator.activate(first);
    coordinator
        .record(first, Instant::now(), sample(true))
        .unwrap();
    let old = coordinator.authorize_capture(first);
    coordinator
        .record(first, Instant::now(), sample(true))
        .unwrap();
    let current = coordinator.authorize_capture(first);
    coordinator.complete_capture(old, Err(crate::CaptureFailure::Unavailable));
    let draft = coordinator.draft().unwrap();
    assert_eq!(
        draft.actions[0].capture,
        Some(crate::CaptureState::Skipped {
            reason: crate::CaptureFailure::Superseded
        })
    );
    assert_eq!(draft.actions[1].capture, Some(crate::CaptureState::Pending));
    coordinator.transition(SessionState::Stopping);
    coordinator.finish();

    let second = coordinator
        .reserve(coordinator.snapshot().revision, true)
        .unwrap();
    coordinator.activate(second);
    coordinator
        .record(second, Instant::now(), sample(true))
        .unwrap();
    coordinator.authorize_capture(second);
    coordinator.complete_capture(current, Err(crate::CaptureFailure::Unavailable));
    assert_eq!(
        coordinator.draft().unwrap().actions[0].capture,
        Some(crate::CaptureState::Pending)
    );
}

fn preparation_gate(
    fake: &Fake,
) -> (
    Receiver<()>,
    SyncSender<()>,
    Receiver<Result<(), crate::CaptureFailure>>,
) {
    let (entered, observed) = mpsc::sync_channel(1);
    let (release, resume) = mpsc::sync_channel(1);
    let (decision, result) = mpsc::sync_channel(1);
    *lock(&fake.preparation) = Some(PreparationGate {
        entered,
        resume,
        decision,
    });
    (observed, release, result)
}

fn assert_preparation_denied(
    reason: crate::CaptureFailure,
    invalidate: impl FnOnce(&RecordingService, &Fake),
) {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    let (entered, release, result) = preparation_gate(&fake);
    one_sample(&fake, true);
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    invalidate(&service, &fake);
    release.send(()).unwrap();
    assert_eq!(
        result.recv_timeout(Duration::from_secs(3)).unwrap(),
        Err(reason)
    );
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 0);
}

#[test]
fn target_loss_cancels_capture_during_native_preparation() {
    assert_preparation_denied(crate::CaptureFailure::Cancelled, |service, fake| {
        fake.target_lost.store(true, Ordering::Release);
        wait(|| service.snapshot().state == SessionState::Idle);
        assert_eq!(service.snapshot().error, Some(AppError::INVALID_TARGET));
    });
}

#[test]
fn pause_during_native_preparation_denies_capture_even_after_resume() {
    assert_preparation_denied(crate::CaptureFailure::Cancelled, |service, _| {
        service
            .control(command(service.snapshot()), RecordingControl::Pause)
            .unwrap();
        service
            .control(command(service.snapshot()), RecordingControl::Resume)
            .unwrap();
        assert_eq!(service.snapshot().state, SessionState::Recording);
    });
}

#[test]
fn stop_during_native_preparation_denies_capture() {
    assert_preparation_denied(crate::CaptureFailure::Cancelled, |service, _| {
        service
            .control(command(service.snapshot()), RecordingControl::Stop)
            .unwrap();
        wait(|| service.snapshot().state == SessionState::Idle);
    });
}

#[test]
fn newer_action_during_preparation_denies_old_capture_and_keeps_the_new_one() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    let (entered, release, result) = preparation_gate(&fake);
    one_sample(&fake, true);
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    let (new_entered, new_release, new_result) = preparation_gate(&fake);
    one_sample(&fake, true);
    wait(|| service.snapshot().action_count == 2);
    release.send(()).unwrap();
    assert_eq!(
        result.recv_timeout(Duration::from_secs(3)).unwrap(),
        Err(crate::CaptureFailure::Cancelled)
    );
    new_entered.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 0);
    assert_eq!(
        service.draft().unwrap().actions[0].capture,
        Some(crate::CaptureState::Skipped {
            reason: crate::CaptureFailure::Superseded
        })
    );
    new_release.send(()).unwrap();
    assert_eq!(
        new_result.recv_timeout(Duration::from_secs(3)).unwrap(),
        Ok(())
    );
    wait(|| {
        matches!(
            service.draft().unwrap().actions[1].capture,
            Some(crate::CaptureState::Captured { .. })
        )
    });
}

#[test]
fn expiry_during_native_preparation_denies_capture() {
    assert_preparation_denied(crate::CaptureFailure::Expired, |service, _| {
        wait(|| {
            service.draft().unwrap().actions[0].capture
                == Some(crate::CaptureState::Skipped {
                    reason: crate::CaptureFailure::Expired,
                })
        });
    });
}

#[test]
fn shutdown_flag_denies_capture_before_recording_teardown() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    let (entered, release, result) = preparation_gate(&fake);
    one_sample(&fake, true);
    entered.recv_timeout(Duration::from_secs(3)).unwrap();

    let (poll_entered, poll_observed) = mpsc::sync_channel(1);
    let (poll_release, poll_gate) = mpsc::sync_channel(1);
    *lock(&fake.poll_gate) = Some((poll_entered, poll_gate));
    poll_observed.recv_timeout(Duration::from_secs(3)).unwrap();
    service.request_shutdown();
    assert_eq!(service.snapshot().state, SessionState::Recording);
    release.send(()).unwrap();
    assert_eq!(
        result.recv_timeout(Duration::from_secs(3)).unwrap(),
        Err(crate::CaptureFailure::Cancelled)
    );
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 0);
    poll_release.send(()).unwrap();
    service.shutdown().unwrap();
}

#[test]
fn in_flight_result_is_rejected_before_new_capture_starts() {
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    let (entered, observed) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    *lock(&fake.capture_gate) = Some((entered, gate));
    one_sample(&fake, true);
    observed.recv_timeout(Duration::from_secs(3)).unwrap();

    let (new_entered, new_release, new_result) = preparation_gate(&fake);
    one_sample(&fake, true);
    wait(|| service.snapshot().action_count == 2);
    release.send(()).unwrap();
    new_entered.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(fake.capture_calls.load(Ordering::Acquire), 1);
    assert_eq!(
        service.draft().unwrap().actions[0].capture,
        Some(crate::CaptureState::Skipped {
            reason: crate::CaptureFailure::Superseded
        })
    );
    new_release.send(()).unwrap();
    assert_eq!(
        new_result.recv_timeout(Duration::from_secs(3)).unwrap(),
        Ok(())
    );
    wait(|| {
        matches!(
            service.draft().unwrap().actions[1].capture,
            Some(crate::CaptureState::Captured { .. })
        )
    });
}

fn test_asset(width: u32, height: u32) -> crate::ScreenshotAsset {
    crate::ScreenshotAsset {
        rgba: vec![0; width as usize * height as usize * 4],
        metadata: crate::AssetMetadata {
            click_marker: None,
            width,
            height,
            source_width: width,
            source_height: height,
            dpi: 96,
            coordinate_space: crate::ImageCoordinateSpace::TargetWindowPixels,
        },
    }
}

fn edit(service: &RecordingService, change: crate::workflow::WorkflowEdit) -> Result<(), AppError> {
    let (snapshot, draft) = service.review();
    service
        .edit_workflow(crate::WorkflowCommand {
            session_id: draft.unwrap().session_id,
            content_revision: snapshot.content_revision,
            edit: change,
        })
        .map(|_| ())
}

#[test]
fn completed_recording_can_be_edited_without_changing_action_payloads_or_ids() {
    use crate::workflow::{MoveDirection, StepSource, WorkflowEdit};
    let (service, fake) = setup();
    let recorded = completed_draft(&service, &fake);
    let original = &recorded.workflow.as_ref().unwrap().steps[0];
    edit(
        &service,
        WorkflowEdit::SetDetails {
            title: "Guide".into(),
            description: "Context".into(),
        },
    )
    .unwrap();
    edit(
        &service,
        WorkflowEdit::SetInstruction {
            step_id: original.id,
            instruction: "Describe the action".into(),
        },
    )
    .unwrap();
    edit(
        &service,
        WorkflowEdit::AddManual {
            instruction: "Document only".into(),
        },
    )
    .unwrap();
    let draft = service.draft().unwrap();
    let view = draft.workflow.unwrap();
    let manual_id = view.steps[1].id;
    edit(
        &service,
        WorkflowEdit::Move {
            step_id: manual_id,
            direction: MoveDirection::Up,
        },
    )
    .unwrap();
    let view = service.draft().unwrap().workflow.unwrap();
    assert_eq!(view.title, "Guide");
    assert_eq!(view.description, "Context");
    assert!(matches!(view.steps[0].source, StepSource::Manual));
    assert_eq!(view.steps[0].id, manual_id);
    assert_eq!(view.steps[1].id, original.id);
    assert_eq!(view.steps[1].instruction, "Describe the action");
    assert!(
        matches!(view.steps[1].source, StepSource::Recorded { sequence: 1, action } if action == recorded.actions[0].action)
    );
    edit(&service, WorkflowEdit::Delete { step_id: manual_id }).unwrap();
    edit(
        &service,
        WorkflowEdit::AddManual {
            instruction: "Another note".into(),
        },
    )
    .unwrap();
    let view = service.draft().unwrap().workflow.unwrap();
    assert_eq!(view.steps[0].id, original.id);
    assert_ne!(view.steps[1].id, manual_id);
}

#[test]
fn active_recording_and_stale_editor_revisions_are_rejected() {
    use crate::workflow::WorkflowEdit;
    let (service, _) = setup();
    let active = start(&service);
    let make = |revision| crate::WorkflowCommand {
        session_id: active.session_id.unwrap(),
        content_revision: revision,
        edit: WorkflowEdit::AddManual {
            instruction: "Notes".into(),
        },
    };
    assert!(matches!(
        service.edit_workflow(make(active.content_revision)),
        Err(AppError::BUSY)
    ));
    service
        .control(command(active), RecordingControl::Pause)
        .unwrap();
    assert!(matches!(
        service.edit_workflow(make(active.content_revision)),
        Err(AppError::BUSY)
    ));
    service
        .control(command(service.snapshot()), RecordingControl::Stop)
        .unwrap();
    await_worker(&service);
    let before = service.snapshot();
    service
        .edit_workflow(make(before.content_revision))
        .unwrap();
    assert!(matches!(
        service.edit_workflow(make(before.content_revision)),
        Err(AppError::STALE)
    ));
    assert_eq!(
        service.start(target(), before.revision, true),
        Err(AppError::STALE)
    );
    assert_eq!(
        service.start(target(), service.snapshot().revision, false),
        Err(AppError::REPLACE_REQUIRED)
    );
}

#[test]
fn deleting_steps_or_screenshots_revokes_preview_access() {
    use crate::workflow::WorkflowEdit;
    let fake = Arc::new(Fake::default());
    let service = capture_service(&fake, true);
    for count in 1..=2 {
        one_sample(&fake, true);
        wait(|| {
            service
                .draft()
                .unwrap()
                .actions
                .get(count - 1)
                .is_some_and(|a| matches!(a.capture, Some(crate::CaptureState::Captured { .. })))
        });
    }
    service
        .control(command(service.snapshot()), RecordingControl::Stop)
        .unwrap();
    await_worker(&service);

    let draft = service.draft().unwrap();
    let view = draft.workflow.unwrap();
    for (index, step) in view.steps.iter().enumerate() {
        let Some(crate::CaptureState::Captured { image_id, .. }) = &step.capture else {
            panic!("expected screenshot")
        };
        assert!(service.preview(draft.session_id, image_id).is_ok());
        let change = if index == 0 {
            WorkflowEdit::RemoveScreenshot { step_id: step.id }
        } else {
            WorkflowEdit::Delete { step_id: step.id }
        };
        edit(&service, change).unwrap();
        assert_eq!(
            service.preview(draft.session_id, image_id),
            Err(AppError::PREVIEW_UNAVAILABLE)
        );
    }
    let revised = service.draft().unwrap();
    let steps = revised.workflow.unwrap().steps;
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].capture, Some(crate::CaptureState::Removed));
    assert!(
        revised
            .actions
            .iter()
            .all(|action| action.capture == Some(crate::CaptureState::Removed))
    );
}

#[test]
fn combined_asset_budget_rejects_a_fifth_full_asset_and_preserves_its_action() {
    let mut coordinator = SessionCoordinator::default();
    let id = coordinator.reserve(0, false).unwrap();
    coordinator.activate(id);
    for _ in 0..5 {
        coordinator
            .record(id, Instant::now(), sample(true))
            .unwrap();
        let key = coordinator.authorize_capture(id);
        coordinator.complete_capture(
            key,
            Ok(crate::EncodedPreview {
                width: 1,
                height: 1,
                bytes: vec![1; 3],
                asset: test_asset(crate::MAX_ASSET_WIDTH, crate::MAX_ASSET_HEIGHT),
            }),
        );
    }
    let draft = coordinator.draft().unwrap();
    assert_eq!(draft.actions.len(), 5);
    assert!(
        draft.actions[..4]
            .iter()
            .all(|action| matches!(action.capture, Some(crate::CaptureState::Captured { .. })))
    );
    assert_eq!(
        draft.actions[4].capture,
        Some(crate::CaptureState::Skipped {
            reason: crate::CaptureFailure::Limit
        })
    );
}

#[test]
fn invalid_editor_commands_do_not_mutate_the_workflow_or_revision() {
    use crate::workflow::{MoveDirection, WorkflowEdit};
    let (service, fake) = setup();
    let draft = completed_draft(&service, &fake);
    let step = draft.workflow.unwrap().steps.remove(0);
    let before = service.snapshot();
    assert_eq!(
        edit(
            &service,
            WorkflowEdit::Move {
                step_id: step.id,
                direction: MoveDirection::Up
            }
        ),
        Err(AppError::INVALID_EDIT)
    );
    assert_eq!(
        edit(
            &service,
            WorkflowEdit::SetDetails {
                title: "Changed".into(),
                description: "a".repeat(2001)
            }
        ),
        Err(AppError::INVALID_EDIT)
    );
    assert_eq!(
        edit(
            &service,
            WorkflowEdit::RemoveScreenshot { step_id: step.id }
        ),
        Err(AppError::INVALID_EDIT)
    );
    assert_eq!(service.snapshot(), before);
    assert_eq!(
        service.draft().unwrap().workflow.unwrap().title,
        "Untitled workflow"
    );
}

#[derive(Default)]
struct TestRedactionEncoder {
    fail_thumbnail: AtomicBool,
    gate: Mutex<Option<(SyncSender<()>, Receiver<()>)>>,
}

fn original_rgba() -> Vec<u8> {
    (0..7 * 5).flat_map(|i| [i, 50 + i, 150, 30 + i]).collect()
}

impl crate::ScreenshotEncoder for TestRedactionEncoder {
    fn encode(
        &self,
        _: crate::ScreenshotFrame,
    ) -> Result<crate::EncodedPreview, crate::CaptureFailure> {
        let bytes = original_rgba();
        let mut asset = test_asset(7, 5);
        asset.rgba.clone_from(&bytes);
        Ok(crate::EncodedPreview {
            asset,
            bytes,
            width: 7,
            height: 5,
        })
    }

    fn thumbnail(
        &self,
        asset: &crate::ScreenshotAsset,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, crate::CaptureFailure> {
        assert_eq!((width, height), (7, 5));
        assert_eq!((asset.metadata.width, asset.metadata.height), (7, 5));
        let gate = lock(&self.gate).take();
        if let Some((entered, resume)) = gate {
            let _ = entered.send(());
            let _ = resume.recv();
        }
        if self.fail_thumbnail.load(Ordering::Acquire) {
            return Err(crate::CaptureFailure::Encoding);
        }
        Ok(asset.rgba.clone())
    }
}

fn redaction_fixture(
    count: usize,
) -> (Arc<RecordingService>, Arc<TestRedactionEncoder>, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let encoder = Arc::new(TestRedactionEncoder::default());
    let service = Arc::new(with_fake(&fake).with_screenshots(encoder.clone()));
    service
        .start_with_capture(target(), 0, false, true)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    for index in 0..count {
        one_sample(&fake, true);
        wait(|| {
            service
                .draft()
                .unwrap()
                .actions
                .get(index)
                .is_some_and(|a| matches!(a.capture, Some(crate::CaptureState::Captured { .. })))
        });
    }
    service
        .control(command(service.snapshot()), RecordingControl::Stop)
        .unwrap();
    await_worker(&service);
    (service, encoder, fake)
}

fn redaction_command(service: &RecordingService, index: usize) -> crate::RedactionCommand {
    use crate::redaction::{Point, Selection, Viewport};
    let (snapshot, draft) = service.review();
    let draft = draft.unwrap();
    let step = &draft.workflow.unwrap().steps[index];
    let Some(crate::CaptureState::Captured { image_id, .. }) = &step.capture else {
        panic!("expected image")
    };
    crate::RedactionCommand {
        session_id: draft.session_id,
        content_revision: snapshot.content_revision,
        step_id: step.id,
        image_id: image_id.clone(),
        confirmed: true,
        selection: Selection {
            viewport: Viewport {
                width: 14.0,
                height: 20.0,
            },
            start: Point { x: 10.7, y: 12.5 },
            end: Point { x: 2.1, y: 7.1 },
        },
    }
}

#[test]
fn permanent_redaction_covers_all_boundary_pixels_and_preserves_every_other_pixel() {
    use crate::redaction::Point;
    let (service, _, _) = redaction_fixture(2);
    let first = redaction_command(&service, 0);
    let untouched = redaction_command(&service, 1);
    let original_step = service.draft().unwrap().workflow.unwrap().steps.remove(0);
    let session = first.session_id;
    let old_image_id = first.image_id.clone();
    service.redact_screenshot(first).unwrap();
    let mut second = redaction_command(&service, 0);
    let intermediate_id = second.image_id.clone();
    assert_ne!(intermediate_id, old_image_id);
    assert_eq!(
        service.preview(session, &old_image_id),
        Err(AppError::PREVIEW_UNAVAILABLE)
    );
    second.selection.start = Point { x: 0.0, y: 5.0 };
    second.selection.end = Point { x: 6.0, y: 9.0 };
    service.redact_screenshot(second).unwrap();
    assert_eq!(
        service.preview(session, &intermediate_id),
        Err(AppError::PREVIEW_UNAVAILABLE)
    );

    let latest = redaction_command(&service, 0);
    let bytes = service.preview(session, &latest.image_id).unwrap();
    let original = original_rgba();
    for y in 0..5 {
        for x in 0..7 {
            let offset = (y * 7 + x) * 4;
            let masked = ((1..6).contains(&x) && (1..4).contains(&y)) || (x < 3 && y < 2);
            let expected: &[u8] = if masked {
                &[0, 0, 0, 255]
            } else {
                &original[offset..offset + 4]
            };
            assert_eq!(&bytes[offset..offset + 4], expected, "pixel ({x}, {y})");
        }
    }
    assert_eq!(
        service
            .preview(session, &untouched.image_id)
            .unwrap()
            .as_ref(),
        original
    );
    let step = service.draft().unwrap().workflow.unwrap().steps.remove(0);
    assert_eq!(step.id, original_step.id);
    assert_eq!(step.instruction, original_step.instruction);
    assert!(matches!(
        step.source,
        crate::workflow::StepSource::Recorded {
            sequence: 1,
            action: Action::Shortcut { key: Shortcut::F8 }
        }
    ));
}

#[test]
fn invalid_redactions_leave_the_existing_image_and_revision_unchanged() {
    let (service, _, _) = redaction_fixture(2);
    let initial = service.snapshot();
    let expected = redaction_command(&service, 0);
    for kind in 0..5 {
        let mut request = redaction_command(&service, 0);
        let error = match kind {
            0 => {
                request.confirmed = false;
                AppError::INVALID_REDACTION
            }
            1 => {
                request.content_revision -= 1;
                AppError::STALE
            }
            2 => {
                request.image_id = "missing".into();
                AppError::PREVIEW_UNAVAILABLE
            }
            3 => {
                request.step_id = redaction_command(&service, 1).step_id;
                AppError::PREVIEW_UNAVAILABLE
            }
            _ => {
                request.selection.end.y = 0.0;
                AppError::INVALID_REDACTION
            }
        };
        assert!(matches!(service.redact_screenshot(request), Err(actual) if actual == error));
        assert_eq!(service.snapshot(), initial);
        assert_eq!(
            service
                .preview(expected.session_id, &expected.image_id)
                .unwrap()
                .as_ref(),
            original_rgba()
        );
    }
    edit(
        &service,
        crate::workflow::WorkflowEdit::RemoveScreenshot {
            step_id: expected.step_id,
        },
    )
    .unwrap();
    let mut removed = expected;
    removed.content_revision = service.snapshot().content_revision;
    assert!(matches!(
        service.redact_screenshot(removed),
        Err(AppError::PREVIEW_UNAVAILABLE)
    ));
}

#[test]
fn active_recording_rejects_redaction_of_an_old_draft() {
    let (service, _, _) = redaction_fixture(1);
    let request = redaction_command(&service, 0);
    service
        .start_with_capture(target(), service.snapshot().revision, true, false)
        .unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    assert!(matches!(
        service.redact_screenshot(request),
        Err(AppError::BUSY)
    ));
}

#[test]
fn encoding_failure_or_concurrent_edit_cannot_publish_a_partial_redaction() {
    let (service, encoder, _) = redaction_fixture(1);
    let original = redaction_command(&service, 0);
    let before = service.snapshot();
    encoder.fail_thumbnail.store(true, Ordering::Release);
    assert!(matches!(
        service.redact_screenshot(redaction_command(&service, 0)),
        Err(AppError::REDACTION_FAILED)
    ));
    assert_eq!(service.snapshot(), before);

    encoder.fail_thumbnail.store(false, Ordering::Release);
    let (entered, observed) = mpsc::sync_channel(1);
    let (release, resume) = mpsc::sync_channel(1);
    *lock(&encoder.gate) = Some((entered, resume));
    let worker = {
        let service = service.clone();
        thread::spawn(move || service.redact_screenshot(redaction_command(&service, 0)))
    };
    observed.recv_timeout(Duration::from_secs(3)).unwrap();
    edit(
        &service,
        crate::workflow::WorkflowEdit::AddManual {
            instruction: "Concurrent note".into(),
        },
    )
    .unwrap();
    release.send(()).unwrap();
    assert!(matches!(worker.join().unwrap(), Err(AppError::STALE)));
    assert_eq!(
        service
            .preview(original.session_id, &original.image_id)
            .unwrap()
            .as_ref(),
        original_rgba()
    );
    assert_eq!(redaction_command(&service, 0).image_id, original.image_id);

    // A later successful request leaves pixels outside its rectangle unchanged,
    // proving that the earlier failed attempts did not alter the retained asset.
    let mut request = redaction_command(&service, 0);
    request.selection.start = crate::redaction::Point { x: 0.0, y: 5.0 };
    request.selection.end = crate::redaction::Point { x: 2.0, y: 7.0 };
    service.redact_screenshot(request).unwrap();
    let latest = redaction_command(&service, 0);
    let bytes = service
        .preview(latest.session_id, &latest.image_id)
        .unwrap();
    assert_eq!(&bytes[4..], &original_rgba()[4..]);
}

#[test]
fn pdf_snapshot_exports_only_current_sanitized_ordered_step_images_and_locks_mutation() {
    use crate::workflow::{MoveDirection, WorkflowEdit};
    let (service, _, _) = redaction_fixture(2);
    let first = redaction_command(&service, 0);
    let request_before = crate::ExportRequest {
        session_id: first.session_id,
        content_revision: first.content_revision,
    };
    service.redact_screenshot(first).unwrap();
    assert!(matches!(
        service.begin_pdf_export(&request_before),
        Err(AppError::STALE)
    ));

    let draft = service.draft().unwrap();
    let steps = draft.workflow.as_ref().unwrap().steps.clone();
    let apply = |edit| {
        service.edit_workflow(crate::WorkflowCommand {
            session_id: draft.session_id,
            content_revision: service.snapshot().content_revision,
            edit,
        })
    };
    apply(WorkflowEdit::RemoveScreenshot {
        step_id: steps[1].id,
    })
    .unwrap();
    apply(WorkflowEdit::SetInstruction {
        step_id: steps[0].id,
        instruction: "Sanitized step".into(),
    })
    .unwrap();
    apply(WorkflowEdit::AddManual {
        instruction: "Manual check".into(),
    })
    .unwrap();
    apply(WorkflowEdit::Move {
        step_id: steps[1].id,
        direction: MoveDirection::Up,
    })
    .unwrap();
    let before = service.snapshot();
    let request = crate::ExportRequest {
        session_id: draft.session_id,
        content_revision: before.content_revision,
    };
    let export = service.begin_pdf_export(&request).unwrap();
    let steps = &export.snapshot().steps;
    assert!(steps[0].image.is_none());
    assert_eq!(steps[1].instruction, "Sanitized step");
    let image = steps[1].image.as_ref().unwrap();
    assert_eq!((image.metadata.width, image.metadata.height), (7, 5));
    let original = original_rgba();
    for (index, pixel) in image.rgba.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (index % 7, index / 7);
        let expected = if (1..6).contains(&x) && (1..4).contains(&y) {
            &[0, 0, 0, 255]
        } else {
            &original[index * 4..index * 4 + 4]
        };
        assert_eq!(pixel, expected);
    }
    assert_eq!(steps[2].instruction, "Manual check");
    assert!(steps[2].image.is_none());
    assert!(matches!(
        apply(WorkflowEdit::AddManual {
            instruction: "Blocked".into()
        }),
        Err(AppError::EXPORT_BUSY)
    ));
    assert!(matches!(
        service.redact_screenshot(redaction_command(&service, 1)),
        Err(AppError::EXPORT_BUSY)
    ));
    assert!(matches!(
        service.start_with_capture(target(), before.revision, true, false),
        Err(AppError::EXPORT_BUSY)
    ));
    drop(export);
    assert_eq!(service.snapshot(), before);
    service
        .start_with_capture(target(), before.revision, true, false)
        .unwrap();
    assert!(matches!(
        service.begin_pdf_export(&request),
        Err(AppError::BUSY)
    ));
}

#[test]
fn save_text_validates_the_entire_batch_before_updating_the_workflow() {
    use crate::workflow::{InstructionEdit, WorkflowEdit};
    let (service, fake) = setup();
    let recorded = completed_draft(&service, &fake);
    edit(
        &service,
        WorkflowEdit::AddManual {
            instruction: "Original manual".into(),
        },
    )
    .unwrap();
    let before = service.snapshot();
    let workflow = service.draft().unwrap().workflow.unwrap();
    let original = &workflow.steps;
    let save = |revision, second, instruction: &str| {
        service.edit_workflow(crate::WorkflowCommand {
            session_id: recorded.session_id,
            content_revision: revision,
            edit: WorkflowEdit::SaveText {
                title: Some("  Café  ".into()),
                manual_instruction: None,
                description: Some("Context".into()),
                instructions: vec![
                    InstructionEdit {
                        step_id: original[0].id,
                        instruction: "Edited first".into(),
                    },
                    InstructionEdit {
                        step_id: second,
                        instruction: instruction.into(),
                    },
                ],
            },
        })
    };
    for (step_id, description) in [
        (original[1].id, " "),
        (original[0].id, "Duplicate instruction"),
    ] {
        assert!(matches!(
            save(before.content_revision, step_id, description),
            Err(AppError::INVALID_EDIT)
        ));
        assert_eq!(service.snapshot(), before);
        let unchanged = service.draft().unwrap().workflow.unwrap();
        assert_eq!(unchanged.title, workflow.title);
        assert_eq!(unchanged.description, workflow.description);
        assert_eq!(unchanged.steps[0].instruction, original[0].instruction);
        assert_eq!(unchanged.steps[1].instruction, original[1].instruction);
    }
    assert!(matches!(
        save(before.content_revision - 1, original[1].id, "Edited second"),
        Err(AppError::STALE)
    ));
    let (snapshot, draft) = save(before.content_revision, original[1].id, "Edited second").unwrap();
    assert_eq!(snapshot.content_revision, before.content_revision + 1);
    let updated = draft.unwrap().workflow.unwrap();
    assert_eq!(updated.title, "Café");
    assert_eq!(updated.description, "Context");
    assert_eq!(updated.steps[0].id, original[0].id);
    assert_eq!(updated.steps[0].instruction, "Edited first");
    assert_eq!(updated.steps[1].instruction, "Edited second");
}

mod persistence;
