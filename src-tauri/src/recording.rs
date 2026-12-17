use crate::foundation::AppState;
use serde::Serialize;
use showhow_core::{
    AppError, RecordingControl, RecordingDraft, RecordingEvent, RecordingEvents, RecordingService,
    RecordingTarget, RedactionCommand, SessionCommand, SessionId, SessionSnapshot, TargetId,
    WorkflowCommand,
};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, EventTarget, State};

#[derive(Default)]
pub struct DesktopEvents(Mutex<Option<AppHandle>>);

impl DesktopEvents {
    pub fn attach(&self, app: Option<AppHandle>) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = app;
        }
    }
}

#[derive(Clone, Serialize)]
struct Failure {
    snapshot: SessionSnapshot,
    error: AppError,
}

impl RecordingEvents for DesktopEvents {
    fn publish(&self, event: RecordingEvent) {
        let app = self.0.lock().ok().and_then(|slot| slot.clone());
        if let Some(app) = app {
            let target = EventTarget::webview("main");
            let _ = match event {
                RecordingEvent::SessionChanged(snapshot) => {
                    app.emit_to(target, "showhow:session-changed", snapshot)
                }
                RecordingEvent::Progress(snapshot) => {
                    app.emit_to(target, "showhow:recording-progress", snapshot)
                }
                RecordingEvent::Failed { snapshot, error } => app.emit_to(
                    target,
                    "showhow:operation-failed",
                    Failure { snapshot, error },
                ),
            };
        }
    }
}

fn service(state: &AppState) -> Result<Arc<RecordingService>, AppError> {
    state.recording.clone().ok_or(AppError::UNSUPPORTED)
}

