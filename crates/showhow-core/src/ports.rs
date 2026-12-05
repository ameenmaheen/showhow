use crate::{Action, AppError, RecordingTarget, SessionSnapshot, TargetId};
use std::time::Instant;

pub trait WindowCatalog: Send + Sync {
    fn discover(&self) -> Result<Vec<RecordingTarget>, AppError>;
}

pub trait NativeInput: Send + Sync {
    /// Resolves the target and constructs an inactive listener.
    fn open(&self, target: &TargetId) -> Result<Box<dyn InputListener>, AppError>;
}

pub trait InputListener {
    fn initialize(&mut self) -> Result<(), AppError>;
    fn validate_target(&self) -> Result<(), AppError>;
    /// Pumps OS input on the owner thread. Actions carry event-time admission evidence.
    fn poll(&mut self, accepting: bool) -> InputBatch;
    /// Displays the native status before arming and updates it on state/count changes.
    fn indicate(&mut self, state: crate::SessionState, count: usize) -> Result<(), AppError>;
    fn close(&mut self) -> Result<(), AppError>;
    fn screenshot(
        &self,
        _: Action,
    ) -> Result<Box<dyn crate::ScreenshotCapture>, crate::CaptureFailure> {
        Err(crate::CaptureFailure::Unavailable)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingControl {
    Pause,
    Resume,
    Stop,
}

pub struct InputSample {
    pub action: Action,
    pub observed_at: Instant,
    pub target_matches: bool,
}

#[derive(Default)]
pub struct InputBatch {
    pub actions: Vec<InputSample>,
    pub control: Option<RecordingControl>,
    pub fault: Option<AppError>,
}

pub trait SessionLock: Send + Sync {
    fn acquire(&self) -> Result<Box<dyn SessionLease>, AppError>;
}

pub trait SessionLease {
    fn release(&mut self) -> Result<(), AppError>;
    fn abandon(&mut self);
}

pub enum RecordingEvent {
    SessionChanged(SessionSnapshot),
    Progress(SessionSnapshot),
    Failed {
        snapshot: SessionSnapshot,
        error: AppError,
    },
}

pub trait RecordingEvents: Send + Sync {
    fn publish(&self, event: RecordingEvent);
}
