use crate::capture::{
    CaptureFailure, CaptureKey, CaptureState, EncodedPreview, MAX_DRAFT_IMAGE_BYTES,
    MAX_IMAGE_BYTES, MAX_PREVIEW_BYTES, MAX_PREVIEWS, ScreenshotAsset,
};
use crate::{
    AppError, InputSample, RecordedAction, RecordingDraft, RecordingOutcome, SessionCommand,
    SessionId, SessionSnapshot, SessionState,
};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

pub const MAX_ACTIONS: usize = 1000;

struct RetainedImage {
    preview: Arc<[u8]>,
    asset: ScreenshotAsset,
}

pub struct SessionCoordinator {
    snapshot: SessionSnapshot,
    draft: Option<RecordingDraft>,
    images: BTreeMap<String, RetainedImage>,
    preview_bytes: usize,
    total_image_bytes: usize,
}

impl Default for SessionCoordinator {
    fn default() -> Self {
        Self {
            snapshot: SessionSnapshot {
                state: SessionState::Idle,
                revision: 0,
                session_id: None,
                action_count: 0,
                content_revision: 0,
                error: None,
            },
            draft: None,
            images: BTreeMap::new(),
            preview_bytes: 0,
            total_image_bytes: 0,
        }
    }
}

impl SessionCoordinator {
    pub fn snapshot(&self) -> SessionSnapshot {
        self.snapshot
    }

    pub(crate) fn draft(&self) -> Option<RecordingDraft> {
        self.draft.clone()
    }

    pub(crate) fn edit_workflow(
        &mut self,
        command: crate::WorkflowCommand,
    ) -> Result<(), AppError> {
        if self.snapshot.state != SessionState::Idle {
            return Err(AppError::BUSY);
        }
        if self.snapshot.content_revision != command.content_revision
            || self.draft.as_ref().map(|draft| draft.session_id) != Some(command.session_id)
        {
            return Err(AppError::STALE);
        }
        let draft = self.draft.as_mut().ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        let workflow = draft
            .workflow
            .as_mut()
            .ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        if let Some(image_id) = workflow.apply(command.edit)? {
            for action in &mut draft.actions {
                if matches!(&action.capture, Some(CaptureState::Captured { image_id: id, .. }) if id == &image_id)
                {
                    action.capture = Some(CaptureState::Removed);
                    break;
                }
            }
            self.remove_image(&image_id);
        }
        self.snapshot.content_revision += 1;
        // Invalidate any draft replacement approval based on the pre-edit Idle revision.
        self.snapshot.revision += 1;
        Ok(())
    }

    pub(crate) fn reserve(
        &mut self,
        revision: u64,
        replace_draft: bool,
    ) -> Result<SessionId, AppError> {
        if self.snapshot.state != SessionState::Idle {
            return Err(AppError::BUSY);
        }
        if self.snapshot.revision != revision {
            return Err(AppError::STALE);
        }
        if self
            .draft
            .as_ref()
            .is_some_and(RecordingDraft::requires_replacement)
            && !replace_draft
        {
            return Err(AppError::REPLACE_REQUIRED);
        }
        self.snapshot.error = None;
        self.transition(SessionState::Starting);
        let id = SessionId(self.snapshot.revision);
        self.snapshot.session_id = Some(id);
        self.snapshot.action_count = 0;
        Ok(id)
    }

    pub(crate) fn activate(&mut self, id: SessionId) {
        self.images.clear();
        self.preview_bytes = 0;
        self.total_image_bytes = 0;
        self.snapshot.content_revision += 1;
        self.draft = Some(RecordingDraft {
            session_id: id,
            actions: Vec::new(),
            outcome: None,
            workflow: None,
        });
        self.transition(SessionState::Recording);
    }

    pub(crate) fn check(&self, command: SessionCommand) -> Result<(), AppError> {
        if self.snapshot.session_id != Some(command.session_id)
            || self.snapshot.revision != command.revision
        {
            return Err(AppError::STALE);
        }
        Ok(())
    }

    pub(crate) fn transition(&mut self, state: SessionState) {
        if self.snapshot.state == SessionState::Recording && state != SessionState::Recording {
            self.skip_pending(CaptureFailure::Cancelled);
        }
        self.snapshot.state = state;
        self.snapshot.revision += 1;
    }

    pub(crate) fn record(
        &mut self,
        id: SessionId,
        started: Instant,
        sample: InputSample,
    ) -> Result<bool, AppError> {
        if self.snapshot.session_id != Some(id)
            || self.snapshot.state != SessionState::Recording
            || !sample.target_matches
        {
            return Ok(false);
        }
        self.skip_pending(CaptureFailure::Superseded);
        let draft = self.draft.as_mut().ok_or(AppError::INTERNAL)?;
        if draft.actions.len() >= MAX_ACTIONS {
            return Err(AppError::ACTION_LIMIT);
        }
        draft.actions.push(RecordedAction {
            session_id: id,
            sequence: draft.actions.len() + 1,
            elapsed_ms: sample
                .observed_at
                .saturating_duration_since(started)
                .as_millis() as u64,
            action: sample.action,
            instruction: sample.action.instruction().into(),
            capture: None,
        });
        self.snapshot.action_count = draft.actions.len();
        Ok(true)
    }

