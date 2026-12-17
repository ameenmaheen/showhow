use crate::foundation::AppState;
use serde::Deserialize;
use showhow_core::{AppError, LibraryEntry, PersistenceStatus, WorkflowId, WorkflowRepository};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tauri::{Emitter, EventTarget, State, UserAttentionType, WebviewWindow, Window, WindowEvent};

pub struct Library(pub Option<Arc<dyn WorkflowRepository>>);

#[derive(Default)]
pub struct CloseGate {
    requested: AtomicBool,
    approved: AtomicBool,
}

impl CloseGate {
    pub fn on_window_event(&self, window: &Window, event: &WindowEvent) {
        if let WindowEvent::CloseRequested { api, .. } = event
            && !self.approved.load(Ordering::Acquire)
        {
            api.prevent_close();
            if !self.requested.swap(true, Ordering::AcqRel)
                && window
                    .emit_to(EventTarget::webview("main"), "showhow:close-requested", ())
                    .is_err()
            {
                self.requested.store(false, Ordering::Release);
            }
        }
    }
}

#[tauri::command]
pub fn request_confirmation_attention(
    window: Window,
    app: State<'_, AppState>,
    gate: State<'_, CloseGate>,
    native_close: bool,
) {
    if window.label() != "main" {
        return;
    }
    if native_close {
        if !gate.requested.load(Ordering::Acquire) {
            return;
        }
    } else if app
        .recording
        .as_ref()
        .is_some_and(|service| service.snapshot().state != showhow_core::SessionState::Idle)
    {
        return;
    }
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    if !window.is_focused().unwrap_or(false) {
        let _ = window.set_focus();
        if !window.is_focused().unwrap_or(false) {
            let _ = window.request_user_attention(Some(UserAttentionType::Informational));
        }
    }
}

fn service(app: &AppState) -> Result<Arc<showhow_core::RecordingService>, AppError> {
    app.recording.clone().ok_or(AppError::UNSUPPORTED)
}

pub(crate) fn repository(library: &Library) -> Result<Arc<dyn WorkflowRepository>, AppError> {
    library.0.clone().ok_or(AppError::STORE_IO)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveRequest {
    revision: u64,
    content_revision: u64,
    edit: Option<showhow_core::WorkflowEdit>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenRequest {
    id: String,
    revision: u64,
    discard: bool,
}

#[tauri::command]
pub fn get_persistence_status(app: State<'_, AppState>) -> Result<PersistenceStatus, AppError> {
    Ok(service(&app)?.persistence_status())
}

#[tauri::command]
pub async fn list_workflows(library: State<'_, Library>) -> Result<Vec<LibraryEntry>, AppError> {
    let repository = repository(&library)?;
    tauri::async_runtime::spawn_blocking(move || repository.list())
        .await
        .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub async fn delete_workflow(
    app: State<'_, AppState>,
    library: State<'_, Library>,
    id: String,
    stored_revision: u64,
    revision: u64,
    confirmed: bool,
) -> Result<(), AppError> {
    if !confirmed {
        return Err(AppError::STORE_DIRTY);
    }
    let id = WorkflowId::parse(id)?;
    let service = service(&app)?;
    let repository = repository(&library)?;
    tauri::async_runtime::spawn_blocking(move || {
        service.delete_saved_workflow(
            repository.as_ref(),
            revision,
            &showhow_core::StoredVersion {
                id,
                revision: stored_revision,
            },
        )
    })
    .await
    .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub async fn save_workflow(
    app: State<'_, AppState>,
    library: State<'_, Library>,
    request: SaveRequest,
) -> Result<PersistenceStatus, AppError> {
    let service = service(&app)?;
    let repository = repository(&library)?;
    tauri::async_runtime::spawn_blocking(move || {
        service.save_workflow(
            repository.as_ref(),
            request.revision,
            request.content_revision,
            request.edit,
        )
    })
    .await
    .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub async fn load_workflow(
    app: State<'_, AppState>,
    library: State<'_, Library>,
    request: OpenRequest,
) -> Result<PersistenceStatus, AppError> {
    let id = WorkflowId::parse(request.id)?;
    let service = service(&app)?;
    let repository = repository(&library)?;
    tauri::async_runtime::spawn_blocking(move || {
        service.load_workflow(repository.as_ref(), &id, request.revision, request.discard)
    })
    .await
    .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub fn resolve_window_close(
    window: WebviewWindow,
    app: State<'_, AppState>,
    gate: State<'_, CloseGate>,
    revision: u64,
    decision: &str,
) -> Result<(), AppError> {
    if !gate.requested.load(Ordering::Acquire) {
        return Err(AppError::INVALID_STATE);
    }
    if decision == "cancel" {
        gate.requested.store(false, Ordering::Release);
        return Ok(());
    }
    if !matches!(decision, "close" | "discard") {
        return Err(AppError::INVALID_STATE);
    }
    let recording = app.recording.clone();
    if let Some(service) = &recording {
        service.prepare_close(revision, decision == "discard")?;
    }
    gate.approved.store(true, Ordering::Release);
    gate.requested.store(false, Ordering::Release);
    if window.close().is_err() {
        gate.approved.store(false, Ordering::Release);
        gate.requested.store(true, Ordering::Release);
        if let Some(service) = recording {
            service.release_close();
        }
        return Err(AppError::INTERNAL);
    }
    Ok(())
}
