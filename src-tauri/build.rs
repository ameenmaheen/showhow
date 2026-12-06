fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_app_info",
        "get_platform_capabilities",
        "get_session_state",
        "discover_recording_targets",
        "start_recording",
        "pause_recording",
        "resume_recording",
        "stop_recording",
        "get_recording_draft",
        "edit_workflow",
        "redact_screenshot",
        "get_screenshot_preview",
        "export_pdf",
        "cancel_pdf_export",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
