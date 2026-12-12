use crate::capture::{
    CaptureFailure, CaptureKey, CaptureState, EncodedPreview, MAX_DRAFT_IMAGE_BYTES,
    MAX_IMAGE_BYTES, MAX_PREVIEW_BYTES, MAX_PREVIEWS, ScreenshotAsset,
};
use crate::redaction::{PreparedRedaction, RedactionCommand};
use crate::{
    AppError, InputSample, RecordedAction, RecordingDraft, RecordingOutcome, SessionCommand,
    SessionId, SessionSnapshot, SessionState,
};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

mod persistence;

pub const MAX_ACTIONS: usize = 1000;

struct RetainedImage {
    preview: Arc<[u8]>,
    asset: ScreenshotAsset,
}

pub struct SessionCoordinator {
    snapshot: SessionSnapshot,
    runtime_base: u64,
    draft: Option<RecordingDraft>,
    images: BTreeMap<String, RetainedImage>,
    exporting: bool,
    persisting: bool,
    closing: bool,
    last_replay_plan: u64,
    replaying: bool,
    stored: Option<(crate::StoredVersion, u64)>,
    saved_pixels_changed: bool,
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
                startup_failed: false,
            },
            draft: None,
            runtime_base: 0,
            images: BTreeMap::new(),
            exporting: false,
            persisting: false,
            closing: false,
            last_replay_plan: 0,
            replaying: false,
            stored: None,
            saved_pixels_changed: false,
            preview_bytes: 0,
            total_image_bytes: 0,
        }
    }
}

impl SessionCoordinator {
    pub fn with_runtime_seed(seed: u64) -> Self {
        Self {
            runtime_base: seed & ((1 << 52) - 1),
            ..Self::default()
        }
    }

    fn runtime_session(&self, revision: u64) -> SessionId {
        SessionId(self.runtime_base + revision)
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        self.snapshot
    }

    pub(crate) fn draft(&self) -> Option<RecordingDraft> {
        self.draft.clone()
    }

    fn check_edit(&self, session: SessionId, content_revision: u64) -> Result<(), AppError> {
        if self.persisting || self.closing {
            return Err(AppError::STORE_BUSY);
        }
        if self.exporting {
            return Err(AppError::EXPORT_BUSY);
        }
        if self.replaying || self.snapshot.state != SessionState::Idle {
            return Err(AppError::BUSY);
        }
        if self.snapshot.content_revision != content_revision
            || self.draft.as_ref().map(|draft| draft.session_id) != Some(session)
        {
            return Err(AppError::STALE);
        }
        Ok(())
    }

    pub(crate) fn check_export(
        &self,
        request: &crate::ExportRequest,
    ) -> Result<&crate::WorkflowDraft, AppError> {
        self.check_edit(request.session_id, request.content_revision)?;
        let workflow = self
            .draft
            .as_ref()
            .filter(|draft| matches!(draft.outcome, Some(RecordingOutcome::Complete)))
            .and_then(|draft| draft.workflow.as_ref())
            .ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        if workflow.steps.is_empty() {
            return Err(AppError::EXPORT_EMPTY);
        }
        Ok(workflow)
    }

    /// Preview only. Native ownership and approval are separate.
    pub fn prepare_replay_plan(
        &mut self,
        revision: crate::ReplayRevision,
        target: crate::TargetId,
    ) -> Result<crate::ReplayPlan, AppError> {
        let id = self
            .last_replay_plan
            .checked_add(1)
            .ok_or(AppError::INTERNAL)?;
        let workflow = self.check_export(&crate::ExportRequest {
            session_id: revision.draft,
            content_revision: revision.content_revision,
        })?;
        let plan = crate::ReplayPlan::new(id, revision, target, workflow);
        self.last_replay_plan = id;
        Ok(plan)
    }

    pub(crate) fn reserve_replay(
        &mut self,
        plan: crate::ReplayPlan,
        id: u64,
    ) -> Result<crate::ApprovedReplay, AppError> {
        let draft = self.draft.as_ref().ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        let current = crate::ReplayRevision {
            draft: draft.session_id,
            content_revision: self.snapshot.content_revision,
        };
        self.check_edit(current.draft, current.content_revision)?;
        if id != self.last_replay_plan {
            return Err(AppError::STALE);
        }
        let approved = plan
            .approve(id, current)
            .map_err(|error| error.as_app_error())?;
        self.replaying = true;
        self.snapshot.revision += 1;
        Ok(approved)
    }

