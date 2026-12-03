use showhow_core::{CapabilityStatus, PlatformCapabilities, PlatformInfo};

pub(super) struct WindowsPlatform;

impl PlatformInfo for WindowsPlatform {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn capabilities(&self) -> PlatformCapabilities {
        super::capability_report(CapabilityStatus::NotImplemented)
    }
}
