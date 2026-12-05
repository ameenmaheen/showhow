use crate::foundation::AppState;
use serde::Serialize;
use showhow_core::{
    AppError, RecordingControl, RecordingDraft, RecordingEvent, RecordingEvents, RecordingService,
    RecordingTarget, SessionCommand, SessionSnapshot, TargetId,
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
) -> Result<SessionSnapshot, AppError> {
    service(&state)?.start(target_id, revision, replace_draft)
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
}

#[tauri::command]
pub fn get_recording_draft(state: State<'_, AppState>) -> Result<RecordingReview, AppError> {
    let (snapshot, draft) = service(&state)?.review();
    Ok(RecordingReview { snapshot, draft })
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
        let wire = to_value(RecordingReview {
            snapshot,
            draft: None,
        })?;
        assert_eq!(wire["snapshot"]["error"]["code"], "indicator_failed");
        assert!(wire["draft"].is_null());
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
