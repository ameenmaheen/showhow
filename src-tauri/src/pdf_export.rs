use crate::{
    foundation::AppState,
    persistence::{Library, repository},
};
use serde::{Deserialize, Serialize};
use showhow_core::{AppError, ExportControl, ExportRequest};
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, mpsc},
};
use tauri::{State, WebviewWindow, ipc::Channel};

#[derive(Default)]
struct Jobs {
    active: Option<Arc<Job>>,
    closing: bool,
}

struct Job {
    id: u32,
    control: ExportControl,
}

#[derive(Clone, Default)]
pub struct ExportState {
    inner: Arc<(Mutex<Jobs>, Condvar)>,
}

pub(crate) struct Registration {
    state: ExportState,
    job: Arc<Job>,
}

impl Registration {
    pub(crate) fn control(&self) -> &ExportControl {
        &self.job.control
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let (mutex, done) = &*self.state.inner;
        if let Ok(mut jobs) = mutex.lock() {
            jobs.active = None;
            done.notify_all();
        }
    }
}

impl ExportState {
    pub(crate) fn register(&self, id: u32) -> Result<Registration, AppError> {
        let mut jobs = self.inner.0.lock().map_err(|_| AppError::INTERNAL)?;
        if jobs.closing {
            return Err(AppError::EXPORT_CANCELLED);
        }
        if jobs.active.is_some() {
            return Err(AppError::EXPORT_BUSY);
        }
        let job = Arc::new(Job {
            id,
            control: ExportControl::default(),
        });
        jobs.active = Some(job.clone());
        Ok(Registration {
            state: self.clone(),
            job,
        })
    }

    fn cancel(&self, id: u32) -> Result<bool, AppError> {
        let jobs = self.inner.0.lock().map_err(|_| AppError::INTERNAL)?;
        Ok(jobs
            .active
            .as_ref()
            .is_some_and(|job| job.id == id && job.control.cancel()))
    }

    pub fn shutdown(&self) {
        if let Ok(mut jobs) = self.inner.0.lock() {
            jobs.closing = true;
            if let Some(job) = &jobs.active {
                job.control.cancel();
            }
        }
    }