    fn skip_pending(&mut self, reason: CaptureFailure) {
        if let Some(action) = self
            .draft
            .as_mut()
            .and_then(|draft| draft.actions.last_mut())
            && matches!(action.capture, Some(CaptureState::Pending))
        {
            action.capture = Some(CaptureState::Skipped { reason });
            self.snapshot.content_revision += 1;
        }
    }

    pub(crate) fn authorize_capture(&mut self, id: SessionId) -> CaptureKey {
        let key = CaptureKey {
            session: id,
            sequence: self.snapshot.action_count,
            revision: self.snapshot.revision,
        };
        if let Some(action) = self
            .draft
            .as_mut()
            .and_then(|draft| draft.actions.last_mut())
        {
            action.capture = Some(CaptureState::Pending);
            self.snapshot.content_revision += 1;
        }
        key
    }

    pub(crate) fn capture_pending(&self, key: CaptureKey) -> bool {
        self.snapshot.state == SessionState::Recording
            && self.snapshot.session_id == Some(key.session)
            && self.snapshot.revision == key.revision
            && self.snapshot.action_count == key.sequence
            && self
                .draft
                .as_ref()
                .and_then(|draft| draft.actions.last())
                .is_some_and(|action| matches!(action.capture, Some(CaptureState::Pending)))
    }

    pub(crate) fn complete_capture(
        &mut self,
        key: CaptureKey,
        result: Result<EncodedPreview, CaptureFailure>,
    ) {
        if !self.capture_pending(key) {
            return;
        }
        let Some(action) = self
            .draft
            .as_mut()
            .and_then(|draft| draft.actions.last_mut())
        else {
            return;
        };
        action.capture = Some(match result {
            Ok(preview)
                if !preview.bytes.is_empty()
                    && preview.bytes.len() <= MAX_IMAGE_BYTES
                    && preview.asset.valid()
                    && self.images.len() < MAX_PREVIEWS
                    && self.preview_bytes + preview.bytes.len() <= MAX_PREVIEW_BYTES
                    && self.total_image_bytes + preview.bytes.len() + preview.asset.rgba.len()
                        <= MAX_DRAFT_IMAGE_BYTES =>
            {
                let image_id = format!("{}-{}", key.session.0, key.sequence);
                self.preview_bytes += preview.bytes.len();
                self.total_image_bytes += preview.bytes.len() + preview.asset.rgba.len();
                let asset = preview.asset.metadata;
                self.images.insert(
                    image_id.clone(),
                    RetainedImage {
                        preview: preview.bytes.into(),
                        asset: preview.asset,
                    },
                );
                CaptureState::Captured {
                    image_id,
                    width: preview.width,
                    height: preview.height,
                    asset,
                }
            }
            Ok(_) => CaptureState::Skipped {
                reason: CaptureFailure::Limit,
            },
            Err(reason @ (CaptureFailure::Unavailable | CaptureFailure::Encoding)) => {
                CaptureState::Failed { reason }
            }
            Err(reason) => CaptureState::Skipped { reason },
        });
        self.snapshot.content_revision += 1;
    }

    pub(crate) fn preview(&self, session: SessionId, image_id: &str) -> Option<Arc<[u8]>> {
        self.draft
            .as_ref()
            .filter(|draft| draft.session_id == session)?;
        self.images.get(image_id).map(|image| image.preview.clone())
    }

    fn remove_image(&mut self, image_id: &str) {
        if let Some(image) = self.images.remove(image_id) {
            self.preview_bytes -= image.preview.len();
            self.total_image_bytes -= image.preview.len() + image.asset.rgba.len();
        }
    }

    pub(crate) fn fail(&mut self, error: AppError) {
        if self.snapshot.error.is_none() {
            self.snapshot.error = Some(error);
            self.snapshot.revision += 1;
        }
        if let Some(draft) = &mut self.draft
            && Some(draft.session_id) == self.snapshot.session_id
        {
            draft
                .outcome
                .get_or_insert(RecordingOutcome::Incomplete { error });
        }
    }

    pub(crate) fn finish(&mut self) {
        if let Some(draft) = &mut self.draft
            && Some(draft.session_id) == self.snapshot.session_id
        {
            let outcome = draft.outcome.get_or_insert(RecordingOutcome::Complete);
            if *outcome == RecordingOutcome::Complete {
                draft.workflow = Some(crate::WorkflowDraft::from_recording(&draft.actions));
                self.snapshot.content_revision += 1;
            }
        }
        self.transition(SessionState::Idle);
        self.snapshot.session_id = None;
        self.snapshot.action_count = 0;
    }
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
