use crate::{
    foundation::AppState,
    pdf_export::{ExportProgress, ExportState, FileDialog, file_dialog},
};
use serde::{Deserialize, Serialize};
use showhow_core::{AppError, EncodedPreview, PersistenceStatus, WorkflowData};
use std::sync::{Mutex, mpsc};
use tauri::{State, WebviewWindow, ipc::Channel};

#[derive(Default)]
pub struct Packages(Mutex<CandidateSlot>);

#[derive(Default)]
struct CandidateSlot {
    next_id: u32,
    pending: Option<(u32, WorkflowData<EncodedPreview>)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackageExport {
    revision: u64,
    content_revision: u64,
    include_screenshots: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageReview {
    id: u32,
    title: String,
    step_count: usize,
    screenshot_count: usize,
}

#[tauri::command]
pub async fn export_workflow(
    window: WebviewWindow,
    app: State<'_, AppState>,
    exports: State<'_, ExportState>,
    request: PackageExport,
    job_id: u32,
    progress: Channel<ExportProgress>,
) -> Result<(), AppError> {
    let service = app.recording.clone().ok_or(AppError::UNSUPPORTED)?;
    let registration = exports.register(job_id)?;
    let (send, receive) = mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(file_dialog(&owner, FileDialog::SavePackage));
        })
        .map_err(|_| AppError::EXPORT_DIALOG)?;
    tauri::async_runtime::spawn_blocking(move || {
        let control = registration.control();
        let path = receive.recv().map_err(|_| AppError::EXPORT_DIALOG)??;
        control.check()?;
        service.export_package(
            request.revision,
            request.content_revision,
            request.include_screenshots,
            |data| {
                if progress.send(ExportProgress::Save).is_err() {
                    control.cancel();
                }
                showhow_infra::export_package(&path, data, control)
            },
        )
    })
    .await
    .map_err(|_| AppError::INTERNAL)?
}

#[tauri::command]
pub async fn import_workflow(
    window: WebviewWindow,
    app: State<'_, AppState>,
    exports: State<'_, ExportState>,
    packages: State<'_, Packages>,
) -> Result<PackageReview, AppError> {
    let service = app.recording.clone().ok_or(AppError::UNSUPPORTED)?;
    let status = service.persistence_status();
    if status.busy || status.state != showhow_core::SessionState::Idle {
        return Err(AppError::STORE_BUSY);
    }
    let registration = exports.register(u32::MAX)?;
    packages.0.lock().map_err(|_| AppError::INTERNAL)?.pending = None;
    let (send, receive) = mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(file_dialog(&owner, FileDialog::OpenPackage));
        })
        .map_err(|_| AppError::EXPORT_DIALOG)?;
    let (data, registration) = tauri::async_runtime::spawn_blocking(move || {
        let path = receive.recv().map_err(|_| AppError::EXPORT_DIALOG)??;
        let data = showhow_infra::read_package(&path, registration.control())?;
        Ok::<_, AppError>((data, registration))
    })
    .await
    .map_err(|_| AppError::INTERNAL)??;
    registration.control().check()?;
    let mut slot = packages.0.lock().map_err(|_| AppError::INTERNAL)?;
    let id = slot.next_id.checked_add(1).ok_or(AppError::INTERNAL)?;
    slot.next_id = id;
    let review = PackageReview {
        id,
        title: data.title.clone(),
        step_count: data.steps.len(),
        screenshot_count: data
            .steps
            .iter()
            .filter(|step| step.image.is_some())
            .count(),
    };
    slot.pending = Some((id, data));
    Ok(review)
}

#[tauri::command]
pub fn discard_package_review(packages: State<'_, Packages>, id: u32) -> Result<(), AppError> {
    let mut slot = packages.0.lock().map_err(|_| AppError::INTERNAL)?;
    if slot
        .pending
        .as_ref()
        .is_some_and(|(candidate, _)| *candidate == id)
    {
        slot.pending = None;
    }
    Ok(())
}

#[tauri::command]
pub fn apply_package_review(
    app: State<'_, AppState>,
    packages: State<'_, Packages>,
    id: u32,
    revision: u64,
    discard: bool,
) -> Result<PersistenceStatus, AppError> {
    let service = app.recording.as_ref().ok_or(AppError::UNSUPPORTED)?;
    let mut slot = packages.0.lock().map_err(|_| AppError::INTERNAL)?;
    let (_, data) = slot
        .pending
        .as_ref()
        .filter(|(candidate, _)| *candidate == id)
        .ok_or(AppError::PACKAGE_CANDIDATE)?;
    let status = service.import_package(revision, discard, data.clone())?;
    slot.pending = None;
    Ok(status)
}
