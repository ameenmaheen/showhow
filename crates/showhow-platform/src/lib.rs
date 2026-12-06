//! Operating-system adapters for ports defined by showhow-core.

use showhow_core::{CapabilityStatus, PlatformCapabilities, PlatformInfo};

#[cfg(any(not(windows), test))]
mod unsupported;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{WindowsRecording, WindowsSessionLock};

pub fn current_platform() -> Box<dyn PlatformInfo> {
    #[cfg(windows)]
    let platform = windows::WindowsPlatform;
    #[cfg(not(windows))]
    let platform = unsupported::UnsupportedPlatform;

    Box::new(platform)
}

fn capability_report(native: CapabilityStatus) -> PlatformCapabilities {
    PlatformCapabilities {
        recording: native,
        replay: native,
        screenshot_capture: native,
        redaction: native,
        pdf_export: CapabilityStatus::NotImplemented,
        workflow_import: CapabilityStatus::NotImplemented,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_identifies_itself_and_reports_missing_features() {
        let platform = current_platform();
        assert_eq!(platform.name(), "windows");
        let capabilities = platform.capabilities();
        assert_eq!(capabilities.recording, CapabilityStatus::Available);
        assert_eq!(capabilities.screenshot_capture, CapabilityStatus::Available);
        assert_eq!(capabilities.redaction, CapabilityStatus::Available);
        assert!(
            [
                capabilities.replay,
                capabilities.pdf_export,
                capabilities.workflow_import,
            ]
            .iter()
            .all(|status| *status == CapabilityStatus::NotImplemented)
        );
    }

    #[test]
    fn unsupported_adapter_reports_platform_and_rejects_native_capabilities() {
        let platform = unsupported::UnsupportedPlatform;
        assert_eq!(platform.name(), std::env::consts::OS);
        let capabilities = platform.capabilities();
        assert_eq!(capabilities.recording, CapabilityStatus::Unsupported);
        assert_eq!(capabilities.replay, CapabilityStatus::Unsupported);
        assert_eq!(
            capabilities.screenshot_capture,
            CapabilityStatus::Unsupported
        );
        assert_eq!(capabilities.redaction, CapabilityStatus::Unsupported);
        assert_eq!(capabilities.pdf_export, CapabilityStatus::NotImplemented);
        assert_eq!(
            capabilities.workflow_import,
            CapabilityStatus::NotImplemented
        );
    }
}
