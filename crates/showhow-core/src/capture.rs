use crate::SessionId;
use serde::{Deserialize, Serialize};

pub const MAX_FRAME_SIDE: u32 = 4096;
pub(crate) const MAX_IMAGE_BYTES: usize = 512 * 1024;
pub(crate) const MAX_PREVIEWS: usize = 24;
pub(crate) const MAX_PREVIEW_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const MAX_DRAFT_IMAGE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_ASSET_WIDTH: u32 = 1920;
pub const MAX_ASSET_HEIGHT: u32 = 1080;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CaptureFailure {
    TargetChanged,
    TargetIdentity,
    TargetForeground,
    TargetWindowBounds,
    TargetFrameBounds,
    TargetClientBounds,
    TargetMonitorBounds,
    TargetDpi,
    GeometryChanged,
    IndicatorIsolation,
    XcapTarget,
    XcapBounds,
    FrameDimensions,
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
    Removed,
    Captured {
        image_id: String,
        width: u32,
        height: u32,
        asset: AssetMetadata,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageCoordinateSpace {
    TargetWindowPixels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetMetadata {
    pub width: u32,
    pub height: u32,
    pub source_width: u32,
    pub source_height: u32,
    pub dpi: u32,
    pub coordinate_space: ImageCoordinateSpace,
}

#[derive(Clone)]
pub struct ScreenshotAsset {
    pub rgba: Vec<u8>,
    pub metadata: AssetMetadata,
}

impl ScreenshotAsset {
    pub fn valid(&self) -> bool {
        let m = self.metadata;
        (1..=MAX_ASSET_WIDTH).contains(&m.width)
            && (1..=MAX_ASSET_HEIGHT).contains(&m.height)
            && (m.width..=MAX_FRAME_SIDE).contains(&m.source_width)
            && (m.height..=MAX_FRAME_SIDE).contains(&m.source_height)
            && m.dpi > 0
            && self.rgba.len() == m.width as usize * m.height as usize * 4
    }
}

pub struct ScreenshotFrame {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
}

#[derive(Clone)]
pub struct EncodedPreview {
    pub asset: ScreenshotAsset,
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
    fn thumbnail(
        &self,
        asset: &ScreenshotAsset,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, CaptureFailure>;
}