    pub(crate) fn finish_replay(&mut self) {
        self.replaying = false;
        self.snapshot.revision += 1;
    }

    pub(crate) fn begin_export(
        &mut self,
        request: &crate::ExportRequest,
    ) -> Result<crate::ExportSnapshot, AppError> {
        let workflow = self.check_export(request)?;
        let mut image_bytes = 0;
        let steps = workflow
            .steps
            .iter()
            .map(|step| {
                let image = match step.capture.as_ref() {
                    Some(CaptureState::Captured {
                        image_id, asset, ..
                    }) => {
                        let image = self.images.get(image_id).ok_or(AppError::EXPORT_FAILED)?;
                        image_bytes += image.asset.rgba.len();
                        if !image.asset.valid()
                            || image.asset.metadata != *asset
                            || image_bytes > MAX_DRAFT_IMAGE_BYTES
                        {
                            return Err(AppError::EXPORT_FAILED);
                        }
                        Some(image.asset.clone())
                    }
                    _ => None,
                };
                Ok(crate::ExportStep {
                    instruction: step.instruction.clone(),
                    image,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let snapshot = crate::ExportSnapshot {
            title: workflow.title.clone(),
            description: workflow.description.clone(),
            steps,
        };
        self.exporting = true;
        Ok(snapshot)
    }

    pub(crate) fn finish_export(&mut self) {
        self.exporting = false;
    }

    pub(crate) fn edit_workflow(
        &mut self,
        command: crate::WorkflowCommand,
    ) -> Result<(), AppError> {
        self.check_edit(command.session_id, command.content_revision)?;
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
            self.saved_pixels_changed |= self.stored.is_some();
        }
        self.snapshot.content_revision += 1;
        // Invalidate any draft replacement approval based on the pre-edit Idle revision.
        self.snapshot.revision += 1;
        Ok(())
    }

    fn redaction_image(
        &self,
        command: &RedactionCommand,
    ) -> Result<(&RetainedImage, u32, u32), AppError> {
        self.check_edit(command.session_id, command.content_revision)?;
        if !command.confirmed || command.image_id.len() > 48 {
            return Err(AppError::INVALID_REDACTION);
        }
        let step = self
            .draft
            .as_ref()
            .and_then(|draft| draft.workflow.as_ref())
            .ok_or(AppError::WORKFLOW_UNAVAILABLE)?
            .steps
            .iter()
            .find(|step| step.id == command.step_id);
        let Some(CaptureState::Captured {
            image_id,
            width,
            height,
            ..
        }) = step.and_then(|step| step.capture.as_ref())
        else {
            return Err(AppError::PREVIEW_UNAVAILABLE);
        };
        if image_id != &command.image_id {
            return Err(AppError::PREVIEW_UNAVAILABLE);
        }
        let image = self
            .images
            .get(image_id)
            .ok_or(AppError::PREVIEW_UNAVAILABLE)?;
        Ok((image, *width, *height))
    }

    pub(crate) fn prepare_redaction(
        &self,
        command: &RedactionCommand,
    ) -> Result<PreparedRedaction, AppError> {
        let (image, width, height) = self.redaction_image(command)?;
        PreparedRedaction::new(&command.selection, &image.asset, width, height)
    }

    pub(crate) fn commit_redaction(
        &mut self,
        command: &RedactionCommand,
        prepared: PreparedRedaction,
        preview: Vec<u8>,
    ) -> Result<(), AppError> {
        let (original, width, height) = self.redaction_image(command)?;
        let preview_bytes = self.preview_bytes - original.preview.len() + preview.len();
        let total_image_bytes = self.total_image_bytes - original.preview.len() + preview.len();
        if preview.is_empty()
            || preview.len() > MAX_IMAGE_BYTES
            || preview_bytes > MAX_PREVIEW_BYTES
            || total_image_bytes > MAX_DRAFT_IMAGE_BYTES
            || prepared.asset.metadata != original.asset.metadata
            || !prepared.asset.valid()
        {
            return Err(AppError::REDACTION_FAILED);
        }
        let image_id = format!(
            "{}-r{}",
            command.session_id.0,
            self.snapshot.content_revision + 1
        );
        let replacement = CaptureState::Captured {
            image_id: image_id.clone(),
            width,
            height,
            asset: prepared.asset.metadata,
        };
        let draft = self.draft.as_mut().ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        let step = draft
            .workflow
            .as_mut()
            .and_then(|workflow| {
                workflow
                    .steps
                    .iter_mut()
                    .find(|step| step.id == command.step_id)
            })
            .ok_or(AppError::PREVIEW_UNAVAILABLE)?;
        let mut image = self
            .images
            .remove(&command.image_id)
            .ok_or(AppError::PREVIEW_UNAVAILABLE)?;
        image.asset.rgba.copy_from_slice(&prepared.asset.rgba);
        self.saved_pixels_changed |= self.stored.is_some();
        image.preview = preview.into();
        step.capture = Some(replacement.clone());
        for action in &mut draft.actions {
            if matches!(&action.capture, Some(CaptureState::Captured { image_id, .. }) if image_id == &command.image_id)
            {
                action.capture = Some(replacement);
                break;
            }
        }
        self.images.insert(image_id, image);
        self.preview_bytes = preview_bytes;
        self.total_image_bytes = total_image_bytes;
        self.snapshot.content_revision += 1;
        self.snapshot.revision += 1;
        Ok(())
    }

    pub(crate) fn reserve(
        &mut self,
        revision: u64,
        replace_draft: bool,
    ) -> Result<SessionId, AppError> {
        if self.persisting || self.closing {
            return Err(AppError::STORE_BUSY);
        }
        if self.exporting {
            return Err(AppError::EXPORT_BUSY);
        }
        if self.replaying || self.snapshot.state != SessionState::Idle {
            return Err(AppError::BUSY);
        }
        if self.snapshot.revision != revision {
            return Err(AppError::STALE);
        }
        if self.persistence_status().dirty && !replace_draft {
            return Err(AppError::REPLACE_REQUIRED);
        }
        self.snapshot.error = None;
        self.snapshot.startup_failed = false;
        self.transition(SessionState::Starting);
        let id = self.runtime_session(self.snapshot.revision);
        self.snapshot.session_id = Some(id);
        self.snapshot.action_count = 0;
        Ok(id)
    }

    pub(crate) fn activate(&mut self, id: SessionId) {
        self.images.clear();
        self.stored = None;
        self.saved_pixels_changed = false;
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
            self.snapshot.startup_failed = self.snapshot.session_id.is_some()
                && self.draft.as_ref().map(|draft| draft.session_id) != self.snapshot.session_id;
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

    #[test]
    fn replay_reservation_checks_revision_and_excludes_edits_recording_and_storage() {
        let mut coordinator = SessionCoordinator::default();
        let session = coordinator.reserve(0, false).unwrap();
        coordinator.activate(session);
        let now = Instant::now();
        coordinator
            .record(
                session,
                now,
                InputSample {
                    action: crate::Action::Shortcut {
                        key: crate::Shortcut::F8,
                    },
                    observed_at: now,
                    target_matches: true,
                },
            )
            .unwrap();
        coordinator.finish();

        let revision = crate::ReplayRevision {
            draft: session,
            content_revision: coordinator.snapshot().content_revision,
        };
        let target = crate::TargetId("fixture".into());
        let old = coordinator
            .prepare_replay_plan(revision, target.clone())
            .unwrap();
        let current = coordinator.prepare_replay_plan(revision, target).unwrap();
        let old_id = old.id();
        let current_id = current.id();
        assert!(matches!(
            coordinator.reserve_replay(old, old_id),
            Err(AppError::STALE)
        ));
        coordinator.reserve_replay(current, current_id).unwrap();
        assert!(matches!(
            coordinator.check_edit(session, revision.content_revision),
            Err(AppError::BUSY)
        ));
        assert!(matches!(
            coordinator.reserve(coordinator.snapshot().revision, true),
            Err(AppError::BUSY)
        ));
        assert!(coordinator.persistence_status().busy);
        coordinator.finish_replay();
        assert!(
            coordinator
                .check_edit(session, revision.content_revision)
                .is_ok()
        );
    }
}