#[tauri::command]
pub async fn discover_recording_targets(
    state: State<'_, AppState>,
) -> Result<Vec<RecordingTarget>, AppError> {
    let service = service(&state)?;
    tauri::async_runtime::spawn_blocking(move || service.discover())
        .await
        .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub fn start_recording(
    state: State<'_, AppState>,
    target_id: TargetId,
    revision: u64,
    replace_draft: bool,
    screenshots: bool,
) -> Result<SessionSnapshot, AppError> {
    service(&state)?.start_with_capture(target_id, revision, replace_draft, screenshots)
}

async fn control(
    service: Arc<RecordingService>,
    command: SessionCommand,
    control: RecordingControl,
) -> Result<SessionSnapshot, AppError> {
    tauri::async_runtime::spawn_blocking(move || service.control(command, control))
        .await
        .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub async fn pause_recording(
    state: State<'_, AppState>,
    command: SessionCommand,
) -> Result<SessionSnapshot, AppError> {
    control(service(&state)?, command, RecordingControl::Pause).await
}

#[tauri::command]
pub async fn resume_recording(
    state: State<'_, AppState>,
    command: SessionCommand,
) -> Result<SessionSnapshot, AppError> {
    control(service(&state)?, command, RecordingControl::Resume).await
}

#[tauri::command]
pub async fn stop_recording(
    state: State<'_, AppState>,
    command: SessionCommand,
) -> Result<SessionSnapshot, AppError> {
    control(service(&state)?, command, RecordingControl::Stop).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingReview {
    snapshot: SessionSnapshot,
    draft: Option<RecordingDraft>,
    requires_replacement: bool,
}

impl RecordingReview {
    fn new(snapshot: SessionSnapshot, draft: Option<RecordingDraft>) -> Self {
        let requires_replacement = draft
            .as_ref()
            .is_some_and(RecordingDraft::requires_replacement);
        Self {
            snapshot,
            draft,
            requires_replacement,
        }
    }
}

#[tauri::command]
pub fn get_recording_draft(state: State<'_, AppState>) -> Result<RecordingReview, AppError> {
    let (snapshot, draft) = service(&state)?.review();
    Ok(RecordingReview::new(snapshot, draft))
}

#[tauri::command]
pub fn edit_workflow(
    state: State<'_, AppState>,
    command: WorkflowCommand,
) -> Result<RecordingReview, AppError> {
    let (snapshot, draft) = service(&state)?.edit_workflow(command)?;
    Ok(RecordingReview::new(snapshot, draft))
}

#[tauri::command]
pub async fn redact_screenshot(
    state: State<'_, AppState>,
    command: RedactionCommand,
) -> Result<RecordingReview, AppError> {
    let service = service(&state)?;
    let (snapshot, draft) =
        tauri::async_runtime::spawn_blocking(move || service.redact_screenshot(command))
            .await
            .map_err(|_| AppError::INTERNAL)??;
    Ok(RecordingReview::new(snapshot, draft))
}

#[tauri::command]
pub fn get_screenshot_preview(
    state: State<'_, AppState>,
    session_id: SessionId,
    image_id: String,
) -> Result<tauri::ipc::Response, AppError> {
    let bytes = service(&state)?.preview(session_id, &image_id)?;
    Ok(tauri::ipc::Response::new(bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, to_value};

    #[test]
    fn recording_wire_error_has_stable_code_and_safe_message() -> serde_json::Result<()> {
        assert_eq!(
            to_value(AppError::STALE)?,
            json!({
                "code": "stale_session",
                "message": "The session changed. Refresh and try again."
            })
        );
        Ok(())
    }

    #[test]
    fn review_wire_keeps_attempt_error_outside_the_draft() -> serde_json::Result<()> {
        let mut snapshot = showhow_core::SessionCoordinator::default().snapshot();
        snapshot.error = Some(AppError::INDICATOR);
        let wire = to_value(RecordingReview::new(snapshot, None))?;
        assert_eq!(wire["snapshot"]["error"]["code"], "indicator_failed");
        assert!(wire["draft"].is_null());
        Ok(())
    }

    #[test]
    fn capture_diagnostic_serializes_only_a_bounded_reason() -> serde_json::Result<()> {
        let skipped = showhow_core::CaptureState::Skipped {
            reason: showhow_core::CaptureFailure::XcapBounds,
        };
        assert_eq!(
            to_value(skipped)?,
            json!({ "status": "skipped", "reason": "xcapBounds" })
        );
        Ok(())
    }

    #[test]
    fn capture_metadata_wire_exposes_opaque_id_without_pixels() -> serde_json::Result<()> {
        let state = showhow_core::CaptureState::Captured {
            image_id: "opaque".into(),
            width: 640,
            height: 360,
            asset: showhow_core::AssetMetadata {
                click_marker: None,
                width: 800,
                height: 450,
                source_width: 800,
                source_height: 450,
                dpi: 96,
                coordinate_space: showhow_core::ImageCoordinateSpace::TargetWindowPixels,
            },
        };
        assert_eq!(
            to_value(state)?,
            json!({
                "status": "captured", "imageId": "opaque", "width": 640, "height": 360,
                "asset": { "width": 800, "height": 450, "sourceWidth": 800, "sourceHeight": 450,
                    "dpi": 96, "coordinateSpace": "targetWindowPixels" },
            })
        );
        Ok(())
    }

    #[test]
    fn redaction_wire_requires_confirmation_and_rejects_extra_coordinate_fields()
    -> serde_json::Result<()> {
        let request = json!({
            "sessionId": 1, "contentRevision": 4, "stepId": 1, "imageId": "1-1", "confirmed": true,
            "selection": { "viewport": { "width": 500.0, "height": 360.0 },
                "start": { "x": 30.0, "y": 40.0 }, "end": { "x": 65.0, "y": 70.0 } }
        });
        serde_json::from_value::<RedactionCommand>(request.clone())?;
        let mut missing = request.clone();
        missing.as_object_mut().unwrap().remove("confirmed");
        assert!(serde_json::from_value::<RedactionCommand>(missing).is_err());
        let mut invalid = request;
        invalid["selection"]["space"] = json!("targetClientPixels");
        assert!(serde_json::from_value::<RedactionCommand>(invalid).is_err());
        Ok(())
    }

    #[test]
    fn manual_edit_wire_rejects_an_executable_payload() -> serde_json::Result<()> {
        let request = json!({
            "sessionId": 1, "contentRevision": 2,
            "edit": { "type": "addManual", "instruction": "Note" }
        });
        serde_json::from_value::<WorkflowCommand>(request.clone())?;
        let mut invalid = request;
        invalid["edit"]["action"] = json!({ "type": "shortcut", "key": "f8" });
        assert!(serde_json::from_value::<WorkflowCommand>(invalid).is_err());
        Ok(())
    }

    #[test]
    fn save_text_wire_accepts_only_text_and_stable_step_ids() -> serde_json::Result<()> {
        let request = json!({
            "sessionId": 1, "contentRevision": 2,
            "edit": { "type": "saveText", "title": "Café",
                "instructions": [{ "stepId": 7, "instruction": "Check the result" }] }
        });
        serde_json::from_value::<WorkflowCommand>(request.clone())?;
        let mut invalid = request;
        invalid["edit"]["instructions"][0]["action"] = json!({ "type": "shortcut", "key": "f8" });
        assert!(serde_json::from_value::<WorkflowCommand>(invalid).is_err());
        Ok(())
    }

    #[test]
    fn command_uses_camel_case_identity_and_revision() -> serde_json::Result<()> {
        let command: SessionCommand =
            serde_json::from_value(json!({"sessionId": 1, "revision": 2}))?;
        assert_eq!(command.session_id.0, 1);
        assert_eq!(command.revision, 2);
        assert!(
            serde_json::from_value::<SessionCommand>(json!({"session_id": 1, "revision": 2}))
                .is_err()
        );
        Ok(())
    }
}
