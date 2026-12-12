#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod foundation;
mod package;
mod pdf_export;
use package::{
    Packages, apply_package_review, discard_package_review, export_workflow, import_workflow,
};
mod persistence;
use persistence::{
    CloseGate, Library, delete_workflow, get_persistence_status, list_workflows, load_workflow,
    request_confirmation_attention, resolve_window_close, save_workflow,
};
mod recording;
mod replay;
use replay::{
    Replay, approve_replay, approve_replay_step, cancel_replay, confirm_replay_outcome,
    discover_replay_targets, get_replay_status, pause_replay, prepare_replay, resume_replay,
};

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
            let handle = app.handle().clone();
            let code = app.run_return(move |app, event| {
                if matches!(
                    event,
                    tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
                ) {
                    cancel_exports.shutdown();
                    app.state::<Replay>().request_stop();
                    if let Some(recording) = &on_exit {
                        recording.request_shutdown();
                    }
                }
            });
            handle.state::<Replay>().shutdown();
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
                showhow_core::SessionCoordinator::with_runtime_seed(
                    uuid::Uuid::new_v4().as_u128() as u64
                ),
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

    let builder = tauri::Builder::default();
    #[cfg(windows)]
    // ShowHow uses dedicated Win32 hooks instead of Tao's raw DeviceEvents.
    // Tao's default raw registration prevented the replay hook from seeing
    // SendInput events in the integrated Windows app.
    let builder = builder.device_event_filter(tauri::DeviceEventFilter::Always);
    #[cfg(all(test, windows))]
    let builder = builder.any_thread();
    let app = builder
        .manage(state)
        .manage(Replay::default())
        .manage(Packages::default())
        .manage(CloseGate::default())
        .setup(|app| {
            #[cfg(not(test))]
            let root = app.path().app_local_data_dir().ok();
            #[cfg(all(test, windows))]
            let root = Some(
                std::env::var_os("SHOWHOW_VISUAL_LIBRARY")
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| {
                        std::env::temp_dir()
                            .join(format!("showhow-replay-test-{}", uuid::Uuid::new_v4()))
                    }),
            );
            #[cfg(all(test, not(windows)))]
            let root = None::<std::path::PathBuf>;
            let repository = root.map(|root| {
                Arc::new(showhow_infra::FileWorkflowRepository::new(
                    root.join("workflows"),
                )) as Arc<dyn showhow_core::WorkflowRepository>
            });
            app.manage(Library(repository));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                window.state::<CloseGate>().on_window_event(window, event);
            }
        })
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
            cancel_pdf_export,
            get_persistence_status,
            list_workflows,
            delete_workflow,
            load_workflow,
            save_workflow,
            resolve_window_close,
            request_confirmation_attention,
            export_workflow,
            import_workflow,
            discard_package_review,
            apply_package_review,
            discover_replay_targets,
            confirm_replay_outcome,
            prepare_replay,
            approve_replay,
            approve_replay_step,
            pause_replay,
            resume_replay,
            cancel_replay,
            get_replay_status
        ])
        .build(tauri::generate_context!())?;

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or_else(|| std::io::Error::other("Missing main WebView configuration"))?;

    let webview = WebviewWindowBuilder::from_config(&app, config)?;
    #[cfg(all(test, windows))]
    let webview = webview.data_directory(
        std::env::temp_dir().join(format!("showhow-webview-test-{}", uuid::Uuid::new_v4())),
    );
    webview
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
