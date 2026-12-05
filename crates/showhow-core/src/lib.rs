//! Platform-independent ShowHow state and ports.

mod capture;
mod coordinator;
mod domain;
mod error;
mod ports;
mod recording;

pub use capture::{
    CaptureAuthorization, CaptureFailure, CaptureState, EncodedPreview, MAX_FRAME_SIDE,
    ScreenshotCapture, ScreenshotEncoder, ScreenshotFrame,
};
pub use coordinator::SessionCoordinator;
pub use domain::*;
pub use error::AppError;
pub use ports::*;
pub use recording::RecordingService;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Available,
    NotImplemented,
    Unsupported,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub recording: CapabilityStatus,
    pub replay: CapabilityStatus,
    pub screenshot_capture: CapabilityStatus,
    pub redaction: CapabilityStatus,
    pub pdf_export: CapabilityStatus,
    pub workflow_import: CapabilityStatus,
}

pub trait PlatformInfo: Send + Sync {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> PlatformCapabilities;
}
