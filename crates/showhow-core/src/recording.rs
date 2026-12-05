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
}

pub struct RecordingService {
    shared: Arc<Shared>,
    catalog: Arc<dyn WindowCatalog>,
    worker: Mutex<Option<Worker>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl RecordingService {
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
            }),
            catalog,
            worker: Mutex::new(None),
        }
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

    pub fn discover(&self) -> Result<Vec<RecordingTarget>, AppError> {
        self.catalog.discover()
    }

    pub fn start(
        &self,
        target: TargetId,
        revision: u64,
        replace_draft: bool,
    ) -> Result<SessionSnapshot, AppError> {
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
                    shared.run(id, target, receiver)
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

    fn run(&self, id: SessionId, target: TargetId, requests: Receiver<Request>) {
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
                        .and_then(|()| self.collect(id, &mut *listener, requests))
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

        loop {
            if started.elapsed() >= MAX_DURATION {
                return Err(AppError::TIME_LIMIT);
            }
            listener.validate_target()?;
            let accepting = !self.closing.load(Ordering::Acquire)
                && self.snapshot().state == SessionState::Recording;
            let batch = listener.poll(accepting);
            let mut changed = false;
            for sample in batch.actions {
                changed |= lock(&self.coordinator)
                    .record(id, started, sample)
                    .map_err(|error| batch.fault.unwrap_or(error))?;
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
