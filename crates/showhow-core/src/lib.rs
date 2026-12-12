//! Platform-independent ShowHow state and ports.

mod capture;
mod coordinator;
mod domain;
mod error;
mod export;
mod package;
mod persistence;
pub use package::*;
mod ports;
mod recording;
mod redaction;
mod replay;
mod workflow;

pub use capture::{
    AssetMetadata, CaptureAuthorization, CaptureFailure, CaptureState, EncodedPreview,
    ImageCoordinateSpace, MAX_ASSET_HEIGHT, MAX_ASSET_WIDTH, MAX_FRAME_SIDE, ScreenshotAsset,
    ScreenshotCapture, ScreenshotEncoder, ScreenshotFrame,
};
pub use coordinator::SessionCoordinator;
pub use domain::*;
pub use error::AppError;
pub use export::{ExportControl, ExportRequest, ExportSnapshot, ExportStep};
pub use persistence::*;
pub use ports::*;
pub use recording::{ExportLease, RecordingService, ReplayLease};
pub use redaction::RedactionCommand;
pub use replay::*;
pub use workflow::{WorkflowCommand, WorkflowDraft, WorkflowEdit};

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
