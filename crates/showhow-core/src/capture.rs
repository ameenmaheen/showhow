use crate::SessionId;
use serde::Serialize;

pub const MAX_FRAME_SIDE: u32 = 4096;
pub(crate) const MAX_IMAGE_BYTES: usize = 512 * 1024;
pub(crate) const MAX_PREVIEWS: usize = 24;
pub(crate) const MAX_PREVIEW_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureFailure {
    TargetChanged,
    Unavailable,
    Encoding,
    Limit,
    QueueFull,
    Superseded,
    Cancelled,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CaptureState {
    Pending,
    Captured {
        image_id: String,
        width: u32,
        height: u32,
    },
    Skipped {
        reason: CaptureFailure,
    },
    Failed {
        reason: CaptureFailure,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct CaptureKey {
    pub session: SessionId,
    pub sequence: usize,
    pub revision: u64,
}

pub struct ScreenshotFrame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct EncodedPreview {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// A live decision for a single capture request. Success is valid only at the
/// time of the check. It does not reserve or lock the recording session.
pub trait CaptureAuthorization {
    fn check(&self) -> Result<(), CaptureFailure>;
}

pub trait ScreenshotCapture: Send {
    /// After native preparation, check authorization immediately before starting
    /// capture. In-flight operations may be non-interruptible.
    fn capture(
        &self,
        authorization: &dyn CaptureAuthorization,
    ) -> Result<ScreenshotFrame, CaptureFailure>;
}

pub trait ScreenshotEncoder: Send + Sync {
    fn encode(&self, frame: ScreenshotFrame) -> Result<EncodedPreview, CaptureFailure>;
}
