use super::*;
use crate::{
    EncodedPreview, MAX_WIRE_ID, PersistenceStatus, StoredSource, StoredStep, StoredVersion,
    WorkflowData, WorkflowDraft,
    workflow::{StepId, StepSource, WorkflowStep},
};

pub(crate) struct StagedSave {
    pub previous: Option<StoredVersion>,
    pub data: WorkflowData<ScreenshotAsset>,
    pub workflow: Option<WorkflowDraft>,
}

impl SessionCoordinator {
    pub fn persistence_status(&self) -> PersistenceStatus {
        let complete = self
            .draft
            .as_ref()
            .is_some_and(|draft| draft.workflow.is_some());
        let has_work = complete
            || self
                .draft
                .as_ref()
                .is_some_and(|draft| !draft.actions.is_empty());
        let busy = self.persisting || self.exporting || self.closing || self.replaying;
        let idle = self.snapshot.state == SessionState::Idle;
        PersistenceStatus {
            state: self.snapshot.state,
            revision: self.snapshot.revision,
            content_revision: self.snapshot.content_revision,
            stored: self.stored.as_ref().map(|(stored, _)| stored.clone()),
            dirty: !idle
                || (has_work
                    && self
                        .stored
                        .as_ref()
                        .is_none_or(|(_, revision)| *revision != self.snapshot.content_revision)),
            busy,
            can_save: idle && complete && !busy,
            previous_pixels_may_be_sensitive: self.saved_pixels_changed,
        }
    }

    pub(crate) fn begin_persistence(
        &mut self,
        revision: u64,
        replacing: bool,
        discard: bool,
    ) -> Result<(), AppError> {
        let status = self.persistence_status();
        if status.busy || status.state != SessionState::Idle {
            return Err(AppError::STORE_BUSY);
        }
        if revision != status.revision {
            return Err(AppError::STALE);
        }
        if replacing && status.dirty && !discard {
            return Err(AppError::STORE_DIRTY);
        }
        self.persisting = true;
        Ok(())
    }

    pub(crate) fn end_persistence(&mut self) {
        self.persisting = false;
    }

    pub(crate) fn publish_deleted(&mut self, id: &crate::WorkflowId) {
        if self
            .stored
            .as_ref()
            .is_some_and(|(version, _)| &version.id == id)
        {
            self.stored = None;
            self.saved_pixels_changed = false;
            self.snapshot.revision += 1;
        }
    }

    pub(crate) fn prepare_close(&mut self, revision: u64, discard: bool) -> Result<(), AppError> {
        let status = self.persistence_status();
        if status.revision != revision {
            return Err(AppError::STALE);
        }
        if self.persisting || self.replaying {
            return Err(AppError::STORE_BUSY);
        }
        if status.dirty && !discard {
            return Err(AppError::STORE_DIRTY);
        }
        self.closing = true;
        Ok(())
    }

    pub(crate) fn release_close(&mut self) {
        self.closing = false;
    }

