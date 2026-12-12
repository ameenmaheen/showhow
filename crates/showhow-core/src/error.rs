use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: &'static str,
}

impl AppError {
    pub const PACKAGE_INVALID: Self = Self::new(
        "package_invalid",
        "The .showhow package is malformed or exceeds its limits.",
    );
    pub const PACKAGE_VERSION: Self = Self::new(
        "package_version",
        "This .showhow package version is unsupported.",
    );
    pub const PACKAGE_IO: Self =
        Self::new("package_io", "Could not read or write the .showhow file.");
    pub const PACKAGE_CANDIDATE: Self = Self::new(
        "package_candidate",
        "The package review expired. Open the file again.",
    );

    pub const STORE_INVALID: Self = Self::new(
        "store_invalid",
        "The saved workflow is corrupt or exceeds a storage limit.",
    );
    pub const STORE_VERSION: Self = Self::new(
        "store_version",
        "This saved workflow format version is unsupported.",
    );
    pub const STORE_SHARING: Self = Self::new(
        "store_sharing",
        "Another program is holding the saved workflow open. Close it and retry.",
    );
    pub const STORE_IO: Self = Self::new(
        "store_io",
        "The workflow library could not be accessed or safely updated.",
    );
    pub const STORE_CONFLICT: Self = Self::new(
        "store_conflict",
        "The saved workflow changed in another window. Reopen it before updating.",
    );
    pub const STORE_BUSY: Self = Self::new(
        "store_busy",
        "Wait for the current save, open or export to finish.",
    );
    pub const STORE_DIRTY: Self = Self::new(
        "store_dirty",
        "Save or explicitly discard current work before continuing.",
    );

    pub const EXPORT_BUSY: Self = Self::new(
        "export_busy",
        "Finish or cancel the current PDF export first.",
    );
    pub const EXPORT_EMPTY: Self =
        Self::new("export_empty", "Add a workflow step before exporting.");
    pub const EXPORT_CANCELLED: Self = Self::new("export_cancelled", "PDF export was cancelled.");
    pub const EXPORT_DIALOG: Self =
        Self::new("export_dialog", "The PDF save dialog could not open.");
    pub const EXPORT_EXISTS: Self = Self::new(
        "export_exists",
        "This filename already exists. Choose a new PDF filename.",
    );
    pub const EXPORT_DESTINATION: Self = Self::new(
        "export_destination",
        "Could not safely save the PDF at that location. Choose another folder or filename.",
    );
    pub const EXPORT_TEXT: Self = Self::new(
        "export_text",
        "The PDF font cannot represent some workflow text. Edit unsupported characters and try again.",
    );
    pub const EXPORT_FAILED: Self =
        Self::new("export_failed", "Could not generate the complete PDF.");

    pub const INVALID_REDACTION: Self = Self::new(
        "invalid_redaction",
        "Select a nonempty region inside the screenshot and confirm permanent redaction.",
    );
    pub const REDACTION_FAILED: Self = Self::new(
        "redaction_failed",
        "The sanitized preview could not be prepared within the image limits.",
    );
    pub const WORKFLOW_UNAVAILABLE: Self = Self::new(
        "workflow_unavailable",
        "Finish a recording before editing its workflow.",
    );
    pub const INVALID_EDIT: Self =
        Self::new("invalid_edit", "The requested workflow edit is invalid.");
    pub const STEP_LIMIT: Self =
        Self::new("step_limit", "This workflow has reached its step limit.");
    pub const CAPTURE_UNAVAILABLE: Self = Self::new(
        "capture_unavailable",
        "Screenshot capture is unavailable. Recording can start with screenshots disabled.",
    );
    pub const PREVIEW_UNAVAILABLE: Self = Self::new(
        "preview_unavailable",
        "This screenshot is unavailable in the current draft.",
    );
    pub const REPLACE_REQUIRED: Self = Self::new(
        "draft_confirmation_required",
        "Confirm replacement of the current draft before starting.",
    );
    pub const INDICATOR: Self = Self::new(
        "indicator_failed",
        "The recording status indicator could not be displayed.",
    );
    pub const CONTROL_TIMEOUT: Self = Self::new(
        "control_timeout",
        "The recording control was not acknowledged. Check the current session or press F9 to stop.",
    );
    pub const STARTUP_FAILED: Self = Self::new("startup_failed", "ShowHow could not start.");
    pub const BUSY: Self = Self::new(
        "session_busy",
        "A recording session is already active or shutting down.",
    );
    pub const STALE: Self = Self::new(
        "stale_session",
        "The session changed. Refresh and try again.",
    );
    pub const INVALID_STATE: Self = Self::new(
        "invalid_state",
        "That control is unavailable in the current session state.",
    );
    pub const INVALID_TARGET: Self = Self::new(
        "invalid_target",
        "The selected window is no longer available. Refresh the target list.",
    );
    pub const UNSUPPORTED: Self =
        Self::new("unsupported", "Recording is unavailable on this platform.");
    pub const DISCOVERY: Self = Self::new(
        "discovery_failed",
        "ShowHow could not enumerate target windows.",
    );
    pub const LISTENER: Self = Self::new(
        "listener_failed",
        "ShowHow could not initialize or continue native input collection.",
    );
    pub const LOCK_BUSY: Self = Self::new(
        "desktop_busy",
        "Another ShowHow instance owns the desktop session.",
    );
    pub const LOCK_FAILED: Self = Self::new(
        "desktop_lock_failed",
        "ShowHow could not acquire the desktop session lock.",
    );
    pub const LOCK_ABANDONED: Self = Self::new(
        "desktop_lock_abandoned",
        "A previous ShowHow session ended unexpectedly. Try starting again.",
    );
    pub const CLEANUP: Self = Self::new(
        "cleanup_incomplete",
        "Native cleanup did not finish. New sessions are blocked while cleanup is retried.",
    );
    pub const OVERFLOW: Self = Self::new(
        "input_overflow",
        "Input arrived faster than it could be recorded. The draft is incomplete.",
    );
    pub const ACTION_LIMIT: Self = Self::new(
        "action_limit",
        "The recording action limit was reached. The draft is incomplete.",
    );
    pub const TIME_LIMIT: Self = Self::new(
        "time_limit",
        "The recording time limit was reached. The draft is incomplete.",
    );
    pub const INTERNAL: Self = Self::new(
        "internal_error",
        "ShowHow could not complete the operation.",
    );

    pub(crate) const fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
    }
}
