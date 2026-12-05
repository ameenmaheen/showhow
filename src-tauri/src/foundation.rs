use serde::Serialize;
use showhow_core::RecordingService;
use showhow_core::{PlatformCapabilities, PlatformInfo, SessionCoordinator, SessionSnapshot};
use std::sync::Arc;
use tauri::State;

pub struct AppState {
    platform: Box<dyn PlatformInfo>,
    pub recording: Option<Arc<RecordingService>>,
}

impl AppState {
    pub fn new(platform: Box<dyn PlatformInfo>, recording: Option<Arc<RecordingService>>) -> Self {
        Self {
            platform,
            recording,
        }
    }

    fn app_info(&self) -> AppInfo {
        AppInfo {
            name: "ShowHow",
            version: env!("CARGO_PKG_VERSION"),
            platform: self.platform.name(),
            architecture: std::env::consts::ARCH,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    platform: &'static str,
    architecture: &'static str,
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    state.app_info()
}

#[tauri::command]
pub fn get_platform_capabilities(state: State<'_, AppState>) -> PlatformCapabilities {
    state.platform.capabilities()
}

#[tauri::command]
pub fn get_session_state(state: State<'_, AppState>) -> SessionSnapshot {
    state.recording.as_ref().map_or_else(
        || SessionCoordinator::default().snapshot(),
        |recording| recording.snapshot(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json, to_value};
    use showhow_core::CapabilityStatus;

    struct TestPlatform;

    impl PlatformInfo for TestPlatform {
        fn name(&self) -> &'static str {
            "test-platform"
        }

        fn capabilities(&self) -> PlatformCapabilities {
            PlatformCapabilities {
                recording: CapabilityStatus::Available,
                replay: CapabilityStatus::Unsupported,
                screenshot_capture: CapabilityStatus::Unavailable,
                redaction: CapabilityStatus::NotImplemented,
                pdf_export: CapabilityStatus::NotImplemented,
                workflow_import: CapabilityStatus::NotImplemented,
            }
        }
    }

    #[test]
    fn app_info_serializes_runtime_metadata_and_injected_platform() -> serde_json::Result<()> {
        let state = AppState::new(Box::new(TestPlatform), None);
        assert_eq!(
            to_value(state.app_info())?,
            json!({
                "name": "ShowHow",
                "version": env!("CARGO_PKG_VERSION"),
                "platform": "test-platform",
                "architecture": std::env::consts::ARCH
            })
        );
        Ok(())
    }

    #[test]
    fn capabilities_serialize_camel_case_fields_and_statuses() -> serde_json::Result<()> {
        assert_eq!(
            to_value(TestPlatform.capabilities())?,
            json!({
                "recording": "available",
                "replay": "unsupported",
                "screenshotCapture": "unavailable",
                "redaction": "notImplemented",
                "pdfExport": "notImplemented",
                "workflowImport": "notImplemented"
            })
        );
        Ok(())
    }

    #[test]
    fn session_snapshot_serializes_authoritative_initial_state() -> serde_json::Result<()> {
        let wire: Value = to_value(SessionCoordinator::default().snapshot())?;
        assert_eq!(wire, json!({ "state": "idle", "revision": 0 }));
        Ok(())
    }
}
