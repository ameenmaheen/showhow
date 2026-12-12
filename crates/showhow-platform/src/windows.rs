use showhow_core::{CapabilityStatus, PlatformCapabilities, PlatformInfo};

pub(super) struct WindowsPlatform;

impl PlatformInfo for WindowsPlatform {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities {
            recording: CapabilityStatus::Available,
            replay: CapabilityStatus::Available,
            screenshot_capture: CapabilityStatus::Available,
            redaction: CapabilityStatus::Available,
            pdf_export: CapabilityStatus::Available,
            workflow_import: CapabilityStatus::Available,
        }
    }
}

mod capture;
mod catalog;
mod exclusion;
mod indicator;
mod input;
mod replay;

pub use catalog::WindowsRecording;
pub use catalog::{ExternalReplayTarget, ReplayCatalog};
pub use exclusion::WindowsSessionLock;
pub use replay::{RECEIVER_TARGET, WindowsReplay};
