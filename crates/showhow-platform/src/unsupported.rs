use showhow_core::{CapabilityStatus, PlatformCapabilities, PlatformInfo};

pub(super) struct UnsupportedPlatform;

impl PlatformInfo for UnsupportedPlatform {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }

    fn capabilities(&self) -> PlatformCapabilities {
        super::capability_report(CapabilityStatus::Unsupported)
    }
}
