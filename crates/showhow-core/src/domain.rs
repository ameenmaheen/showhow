use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct TargetId(pub String);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingTarget {
    pub id: TargetId,
    pub display_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct SessionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Idle,
    Starting,
    Recording,
    Paused,
    Stopping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub state: SessionState,
    pub revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    #[serde(skip_serializing_if = "is_zero")]
    pub action_count: usize,
    #[serde(skip_serializing_if = "is_zero_revision")]
    pub content_revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<crate::AppError>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub startup_failed: bool,
}

fn is_zero_revision(value: &u64) -> bool {
    *value == 0
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionCommand {
    pub session_id: SessionId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MouseButton {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shortcut {
    F8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoordinateSpace {
    TargetClientPixels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetPoint {
    pub space: CoordinateSpace,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Click {
        button: MouseButton,
        point: TargetPoint,
    },
    Scroll {
        axis: ScrollAxis,
        delta: i16,
        point: TargetPoint,
    },
    Shortcut {
        key: Shortcut,
    },
}

impl Action {
    pub(crate) fn instruction(self) -> &'static str {
        match self {
            Self::Click {
                button: MouseButton::Left,
                ..
            } => "Left-click the target.",
            Self::Click {
                button: MouseButton::Right,
                ..
            } => "Right-click the target.",
            Self::Scroll {
                axis: ScrollAxis::Vertical,
                delta,
                ..
            } if delta > 0 => "Scroll up.",
            Self::Scroll {
                axis: ScrollAxis::Vertical,
                ..
            } => "Scroll down.",
            Self::Scroll {
                axis: ScrollAxis::Horizontal,
                delta,
                ..
            } if delta > 0 => "Scroll right.",
            Self::Scroll {
                axis: ScrollAxis::Horizontal,
                ..
            } => "Scroll left.",
            Self::Shortcut { key: Shortcut::F8 } => "Press F8.",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedAction {
    pub session_id: SessionId,
    pub sequence: usize,
    pub elapsed_ms: u64,
    pub action: Action,
    pub instruction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture: Option<crate::CaptureState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum RecordingOutcome {
    Complete,
    Incomplete { error: crate::AppError },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingDraft {
    pub session_id: SessionId,
    pub actions: Vec<RecordedAction>,
    pub outcome: Option<RecordingOutcome>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workflow: Option<crate::WorkflowDraft>,
}

impl RecordingDraft {
    pub fn requires_replacement(&self) -> bool {
        !self.actions.is_empty()
            || self
                .workflow
                .as_ref()
                .is_some_and(crate::WorkflowDraft::has_content)
    }
}
