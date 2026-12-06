use crate::foundation::AppState;
use serde::Serialize;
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

struct Registration {
    state: ExportState,
    job: Arc<Job>,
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
    fn register(&self, id: u32) -> Result<Registration, AppError> {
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

#[tauri::command]
pub async fn export_pdf(
    window: WebviewWindow,
    app: State<'_, AppState>,
    exports: State<'_, ExportState>,
    request: ExportRequest,
    job_id: u32,
    progress: Channel<ExportProgress>,
) -> Result<(), AppError> {
    let service = app.recording.clone().ok_or(AppError::UNSUPPORTED)?;
    service.check_pdf_export(&request)?;
    let registration = exports.register(job_id)?;
    let (send, receive) = mpsc::sync_channel(1);
    let owner = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(save_dialog(&owner));
        })
        .map_err(|_| AppError::EXPORT_DIALOG)?;

    tauri::async_runtime::spawn_blocking(move || {
        let registration = registration;
        let control = &registration.job.control;
        let destination = receive.recv().map_err(|_| AppError::EXPORT_DIALOG)??;
        control.check()?;
        let lease = service.begin_pdf_export(&request)?;
        if progress
            .send(ExportProgress::Render {
                completed: 0,
                total: lease.snapshot().steps.len(),
            })
            .is_err()
        {
            control.cancel();
        }
        let bytes = showhow_infra::render_pdf(lease.snapshot(), control, |completed, total| {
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
    })
    .await
    .map_err(|_| AppError::EXPORT_FAILED)?
}

#[tauri::command]
pub fn cancel_pdf_export(exports: State<'_, ExportState>, job_id: u32) -> Result<bool, AppError> {
    exports.cancel(job_id)
}

#[cfg(windows)]
fn save_dialog(owner: &WebviewWindow) -> Result<PathBuf, AppError> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetSaveFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_NOCHANGEDIR,
        OFN_NOREADONLYRETURN, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    };

    let hwnd = owner.hwnd().map_err(|_| AppError::EXPORT_DIALOG)?;
    let mut buffer = vec![0u16; 32_768];
    for (cell, letter) in buffer.iter_mut().zip("ShowHow guide.pdf".encode_utf16()) {
        *cell = letter;
    }
    let filter: Vec<_> = "PDF files\0*.pdf\0\0".encode_utf16().collect();
    let extension: Vec<_> = "pdf\0".encode_utf16().collect();
    let title: Vec<_> = "Save ShowHow PDF to a new file\0".encode_utf16().collect();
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
            | OFN_NOREADONLYRETURN,
        ..Default::default()
    };
    // The call runs on the owner UI thread. All input UTF-16 strings are
    // terminated and remain live, and the writable buffer has nMaxFile cells.
    if unsafe { GetSaveFileNameW(&mut options) } == 0 {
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
fn save_dialog(_: &WebviewWindow) -> Result<PathBuf, AppError> {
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
