use super::{Shared, lock};
use crate::{
    CaptureAuthorization, CaptureFailure, ScreenshotCapture, ScreenshotEncoder, capture::CaptureKey,
};
use std::{
    sync::{Arc, Weak, atomic::Ordering, mpsc},
    thread,
    time::{Duration, Instant},
};

const QUEUE_LIMIT: usize = 2;
const SETTLE: Duration = Duration::from_millis(90);
pub(super) const MAX_CAPTURE_AGE: Duration = Duration::from_millis(750);

pub(super) struct CaptureWorker(mpsc::SyncSender<CaptureJob>);

pub(super) struct CaptureJob {
    pub key: CaptureKey,
    pub observed: Instant,
    pub source: Box<dyn ScreenshotCapture>,
}

impl CaptureWorker {
    pub fn spawn(
        shared: Weak<Shared>,
        encoder: Arc<dyn ScreenshotEncoder>,
    ) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(QUEUE_LIMIT);
        // Dropping the join handle is intentional: XCap has no in-flight cancellation.
        // Only this single process-lifetime worker may hold a native capture call.
        thread::Builder::new()
            .name("showhow-screenshot".into())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    process(&shared, encoder.as_ref(), job);
                }
            })?;
        Ok(Self(sender))
    }

    pub fn submit(&self, job: CaptureJob) -> Result<(), CaptureFailure> {
        self.0.try_send(job).map_err(|error| match error {
            mpsc::TrySendError::Full(_) => CaptureFailure::QueueFull,
            mpsc::TrySendError::Disconnected(_) => CaptureFailure::Unavailable,
        })
    }
}

struct Authorization<'a> {
    shared: &'a Weak<Shared>,
    key: CaptureKey,
    observed: Instant,
}

impl CaptureAuthorization for Authorization<'_> {
    fn check(&self) -> Result<(), CaptureFailure> {
        let shared = self.shared.upgrade().ok_or(CaptureFailure::Cancelled)?;
        if shared.closing.load(Ordering::Acquire) {
            return Err(CaptureFailure::Cancelled);
        }
        // capture_pending checks lifecycle phase, session, revision and sequence.
        let pending = lock(&shared.coordinator).capture_pending(self.key);
        if shared.closing.load(Ordering::Acquire) {
            Err(CaptureFailure::Cancelled)
        } else if self.observed.elapsed() >= MAX_CAPTURE_AGE {
            Err(CaptureFailure::Expired)
        } else if !pending {
            Err(CaptureFailure::Cancelled)
        } else {
            Ok(())
        }
    }
}

fn process(shared: &Weak<Shared>, encoder: &dyn ScreenshotEncoder, job: CaptureJob) {
    if let Some(delay) = SETTLE.checked_sub(job.observed.elapsed()) {
        thread::sleep(delay);
    }
    let authorization = Authorization {
        shared,
        key: job.key,
        observed: job.observed,
    };
    let result = authorization.check().and_then(|()| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let frame = job.source.capture(&authorization)?;
            authorization.check()?;
            encoder.encode(frame)
        }))
        .unwrap_or(Err(CaptureFailure::Unavailable))
    });
    if let Some(shared) = shared.upgrade() {
        let mut coordinator = lock(&shared.coordinator);
        if !shared.closing.load(Ordering::Acquire) {
            let result = if job.observed.elapsed() >= MAX_CAPTURE_AGE {
                Err(CaptureFailure::Expired)
            } else {
                result
            };
            coordinator.complete_capture(job.key, result);
        }
    }
}
