use crate::{AppError, ScreenshotAsset, SessionId};
use serde::Deserialize;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportRequest {
    pub session_id: SessionId,
    pub content_revision: u64,
}

/// Read-only projection of the current ordered workflow. No preview IDs,
/// original screenshots, removed images or recorded action payloads.
pub struct ExportSnapshot {
    pub title: String,
    pub description: String,
    pub steps: Vec<ExportStep>,
}

pub struct ExportStep {
    pub instruction: String,
    pub image: Option<ScreenshotAsset>,
}

const ACTIVE: u8 = 0;
const CANCELLED: u8 = 1;
const PUBLISHING: u8 = 2;

/// Cancellation wins until the atomic publication boundary. A successful
/// transition to publication authorizes exactly one final file operation.
#[derive(Default)]
pub struct ExportControl(AtomicU8);

impl ExportControl {
    pub fn cancel(&self) -> bool {
        self.0
            .compare_exchange(ACTIVE, CANCELLED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.0.load(Ordering::Acquire) == CANCELLED {
            return Err(AppError::EXPORT_CANCELLED);
        }
        Ok(())
    }

    pub fn begin_publication(&self) -> Result<(), AppError> {
        self.0
            .compare_exchange(ACTIVE, PUBLISHING, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|state| {
                if state == CANCELLED {
                    AppError::EXPORT_CANCELLED
                } else {
                    AppError::EXPORT_FAILED
                }
            })
    }
}
