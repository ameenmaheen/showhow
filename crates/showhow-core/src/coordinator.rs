use crate::{
    AppError, InputSample, RecordedAction, RecordingDraft, RecordingOutcome, SessionCommand,
    SessionId, SessionSnapshot, SessionState,
};
use std::time::Instant;

pub const MAX_ACTIONS: usize = 1000;

pub struct SessionCoordinator {
    snapshot: SessionSnapshot,
    draft: Option<RecordingDraft>,
}

impl Default for SessionCoordinator {
    fn default() -> Self {
        Self {
            snapshot: SessionSnapshot {
                state: SessionState::Idle,
                revision: 0,
                session_id: None,
                action_count: 0,
                error: None,
            },
            draft: None,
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
            .is_some_and(|draft| !draft.actions.is_empty())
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
        self.draft = Some(RecordingDraft {
            session_id: id,
            actions: Vec::new(),
            outcome: None,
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
        });
        self.snapshot.action_count = draft.actions.len();
        Ok(true)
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
            draft.outcome.get_or_insert(RecordingOutcome::Complete);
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
