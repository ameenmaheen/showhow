//! Platform-independent ShowHow state and ports.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: &'static str,
}

impl AppError {
    pub const STARTUP_FAILED: Self = Self {
        code: "startup_failed",
        message: "ShowHow could not start.",
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub state: SessionState,
    pub revision: u32,
}

pub struct SessionCoordinator {
    snapshot: SessionSnapshot,
}

impl Default for SessionCoordinator {
    fn default() -> Self {
        Self {
            snapshot: SessionSnapshot {
                state: SessionState::Idle,
                revision: 0,
            },
        }
    }
}

impl SessionCoordinator {
    pub fn snapshot(&self) -> SessionSnapshot {
        self.snapshot
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityStatus {
    Available,
    NotImplemented,
    Unsupported,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    pub recording: CapabilityStatus,
    pub replay: CapabilityStatus,
    pub screenshot_capture: CapabilityStatus,
    pub redaction: CapabilityStatus,
    pub pdf_export: CapabilityStatus,
    pub workflow_import: CapabilityStatus,
}

pub trait PlatformInfo: Send + Sync {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> PlatformCapabilities;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinator_starts_idle() {
        let snapshot = SessionCoordinator::default().snapshot();
        assert_eq!(snapshot.state, SessionState::Idle);
        assert_eq!(snapshot.revision, 0);
    }

    #[test]
    fn snapshot_is_a_copy_of_authoritative_state() {
        let coordinator = SessionCoordinator::default();
        let mut caller_copy = coordinator.snapshot();
        caller_copy.revision += 1;
        assert_ne!(coordinator.snapshot(), caller_copy);
        assert_eq!(coordinator.snapshot(), coordinator.snapshot);
    }
}
