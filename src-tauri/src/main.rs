#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod foundation;
mod pdf_export;
mod recording;

use recording::{
    DesktopEvents, discover_recording_targets, edit_workflow, get_recording_draft,
    get_screenshot_preview, pause_recording, redact_screenshot, resume_recording, start_recording,
    stop_recording,
};
use std::sync::Arc;
use tauri::Manager;

use foundation::{AppState, get_app_info, get_platform_capabilities, get_session_state};
use pdf_export::{ExportState, cancel_pdf_export, export_pdf};
use showhow_core::AppError;
use std::process::ExitCode;
use tauri::{WebviewWindowBuilder, webview::NewWindowResponse};

fn main() -> ExitCode {
    let events = Arc::new(DesktopEvents::default());
    match build_app(Arc::clone(&events)) {
        Ok(app) => {
            let recording = app.state::<AppState>().recording.clone();
            let on_exit = recording.clone();
            let exports = app.state::<ExportState>().inner().clone();
            let cancel_exports = exports.clone();
            let code = app.run_return(move |_, event| {
                if matches!(
                    event,
                    tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
                ) {
                    cancel_exports.shutdown();
                    if let Some(recording) = &on_exit {
                        recording.request_shutdown();
                    }
                }
            });
            exports.wait_for_cleanup();
            events.attach(None);
            if let Some(recording) = recording
                && let Err(error) = recording.shutdown()
            {
                eprintln!("{}: {}", error.code, error.message);
                return ExitCode::FAILURE;
            }
            u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
        }
        Err(error) => {
            let failure = AppError::STARTUP_FAILED;
            eprintln!("{}: {} ({error})", failure.code, failure.message);
            ExitCode::FAILURE
        }
    }
}

fn build_app(events: Arc<DesktopEvents>) -> Result<tauri::App, Box<dyn std::error::Error>> {
    #[cfg(windows)]
    let recording = {
        let native = Arc::new(showhow_platform::WindowsRecording::default());
        Some(Arc::new(
            showhow_core::RecordingService::new(
                showhow_core::SessionCoordinator::default(),
                native.clone(),
                native,
                Arc::new(showhow_platform::WindowsSessionLock),
                events.clone(),
            )
            .with_screenshots(Arc::new(showhow_infra::PngPreviewEncoder)),
        ))
    };
    #[cfg(not(windows))]
    let recording = None;

    let state = AppState::new(showhow_platform::current_platform(), recording);

    let app = tauri::Builder::default()
        .manage(state)
        .manage(ExportState::default())
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_platform_capabilities,
            get_session_state,
            discover_recording_targets,
            start_recording,
            pause_recording,
            resume_recording,
            stop_recording,
            get_recording_draft,
            edit_workflow,
            get_screenshot_preview,
            redact_screenshot,
            export_pdf,
            cancel_pdf_export
        ])
        .build(tauri::generate_context!())?;

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or_else(|| std::io::Error::other("Missing main WebView configuration"))?;

    WebviewWindowBuilder::from_config(&app, config)?
        .on_navigation(is_bundled_origin)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    events.attach(Some(app.handle().clone()));
    Ok(app)
}

fn is_bundled_origin(url: &tauri::Url) -> bool {
    let (scheme, host) = if cfg!(windows) {
        ("http", "tauri.localhost")
    } else {
        ("tauri", "localhost")
    };

    url.scheme() == scheme
        && url.host_str() == Some(host)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_admits_bundled_origin_only() -> Result<(), Box<dyn std::error::Error>> {
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };

        assert!(is_bundled_origin(&format!("{origin}/#home").parse()?));
        for url in [
            "https://example.invalid/",
            "http://tauri.localhost.example.invalid/",
            "http://tauri.localhost:8080/",
            "file:///index.html",
        ] {
            assert!(!is_bundled_origin(&url.parse()?));
        }
        Ok(())
    }
}