    pub fn wait_for_cleanup(&self) {
        let (lock, done) = &*self.inner;
        if let Ok(jobs) = lock.lock() {
            // Allow cooperative cancellation and temp-file cleanup. Some OS
            // calls, such as a stalled filesystem sync, cannot be interrupted.
            drop(
                done.wait_timeout_while(jobs, std::time::Duration::from_secs(3), |jobs| {
                    jobs.active.is_some()
                }),
            );
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum ExportProgress {
    Render { completed: usize, total: usize },
    Save,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedExport {
    pub revision: u64,
    id: String,
    stored_revision: u64,
}

impl SavedExport {
    pub(crate) fn version(self) -> Result<(u64, showhow_core::StoredVersion), AppError> {
        Ok((
            self.revision,
            showhow_core::StoredVersion {
                id: showhow_core::WorkflowId::parse(self.id)?,
                revision: self.stored_revision,
            },
        ))
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum PdfExportSource {
    Draft(ExportRequest),
    Saved(SavedExport),
}

#[tauri::command]
pub async fn export_pdf(
    window: WebviewWindow,
    app: State<'_, AppState>,
    exports: State<'_, ExportState>,
    library: State<'_, Library>,
    request: PdfExportSource,
    job_id: u32,
    progress: Channel<ExportProgress>,
) -> Result<(), AppError> {
    let service = app.recording.clone().ok_or(AppError::UNSUPPORTED)?;
    let destination_source = match request {
        PdfExportSource::Draft(request) => {
            service.check_pdf_export(&request)?;
            Ok(request)
        }
        PdfExportSource::Saved(saved) => Err((repository(&library)?, saved.version()?)),
    };
    let registration = exports.register(job_id)?;
    let (send, receive) = mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(file_dialog(&owner, FileDialog::SavePdf));
        })
        .map_err(|_| AppError::EXPORT_DIALOG)?;

    tauri::async_runtime::spawn_blocking(move || {
        let registration = registration;
        let control = &registration.job.control;
        let destination = receive.recv().map_err(|_| AppError::EXPORT_DIALOG)??;
        control.check()?;
        let render = |snapshot: &showhow_core::ExportSnapshot| {
            if snapshot.steps.is_empty() {
                return Err(AppError::EXPORT_EMPTY);
            }
            if progress
                .send(ExportProgress::Render {
                    completed: 0,
                    total: snapshot.steps.len(),
                })
                .is_err()
            {
                control.cancel();
            }
            let bytes = showhow_infra::render_pdf(snapshot, control, |completed, total| {
                if progress
                    .send(ExportProgress::Render { completed, total })
                    .is_err()
                {
                    control.cancel();
                }
            })?;
            if progress.send(ExportProgress::Save).is_err() {
                control.cancel();
            }
            showhow_infra::save_pdf(&destination, &bytes, control)
        };
        match destination_source {
            Ok(request) => render(service.begin_pdf_export(&request)?.snapshot()),
            Err((repository, (revision, version))) => {
                service.export_saved(repository.as_ref(), revision, &version, true, |workflow| {
                    render(&showhow_core::ExportSnapshot {
                        title: workflow.title,
                        description: workflow.description,
                        steps: workflow
                            .steps
                            .into_iter()
                            .map(|step| showhow_core::ExportStep {
                                instruction: step.instruction,
                                image: step.image,
                            })
                            .collect(),
                    })
                })
            }
        }
    })
    .await
    .map_err(|_| AppError::EXPORT_FAILED)?
}

#[tauri::command]
pub fn cancel_pdf_export(exports: State<'_, ExportState>, job_id: u32) -> Result<bool, AppError> {
    exports.cancel(job_id)
}

pub(crate) enum FileDialog {
    SavePdf,
    SavePackage,
    OpenPackage,
}

#[cfg(windows)]
pub(crate) fn file_dialog(owner: &WebviewWindow, kind: FileDialog) -> Result<PathBuf, AppError> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_DONTADDTORECENT,
        OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_NOREADONLYRETURN, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };

    let hwnd = owner.hwnd().map_err(|_| AppError::EXPORT_DIALOG)?;
    let mut buffer = vec![0u16; 32_768];
    let (filename, filter, extension, title, open) = match kind {
        FileDialog::SavePdf => (
            "ShowHow guide.pdf",
            "PDF files\0*.pdf\0\0",
            "pdf\0",
            "Save ShowHow PDF to a new file\0",
            false,
        ),
        FileDialog::SavePackage => (
            "ShowHow workflow.showhow",
            "ShowHow files\0*.showhow\0\0",
            "showhow\0",
            "Save ShowHow package to a new file\0",
            false,
        ),
        FileDialog::OpenPackage => (
            "",
            "ShowHow files\0*.showhow\0\0",
            "showhow\0",
            "Open ShowHow package\0",
            true,
        ),
    };
    for (cell, letter) in buffer.iter_mut().zip(filename.encode_utf16()) {
        *cell = letter;
    }
    let filter: Vec<_> = filter.encode_utf16().collect();
    let extension: Vec<_> = extension.encode_utf16().collect();
    let title: Vec<_> = title.encode_utf16().collect();
    let mut options = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd.0,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | OFN_NOCHANGEDIR
            | if open {
                OFN_FILEMUSTEXIST
            } else {
                OFN_NOREADONLYRETURN
            },
        ..Default::default()
    };
    // The call runs on the owner UI thread. All input UTF-16 strings are
    // terminated and remain live, and the writable buffer has nMaxFile cells.
    if unsafe {
        if open {
            GetOpenFileNameW(&mut options)
        } else {
            GetSaveFileNameW(&mut options)
        }
    } == 0
    {
        // The error belongs to this thread's immediately preceding dialog call.
        return Err(if unsafe { CommDlgExtendedError() } == 0 {
            AppError::EXPORT_CANCELLED
        } else {
            AppError::EXPORT_DIALOG
        });
    }
    let end = buffer
        .iter()
        .position(|&cell| cell == 0)
        .ok_or(AppError::EXPORT_DIALOG)?;
    Ok(std::ffi::OsString::from_wide(&buffer[..end]).into())
}

#[cfg(not(windows))]
pub(crate) fn file_dialog(_: &WebviewWindow, _: FileDialog) -> Result<PathBuf, AppError> {
    Err(AppError::UNSUPPORTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_jobs_are_exclusive_and_cancel_only_by_matching_id() {
        let manager = ExportState::default();
        let registration = manager.register(12).unwrap();
        assert!(matches!(manager.register(13), Err(AppError::EXPORT_BUSY)));
        assert!(!manager.cancel(13).unwrap());
        assert_eq!(registration.job.control.check(), Ok(()));
        assert!(manager.cancel(12).unwrap());
        manager.shutdown();
        assert_eq!(
            registration.job.control.check(),
            Err(AppError::EXPORT_CANCELLED)
        );
        drop(registration);
        assert!(matches!(
            manager.register(13),
            Err(AppError::EXPORT_CANCELLED)
        ));
    }

    #[test]
    fn export_wire_has_revision_and_cannot_choose_a_path() {
        let valid = r#"{"sessionId":4,"contentRevision":8}"#;
        let request: ExportRequest = serde_json::from_str(valid).unwrap();
        assert_eq!(request.content_revision, 8);
        assert!(serde_json::from_str::<ExportRequest>(r#"{"sessionId":4}"#).is_err());
        assert!(
            serde_json::from_str::<ExportRequest>(
                r#"{"sessionId":4,"contentRevision":8,"destination":"test.pdf"}"#
            )
            .is_err()
        );
    }
}
