#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod replay;
#[cfg(windows)]
#[path = "../../windows_probe_lock.rs"]
mod windows_probe_lock;

#[tauri::command]
fn check_rust() -> &'static str {
    "ShowHow Rust command OK"
}

#[tauri::command]
fn capture_fixture() -> bool {
    std::env::args().any(|arg| arg == "--capture-fixture")
}

#[tauri::command]
fn report_ipc_smoke(window: tauri::WebviewWindow, response: String) {
    if cfg!(debug_assertions)
        && std::env::args().any(|arg| arg == "--ipc-smoke")
        && response == check_rust()
    {
        println!("ShowHow WebView IPC round trip OK");
        use tauri::Manager;
        window.app_handle().exit(0);
    }
}

fn main() {
    let builder = tauri::Builder::default().setup(|app| {
        use tauri::Manager;
        if capture_fixture() {
            app.get_webview_window("main")
                .expect("fixture window")
                .set_title("ShowHow Synthetic Capture Fixture")?;
        }
        Ok(())
    });
    #[cfg(windows)]
    let builder =
        builder
            .manage(replay::Replay::default())
            .invoke_handler(tauri::generate_handler![
                check_rust,
                capture_fixture,
                report_ipc_smoke,
                replay::run_fixture_replay
            ]);
    #[cfg(not(windows))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        check_rust,
        capture_fixture,
        report_ipc_smoke
    ]);
    builder
        .run(tauri::generate_context!())
        .expect("failed to run the ShowHow feasibility spike");
}
