use crate::{
    AppError, InputListener, NativeInput, RecordingControl, RecordingDraft, RecordingEvent,
    RecordingEvents, RecordingTarget, SessionCommand, SessionCoordinator, SessionId, SessionLock,
    SessionSnapshot, SessionState, TargetId, WindowCatalog,
};
use std::{
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

mod screenshots;

use screenshots::{CaptureJob, CaptureWorker, MAX_CAPTURE_AGE};

const CONTROL_CAPACITY: usize = 8;
const MAX_DURATION: Duration = Duration::from_secs(15 * 60);
const PUMP_INTERVAL: Duration = Duration::from_millis(8);

type Reply = SyncSender<Result<SessionSnapshot, AppError>>;

struct Request {
    command: SessionCommand,
    control: RecordingControl,
    reply: Reply,
    deadline: Instant,
}

struct Worker {
    sender: SyncSender<Request>,
    join: JoinHandle<()>,
}

struct Shared {
    coordinator: Mutex<SessionCoordinator>,
    input: Arc<dyn NativeInput>,
    exclusion: Arc<dyn SessionLock>,
    events: Arc<dyn RecordingEvents>,
    closing: AtomicBool,
    capture: std::sync::OnceLock<CaptureWorker>,
}

pub struct RecordingService {
    shared: Arc<Shared>,
    catalog: Arc<dyn WindowCatalog>,
    worker: Mutex<Option<Worker>>,
    redaction: Mutex<()>,
    thumbnail_encoder: Option<Arc<dyn crate::ScreenshotEncoder>>,
}

pub struct ExportLease {
    shared: Arc<Shared>,
    snapshot: crate::ExportSnapshot,
}

pub struct ReplayLease(Arc<Shared>);

impl Drop for ReplayLease {
    fn drop(&mut self) {
        lock(&self.0.coordinator).finish_replay();
    }
}

impl ExportLease {
    pub fn snapshot(&self) -> &crate::ExportSnapshot {
        &self.snapshot
    }
}

impl Drop for ExportLease {
    fn drop(&mut self) {
        lock(&self.shared.coordinator).finish_export();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct PersistenceLease<'a>(&'a Mutex<SessionCoordinator>);

impl Drop for PersistenceLease<'_> {
    fn drop(&mut self) {
        lock(self.0).end_persistence();
    }
}

impl RecordingService {
    pub fn delete_saved_workflow(
        &self,
        repository: &dyn crate::WorkflowRepository,
        revision: u64,
        version: &crate::StoredVersion,
    ) -> Result<(), AppError> {
        let coordinator = &self.shared.coordinator;
        {
            let mut state = lock(coordinator);
            state.begin_persistence(revision, true, false)?;
        }
        let _lease = PersistenceLease(coordinator);
        repository.delete(version)?;
        lock(coordinator).publish_deleted(&version.id);
        Ok(())
    }
    pub fn prepare_replay_plan(
        &self,
        revision: crate::ReplayRevision,
        target: TargetId,
    ) -> Result<crate::ReplayPlan, AppError> {
        lock(&self.shared.coordinator).prepare_replay_plan(revision, target)
    }

    pub fn reserve_replay(
        &self,
        plan: crate::ReplayPlan,
        id: u64,
    ) -> Result<(crate::ApprovedReplay, ReplayLease), AppError> {
        let approved = lock(&self.shared.coordinator).reserve_replay(plan, id)?;
        Ok((approved, ReplayLease(Arc::clone(&self.shared))))
    }
    pub fn persistence_status(&self) -> crate::PersistenceStatus {
        lock(&self.shared.coordinator).persistence_status()
    }

    pub fn prepare_close(&self, revision: u64, discard: bool) -> Result<(), AppError> {
        lock(&self.shared.coordinator).prepare_close(revision, discard)
    }

    pub fn release_close(&self) {
        lock(&self.shared.coordinator).release_close();
    }

    pub fn save_workflow(
        &self,
        repository: &dyn crate::WorkflowRepository,
        revision: u64,
        content_revision: u64,
        edit: Option<crate::WorkflowEdit>,
    ) -> Result<crate::PersistenceStatus, AppError> {
        let coordinator = &self.shared.coordinator;
        lock(coordinator).begin_persistence(revision, false, false)?;
        let lease = PersistenceLease(coordinator);
        let staged = lock(coordinator).save_snapshot(content_revision, edit, true)?;
        let saved = repository.save(staged.previous.as_ref(), staged.data)?;
        lock(coordinator).publish_saved(saved, staged.workflow);
        drop(lease);
        Ok(self.persistence_status())
    }

    pub fn export_saved<T>(
        &self,
        repository: &dyn crate::WorkflowRepository,
        revision: u64,
        expected: &crate::StoredVersion,
        include_images: bool,
        write: impl FnOnce(crate::WorkflowData<crate::ScreenshotAsset>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let coordinator = &self.shared.coordinator;
        {
            let mut state = lock(coordinator);
            let status = state.persistence_status();
            if status.previous_pixels_may_be_sensitive
                && status
                    .stored
                    .is_some_and(|version| version.id == expected.id)
                && include_images
            {
                return Err(AppError::new(
                    "export_saved_pixels",
                    "The saved copy may still contain sensitive pixels. Save Workflow before exporting it with screenshots.",
                ));
            }
            state.begin_persistence(revision, false, false)?;
        }
        let _lease = PersistenceLease(coordinator);
        let (version, data) = repository.load(&expected.id)?;
        if version != *expected {
            return Err(AppError::STALE);
        }
        data.validate()?;
        let mut bytes = 0;
        let mut data = data.map_images(|image| {
            bytes += image.asset.rgba.len();
            if !image.asset.valid() || bytes > crate::capture::MAX_DRAFT_IMAGE_BYTES {
                return Err(AppError::STORE_INVALID);
            }
            Ok(image.asset)
        })?;
        if !include_images {
            for step in &mut data.steps {
                step.image = None;
            }
        }
        write(data)
    }

    pub fn export_package<T>(
        &self,
        revision: u64,
        content_revision: u64,
        include_images: bool,
        write: impl FnOnce(crate::WorkflowData<crate::ScreenshotAsset>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let coordinator = &self.shared.coordinator;
        lock(coordinator).begin_persistence(revision, false, false)?;
        let _lease = PersistenceLease(coordinator);
        let data = lock(coordinator)
            .save_snapshot(content_revision, None, include_images)?
            .data;
        write(data)
    }

    pub fn import_package(
        &self,
        revision: u64,
        discard: bool,
        data: crate::WorkflowData<crate::EncodedPreview>,
    ) -> Result<crate::PersistenceStatus, AppError> {
        let coordinator = &self.shared.coordinator;
        lock(coordinator).begin_persistence(revision, true, discard)?;
        let lease = PersistenceLease(coordinator);
        lock(coordinator).restore_workflow(None, data)?;
        drop(lease);
        Ok(self.persistence_status())
    }

    pub fn load_workflow(
        &self,
        repository: &dyn crate::WorkflowRepository,
        id: &crate::WorkflowId,
        revision: u64,
        discard: bool,
    ) -> Result<crate::PersistenceStatus, AppError> {
        let coordinator = &self.shared.coordinator;
        lock(coordinator).begin_persistence(revision, true, discard)?;
        let lease = PersistenceLease(coordinator);
        let (version, snapshot) = repository.load(id)?;
        if &version.id != id {
            return Err(AppError::STORE_INVALID);
        }
        lock(coordinator).restore_workflow(Some(version), snapshot)?;
        drop(lease);
        Ok(self.persistence_status())
    }

    pub fn new(
        coordinator: SessionCoordinator,
        catalog: Arc<dyn WindowCatalog>,
        input: Arc<dyn NativeInput>,
        exclusion: Arc<dyn SessionLock>,
        events: Arc<dyn RecordingEvents>,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                coordinator: Mutex::new(coordinator),
                input,
                exclusion,
                events,
                closing: AtomicBool::new(false),
                capture: std::sync::OnceLock::new(),
            }),
            catalog,
            worker: Mutex::new(None),
            redaction: Mutex::new(()),
            thumbnail_encoder: None,
        }
    }

    pub fn with_screenshots(mut self, encoder: Arc<dyn crate::ScreenshotEncoder>) -> Self {
        if let Ok(worker) = CaptureWorker::spawn(Arc::downgrade(&self.shared), encoder.clone()) {
            let _ = self.shared.capture.set(worker);
        }
        self.thumbnail_encoder = Some(encoder);
        self
    }

    pub fn preview(&self, session: SessionId, image_id: &str) -> Result<Arc<[u8]>, AppError> {
        if image_id.len() > 48 {
            return Err(AppError::PREVIEW_UNAVAILABLE);
        }
        lock(&self.shared.coordinator)
            .preview(session, image_id)
            .ok_or(AppError::PREVIEW_UNAVAILABLE)
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        self.shared.snapshot()
    }

    pub fn review(&self) -> (SessionSnapshot, Option<RecordingDraft>) {
        let coordinator = lock(&self.shared.coordinator);
        (coordinator.snapshot(), coordinator.draft())
    }

    #[cfg(test)]
    fn draft(&self) -> Option<RecordingDraft> {
        self.review().1
    }

    pub fn check_pdf_export(&self, request: &crate::ExportRequest) -> Result<(), AppError> {
        if self.shared.closing.load(Ordering::Acquire) {
            return Err(AppError::EXPORT_CANCELLED);
        }
        lock(&self.shared.coordinator).check_export(request)?;
        Ok(())
    }

    pub fn begin_pdf_export(
        &self,
        request: &crate::ExportRequest,
    ) -> Result<ExportLease, AppError> {
        if self.shared.closing.load(Ordering::Acquire) {
            return Err(AppError::EXPORT_CANCELLED);
        }
        let snapshot = lock(&self.shared.coordinator).begin_export(request)?;
        Ok(ExportLease {
            shared: self.shared.clone(),
            snapshot,
        })
    }

    pub fn edit_workflow(
        &self,
        command: crate::WorkflowCommand,
    ) -> Result<(SessionSnapshot, Option<RecordingDraft>), AppError> {
        let mut coordinator = lock(&self.shared.coordinator);
        coordinator.edit_workflow(command)?;
        Ok((coordinator.snapshot(), coordinator.draft()))
    }

    pub fn redact_screenshot(
        &self,
        command: crate::RedactionCommand,
    ) -> Result<(SessionSnapshot, Option<RecordingDraft>), AppError> {
        // At most one bounded staging asset. The recording coordinator is never
        // held across pixel processing or PNG encoding.
        let _work = self.redaction.try_lock().map_err(|_| AppError::BUSY)?;
        if self.shared.closing.load(Ordering::Acquire) {
            return Err(AppError::BUSY);
        }
        let mut prepared = lock(&self.shared.coordinator).prepare_redaction(&command)?;
        prepared.apply();
        let encoder = self
            .thumbnail_encoder
            .as_ref()
            .ok_or(AppError::REDACTION_FAILED)?;
        let preview = encoder
            .thumbnail(
                &prepared.asset,
                prepared.preview_width,
                prepared.preview_height,
            )
            .map_err(|_| AppError::REDACTION_FAILED)?;
        let mut coordinator = lock(&self.shared.coordinator);
        if self.shared.closing.load(Ordering::Acquire) {
            return Err(AppError::BUSY);
        }
        coordinator.commit_redaction(&command, prepared, preview)?;
        Ok((coordinator.snapshot(), coordinator.draft()))
    }

    pub fn discover(&self) -> Result<Vec<RecordingTarget>, AppError> {
        self.catalog.discover()
    }

    pub fn start(
        &self,
        target: TargetId,
        revision: u64,
        replace_draft: bool,
    ) -> Result<SessionSnapshot, AppError> {
        self.start_with_capture(target, revision, replace_draft, false)
    }

    pub fn start_with_capture(
        &self,
        target: TargetId,
        revision: u64,
        replace_draft: bool,
        screenshots: bool,
    ) -> Result<SessionSnapshot, AppError> {
        if screenshots && self.shared.capture.get().is_none() {
            return Err(AppError::CAPTURE_UNAVAILABLE);
        }
        if target.0.is_empty() || target.0.len() > 64 {
            return Err(AppError::INVALID_TARGET);
        }
        let mut slot = lock(&self.worker);
        if self.shared.closing.load(Ordering::Acquire)
            || slot
                .as_ref()
                .is_some_and(|worker| !worker.join.is_finished())
        {
            return Err(AppError::BUSY);
        }
        if let Some(worker) = slot.take() {
            worker.join.join().map_err(|_| AppError::INTERNAL)?;
        }
        let id = lock(&self.shared.coordinator).reserve(revision, replace_draft)?;
        let starting = self.snapshot();
        self.shared
            .events
            .publish(RecordingEvent::SessionChanged(starting));
        let (sender, receiver) = mpsc::sync_channel(CONTROL_CAPACITY);
        let shared = Arc::clone(&self.shared);
        match thread::Builder::new()
            .name("showhow-recording".into())
            .spawn(move || {
                // An unexpected unwind cannot prove teardown. Keep this process reserved.
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    shared.run(id, target, receiver, screenshots)
                }))
                .is_err()
                {
                    shared.begin_stop(Err(AppError::INTERNAL));
                }
            }) {
            Ok(join) => {
                *slot = Some(Worker { sender, join });
                Ok(starting)
            }
            Err(_) => {
                self.shared.begin_stop(Err(AppError::LISTENER));
                self.shared.finish();
                Err(AppError::LISTENER)
            }
        }
    }

    pub fn control(
        &self,
        command: SessionCommand,
        control: RecordingControl,
    ) -> Result<SessionSnapshot, AppError> {
        let sender = lock(&self.worker)
            .as_ref()
            .map(|worker| worker.sender.clone())
            .ok_or(AppError::STALE)?;
        let (reply, result) = mpsc::sync_channel(1);
        let timeout = Duration::from_secs(2);
        let deadline = Instant::now() + timeout;
        sender
            .try_send(Request {
                command,
                control,
                reply,
                deadline,
            })
            .map_err(|error| match error {
                mpsc::TrySendError::Full(_) => AppError::BUSY,
                mpsc::TrySendError::Disconnected(_) => AppError::STALE,
            })?;
        match result.recv_timeout(timeout) {
            Ok(reply) => reply,
            Err(mpsc::RecvTimeoutError::Timeout) => Err(AppError::CONTROL_TIMEOUT),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(AppError::STALE),
        }
    }

    pub fn request_shutdown(&self) {
        self.shared.closing.store(true, Ordering::Release);
    }

    pub fn shutdown(&self) -> Result<(), AppError> {
        self.request_shutdown();
        let worker = lock(&self.worker).take();
        if let Some(worker) = worker {
            worker.join.join().map_err(|_| AppError::INTERNAL)?;
        }
        if self.snapshot().state == SessionState::Stopping {
            return Err(AppError::CLEANUP);
        }
        Ok(())
    }
}

