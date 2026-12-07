use showhow_core::{CapabilityStatus, PlatformCapabilities, PlatformInfo};

pub(super) struct WindowsPlatform;

impl PlatformInfo for WindowsPlatform {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities {
            recording: CapabilityStatus::Available,
            screenshot_capture: CapabilityStatus::Available,
            redaction: CapabilityStatus::Available,
            pdf_export: CapabilityStatus::Available,
            workflow_import: CapabilityStatus::Available,
            ..super::capability_report(CapabilityStatus::NotImplemented)
        }
    }
}

mod capture;
mod catalog;
mod exclusion;
mod indicator;
mod input;

pub use catalog::WindowsRecording;
pub use exclusion::WindowsSessionLock;