    pub(crate) fn save_snapshot(
        &self,
        content_revision: u64,
        edit: Option<crate::WorkflowEdit>,
        include_images: bool,
    ) -> Result<StagedSave, AppError> {
        if self.snapshot.content_revision != content_revision {
            return Err(AppError::STALE);
        }
        let workflow = self
            .draft
            .as_ref()
            .and_then(|draft| draft.workflow.as_ref())
            .ok_or(AppError::WORKFLOW_UNAVAILABLE)?;
        let mut pending = None;
        if let Some(edit) = edit {
            if !matches!(edit, crate::WorkflowEdit::SaveText { .. }) {
                return Err(AppError::INVALID_EDIT);
            }
            let mut edited = workflow.clone();
            edited.apply(edit)?;
            pending = Some(edited);
        }
        let workflow = pending.as_ref().unwrap_or(workflow);
        let mut bytes = 0;
        let steps = workflow
            .steps
            .iter()
            .map(|step| {
                let image = if include_images
                    && let Some(CaptureState::Captured {
                        image_id, asset, ..
                    }) = &step.capture
                {
                    let found = self.images.get(image_id).ok_or(AppError::STORE_INVALID)?;
                    bytes += found.asset.rgba.len();
                    if !found.asset.valid()
                        || found.asset.metadata != *asset
                        || bytes > MAX_DRAFT_IMAGE_BYTES
                    {
                        return Err(AppError::STORE_INVALID);
                    }
                    Some(found.asset.clone())
                } else {
                    None
                };
                let source = match step.source {
                    StepSource::Manual => StoredSource::Manual,
                    StepSource::Recorded { sequence, action } => {
                        StoredSource::Recorded { sequence, action }
                    }
                };
                Ok(StoredStep {
                    id: step.id.0,
                    instruction: step.instruction.clone(),
                    source,
                    image,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        let data = WorkflowData {
            title: workflow.title.clone(),
            description: workflow.description.clone(),
            next_step_id: workflow.next_step_id,
            steps,
        };
        data.validate()?;
        Ok(StagedSave {
            previous: self.stored.as_ref().map(|(stored, _)| stored.clone()),
            data,
            workflow: pending,
        })
    }

    pub(crate) fn publish_saved(&mut self, stored: StoredVersion, workflow: Option<WorkflowDraft>) {
        // A live persistence reservation prevents draft replacement throughout publication.
        if let Some(workflow) = workflow
            && let Some(draft) = &mut self.draft
        {
            draft.workflow = Some(workflow);
            self.snapshot.content_revision += 1;
        }
        self.mark_saved(stored);
    }

    fn mark_saved(&mut self, stored: StoredVersion) {
        self.stored = Some((stored, self.snapshot.content_revision));
        self.saved_pixels_changed = false;
        // Invalidate approval obtained for the previous dirty decision.
        self.snapshot.revision += 1;
    }

    pub(crate) fn restore_workflow(
        &mut self,
        stored: Option<StoredVersion>,
        data: WorkflowData<EncodedPreview>,
    ) -> Result<(), AppError> {
        data.validate()?;
        if stored
            .as_ref()
            .is_some_and(|stored| !(1..=MAX_WIRE_ID).contains(&stored.revision))
        {
            return Err(AppError::STORE_INVALID);
        }
        let session = self.runtime_session(self.snapshot.revision + 1);
        let mut images = BTreeMap::new();
        let mut preview_bytes = 0;
        let mut total_bytes = 0;
        let steps = data
            .steps
            .into_iter()
            .map(|step| {
                let capture = if let Some(preview) = step.image {
                    preview_bytes += preview.bytes.len();
                    total_bytes += preview.bytes.len() + preview.asset.rgba.len();
                    let asset = preview.asset.metadata;
                    if !preview.asset.valid()
                        || !(1..=asset.width.min(640)).contains(&preview.width)
                        || !(1..=asset.height.min(360)).contains(&preview.height)
                        || preview.bytes.is_empty()
                        || preview.bytes.len() > MAX_IMAGE_BYTES
                        || preview_bytes > MAX_PREVIEW_BYTES
                        || total_bytes > MAX_DRAFT_IMAGE_BYTES
                    {
                        return Err(AppError::STORE_INVALID);
                    }
                    let image_id = format!("{}-l{}", session.0, step.id);
                    images.insert(
                        image_id.clone(),
                        RetainedImage {
                            preview: preview.bytes.into(),
                            asset: preview.asset,
                        },
                    );
                    Some(CaptureState::Captured {
                        image_id,
                        width: preview.width,
                        height: preview.height,
                        asset,
                    })
                } else {
                    None
                };
                let source = match step.source {
                    StoredSource::Manual => StepSource::Manual,
                    StoredSource::Recorded { sequence, action } => {
                        StepSource::Recorded { sequence, action }
                    }
                };
                Ok(WorkflowStep {
                    id: StepId(step.id),
                    instruction: step.instruction,
                    source,
                    capture,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        self.images = images;
        self.preview_bytes = preview_bytes;
        self.total_image_bytes = total_bytes;
        self.snapshot.content_revision += 1;
        self.snapshot.error = None;
        self.snapshot.startup_failed = false;
        self.draft = Some(RecordingDraft {
            session_id: session,
            actions: Vec::new(),
            outcome: Some(RecordingOutcome::Complete),
            workflow: Some(WorkflowDraft {
                title: data.title,
                description: data.description,
                next_step_id: data.next_step_id,
                steps,
            }),
        });
        if let Some(stored) = stored {
            self.mark_saved(stored);
        } else {
            self.stored = None;
            self.saved_pixels_changed = false;
            self.snapshot.revision += 1;
        }
        Ok(())
    }
}