impl Drop for RecordingService {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

impl Shared {
    fn snapshot(&self) -> SessionSnapshot {
        lock(&self.coordinator).snapshot()
    }

    fn transition(&self, state: SessionState) {
        lock(&self.coordinator).transition(state);
        self.events
            .publish(RecordingEvent::SessionChanged(self.snapshot()));
    }

    fn fail(&self, error: AppError) {
        lock(&self.coordinator).fail(error);
        self.events.publish(RecordingEvent::Failed {
            snapshot: self.snapshot(),
            error,
        });
    }

    fn begin_stop(&self, outcome: Result<(), AppError>) {
        if self.snapshot().state != SessionState::Stopping {
            self.transition(SessionState::Stopping);
        }
        if let Err(error) = outcome {
            self.fail(error);
        }
    }

    fn finish(&self) {
        lock(&self.coordinator).finish();
        self.events
            .publish(RecordingEvent::SessionChanged(self.snapshot()));
    }

    fn clean_up(&self, mut attempt: impl FnMut() -> Result<(), AppError>) -> bool {
        if attempt().is_ok() {
            return true;
        }
        self.fail(AppError::CLEANUP);
        while !self.closing.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(100));
            if attempt().is_ok() {
                return true;
            }
        }
        false
    }

    fn run(&self, id: SessionId, target: TargetId, requests: Receiver<Request>, screenshots: bool) {
        let mut lease = match self.exclusion.acquire() {
            Ok(lease) => lease,
            Err(error) => {
                self.begin_stop(Err(error));
                self.finish();
                return;
            }
        };
        let listener = self.input.open(&target);
        let cleaned = match listener {
            Ok(mut listener) => {
                // Keep the native owners outside the unwind boundary so teardown still
                // runs on this thread if initialization or collection unexpectedly unwinds.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    listener
                        .initialize()
                        .and_then(|()| self.collect(id, &mut *listener, requests, screenshots))
                }))
                .unwrap_or(Err(AppError::INTERNAL));
                self.begin_stop(outcome);
                self.clean_up(|| listener.close())
            }
            Err(error) => {
                self.begin_stop(Err(error));
                true
            }
        };
        if cleaned && self.clean_up(|| lease.release()) {
            self.finish();
        } else if !cleaned {
            // Keep the OS ownership until the worker exits. Its thread-affine
            // lease is abandoned by the OS if native teardown stays incomplete.
            lease.abandon();
        }
    }

    fn collect(
        &self,
        id: SessionId,
        listener: &mut dyn InputListener,
        requests: Receiver<Request>,
        screenshots: bool,
    ) -> Result<(), AppError> {
        listener.validate_target()?;
        if self.closing.load(Ordering::Acquire) || self.process_request(listener, &requests)? {
            return Ok(());
        }
        listener.indicate(SessionState::Recording, 0)?;
        let pending = listener.poll(false);
        if let Some(error) = pending.fault {
            return Err(error);
        }
        listener.validate_target()?;
        if pending.control == Some(RecordingControl::Stop) {
            return Ok(());
        }
        if self.closing.load(Ordering::Acquire) || self.process_request(listener, &requests)? {
            return Ok(());
        }
        lock(&self.coordinator).activate(id);
        self.events
            .publish(RecordingEvent::SessionChanged(self.snapshot()));
        let started = Instant::now();
        let mut expiry = None;

        loop {
            if started.elapsed() >= MAX_DURATION {
                return Err(AppError::TIME_LIMIT);
            }
            listener.validate_target()?;
            let accepting = !self.closing.load(Ordering::Acquire)
                && self.snapshot().state == SessionState::Recording;
            let batch = listener.poll(accepting);
            let mut changed = false;
            let mut latest = None;
            if let Some((key, observed)) = expiry
                && Instant::now().saturating_duration_since(observed) >= MAX_CAPTURE_AGE
            {
                lock(&self.coordinator).complete_capture(key, Err(crate::CaptureFailure::Expired));
                expiry = None;
            }
            for sample in batch.actions {
                let (action, observed) = (sample.action, sample.observed_at);
                let mut coordinator = lock(&self.coordinator);
                if coordinator
                    .record(id, started, sample)
                    .map_err(|error| batch.fault.unwrap_or(error))?
                {
                    changed = true;
                    if screenshots {
                        latest = Some((coordinator.authorize_capture(id), action, observed));
                    }
                }
            }
            if let Some(error) = batch.fault {
                return Err(error);
            }
            listener.validate_target()?;
            if self.closing.load(Ordering::Acquire) {
                return Ok(());
            }
            if changed {
                let snapshot = self.snapshot();
                listener.indicate(snapshot.state, snapshot.action_count)?;
                self.events.publish(RecordingEvent::Progress(snapshot));
            }
            if let Some(control) = batch.control {
                match self.apply_control(listener, control) {
                    Ok(true) => return Ok(()),
                    Ok(false) | Err(AppError::INVALID_STATE) => {}
                    Err(error) => return Err(error),
                }
            }
            if self.process_request(listener, &requests)? {
                return Ok(());
            }
            if let Some((key, action, observed)) = latest
                && lock(&self.coordinator).capture_pending(key)
            {
                let submit = listener.screenshot(action).and_then(|source| {
                    let worker = self
                        .capture
                        .get()
                        .ok_or(crate::CaptureFailure::Unavailable)?;
                    worker.submit(CaptureJob {
                        key,
                        observed,
                        source,
                    })
                });
                if let Err(error) = submit {
                    lock(&self.coordinator).complete_capture(key, Err(error));
                } else {
                    expiry = Some((key, observed));
                }
            }
            thread::sleep(PUMP_INTERVAL);
        }
    }

    fn process_request(
        &self,
        listener: &mut dyn InputListener,
        requests: &Receiver<Request>,
    ) -> Result<bool, AppError> {
        let Ok(request) = requests.try_recv() else {
            return Ok(false);
        };
        let result = if Instant::now() >= request.deadline {
            Err(AppError::CONTROL_TIMEOUT)
        } else {
            lock(&self.coordinator).check(request.command)
        };
        let result = result.and_then(|()| self.apply_control(listener, request.control));
        let _ = request.reply.try_send(result.map(|_| self.snapshot()));
        match result {
            Err(error @ (AppError::INVALID_TARGET | AppError::INDICATOR)) => Err(error),
            Ok(stopped) => Ok(stopped),
            Err(_) => Ok(false),
        }
    }

    fn apply_control(
        &self,
        listener: &mut dyn InputListener,
        control: RecordingControl,
    ) -> Result<bool, AppError> {
        match (self.snapshot().state, control) {
            (SessionState::Recording, RecordingControl::Pause) => {
                listener.indicate(SessionState::Paused, self.snapshot().action_count)?;
                self.transition(SessionState::Paused)
            }
            (SessionState::Paused, RecordingControl::Resume) => {
                listener.validate_target()?;
                listener.indicate(SessionState::Recording, self.snapshot().action_count)?;
                self.transition(SessionState::Recording);
            }
            (
                SessionState::Starting | SessionState::Recording | SessionState::Paused,
                RecordingControl::Stop,
            ) => {
                listener.validate_target()?;
                self.transition(SessionState::Stopping);
                return Ok(true);
            }
            _ => return Err(AppError::INVALID_STATE),
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests;
