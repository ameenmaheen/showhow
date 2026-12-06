use crate::{Action, AppError, CaptureState, RecordedAction, SessionId, coordinator::MAX_ACTIONS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const DEFAULT_TITLE: &str = "Untitled workflow";
const MAX_TITLE: usize = 160;
const MAX_TEXT: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(transparent)]
pub struct StepId(pub(crate) u64);

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum StepSource {
    Recorded { sequence: usize, action: Action },
    Manual,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStep {
    pub id: StepId,
    pub instruction: String,
    pub source: StepSource,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture: Option<CaptureState>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowDraft {
    pub title: String,
    pub description: String,
    pub steps: Vec<WorkflowStep>,
    #[serde(skip)]
    pub(crate) next_step_id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowCommand {
    pub session_id: SessionId,
    pub content_revision: u64,
    pub edit: WorkflowEdit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveDirection {
    Up,
    Down,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WorkflowEdit {
    SaveText {
        title: Option<String>,
        description: Option<String>,
        instructions: Vec<InstructionEdit>,
        manual_instruction: Option<String>,
    },
    SetDetails {
        title: String,
        description: String,
    },
    SetInstruction {
        step_id: StepId,
        instruction: String,
    },
    AddManual {
        instruction: String,
    },
    Move {
        step_id: StepId,
        direction: MoveDirection,
    },
    Delete {
        step_id: StepId,
    },
    RemoveScreenshot {
        step_id: StepId,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstructionEdit {
    pub(crate) step_id: StepId,
    pub(crate) instruction: String,
}

impl WorkflowDraft {
    pub(crate) fn from_recording(actions: &[RecordedAction]) -> Self {
        Self {
            title: DEFAULT_TITLE.into(),
            description: String::new(),
            steps: actions
                .iter()
                .map(|action| WorkflowStep {
                    id: StepId(action.sequence as u64),
                    instruction: action.instruction.clone(),
                    source: StepSource::Recorded {
                        sequence: action.sequence,
                        action: action.action,
                    },
                    capture: action.capture.clone(),
                })
                .collect(),
            next_step_id: actions.len() as u64 + 1,
        }
    }

    pub(crate) fn has_content(&self) -> bool {
        !self.steps.is_empty() || self.title != DEFAULT_TITLE || !self.description.is_empty()
    }

    pub(crate) fn apply(&mut self, edit: WorkflowEdit) -> Result<Option<String>, AppError> {
        match edit {
            WorkflowEdit::SaveText {
                title,
                description,
                instructions,
                manual_instruction,
            } => {
                self.save_text(title, description, instructions, manual_instruction)?;
            }
            WorkflowEdit::SetDetails { title, description } => {
                let title = checked_text(title, MAX_TITLE, false)?;
                let description = checked_text(description, MAX_TEXT, true)?;
                self.title = title;
                self.description = description;
            }
            WorkflowEdit::SetInstruction {
                step_id,
                instruction,
            } => {
                let index = self.index(step_id)?;
                self.steps[index].instruction = checked_text(instruction, MAX_TEXT, false)?;
            }
            WorkflowEdit::AddManual { instruction } => {
                if self.steps.len() == MAX_ACTIONS || self.next_step_id >= crate::MAX_WIRE_ID - 1 {
                    return Err(AppError::STEP_LIMIT);
                }
                let instruction = checked_text(instruction, MAX_TEXT, false)?;
                self.steps.push(WorkflowStep {
                    id: StepId(self.next_step_id),
                    instruction,
                    source: StepSource::Manual,
                    capture: None,
                });
                self.next_step_id += 1;
            }
            WorkflowEdit::Move { step_id, direction } => {
                let index = self.index(step_id)?;
                let other = match direction {
                    MoveDirection::Up => index.checked_sub(1),
                    MoveDirection::Down => (index + 1 < self.steps.len()).then_some(index + 1),
                }
                .ok_or(AppError::INVALID_EDIT)?;
                self.steps.swap(index, other);
            }
            WorkflowEdit::Delete { step_id } => {
                let index = self.index(step_id)?;
                return Ok(image_id(self.steps.remove(index).capture));
            }
            WorkflowEdit::RemoveScreenshot { step_id } => {
                let index = self.index(step_id)?;
                let capture = &mut self.steps[index].capture;
                if !matches!(capture, Some(CaptureState::Captured { .. })) {
                    return Err(AppError::INVALID_EDIT);
                }
                return Ok(image_id(capture.replace(CaptureState::Removed)));
            }
        }
        Ok(None)
    }

    fn save_text(
        &mut self,
        title: Option<String>,
        description: Option<String>,
        instructions: Vec<InstructionEdit>,
        manual_instruction: Option<String>,
    ) -> Result<(), AppError> {
        if instructions.len() > self.steps.len()
            || (title.is_none()
                && description.is_none()
                && instructions.is_empty()
                && manual_instruction.is_none())
        {
            return Err(AppError::INVALID_EDIT);
        }
        if manual_instruction.is_some()
            && (self.steps.len() == MAX_ACTIONS || self.next_step_id >= crate::MAX_WIRE_ID - 1)
        {
            return Err(AppError::STEP_LIMIT);
        }
        let manual = manual_instruction
            .map(|value| checked_text(value, MAX_TEXT, false))
            .transpose()?;
        let title = title
            .map(|value| checked_text(value, MAX_TITLE, false))
            .transpose()?;
        let description = description
            .map(|value| checked_text(value, MAX_TEXT, true))
            .transpose()?;
        let mut seen = BTreeSet::new();
        let updates = instructions
            .into_iter()
            .map(|edit| {
                if !seen.insert(edit.step_id) {
                    return Err(AppError::INVALID_EDIT);
                }
                Ok((
                    self.index(edit.step_id)?,
                    checked_text(edit.instruction, MAX_TEXT, false)?,
                ))
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        if let Some(title) = title {
            self.title = title;
        }
        if let Some(description) = description {
            self.description = description;
        }
        for (index, instruction) in updates {
            self.steps[index].instruction = instruction;
        }
        if let Some(instruction) = manual {
            self.steps.push(WorkflowStep {
                id: StepId(self.next_step_id),
                instruction,
                source: StepSource::Manual,
                capture: None,
            });
            self.next_step_id += 1;
        }
        Ok(())
    }

    fn index(&self, step_id: StepId) -> Result<usize, AppError> {
        self.steps
            .iter()
            .position(|step| step.id == step_id)
            .ok_or(AppError::INVALID_EDIT)
    }
}

fn image_id(capture: Option<CaptureState>) -> Option<String> {
    if let Some(CaptureState::Captured { image_id, .. }) = capture {
        Some(image_id)
    } else {
        None
    }
}

pub(crate) fn valid_text(value: &str, max: usize, allow_empty: bool) -> bool {
    value.len() <= 4 * max
        && value.trim().chars().count() <= max
        && (allow_empty || !value.trim().is_empty())
}

fn checked_text(value: String, max: usize, allow_empty: bool) -> Result<String, AppError> {
    if !valid_text(&value, max, allow_empty) {
        return Err(AppError::INVALID_EDIT);
    }
    Ok(value.trim().to_owned())
}
