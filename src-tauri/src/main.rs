#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod foundation;

use foundation::{AppState, get_app_info, get_platform_capabilities, get_session_state};
use showhow_core::{AppError, SessionCoordinator};
use std::process::ExitCode;
use tauri::{WebviewWindowBuilder, webview::NewWindowResponse};

fn main() -> ExitCode {
    match build_app() {
        Ok(app) => {
            u8::try_from(app.run_return(|_, _| {})).map_or(ExitCode::FAILURE, ExitCode::from)
        }
        Err(error) => {
            let failure = AppError::STARTUP_FAILED;
            eprintln!("{}: {} ({error})", failure.code, failure.message);
            ExitCode::FAILURE
        }
    }
}

fn build_app() -> Result<tauri::App, Box<dyn std::error::Error>> {
    let state = AppState::new(
        showhow_platform::current_platform(),
        SessionCoordinator::default(),
    );

    let app = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_platform_capabilities,
            get_session_state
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
