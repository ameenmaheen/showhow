//! Server-owned replay plans and one-use approvals.
use crate::workflow::{StepId, StepSource, WorkflowDraft};
use crate::{Action, MouseButton, SessionId, Shortcut, TargetId, TargetPoint};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// Owned by the replay worker and its native monitor, independently of IPC.
#[derive(Default)]
pub struct ReplayIntervention {
    cancelled: AtomicU8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReplayMonitorEvent {
    UserStop = 1,
    Shutdown,
    MouseMoved,
    MouseButton,
    MouseWheel,
    Keyboard,
    ExternalSyntheticInput,
    /// Only an in-order event matching the outstanding native tag and shape.
    ExpectedReplayInput,
    TargetFocusChanged,
    TargetIdentityOrGeometryChanged,
    DisplayChanged,
    DesktopLocked,
    Suspend,
    MonitoringFailed,
    EmergencyStop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayMonitorPhase {
    /// Approval, focus restoration, a manual checkpoint, or pause.
    Interactive,
    Dispatching,
}

/// Bounded expectation for one tagged native down/up submission.
/// The adapter must use a fresh nonzero tag and scope this to its outstanding
/// operation. Input tags are correlation data, not an authentication boundary.
pub struct ReplayInputExpectation {
    tag: std::num::NonZeroUsize,
    events: [ReplayInputEdge; 2],
    next: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayInputEdge {
    PointerMoved { x: i32, y: i32 },
    LeftDown,
    LeftUp,
    F8Down,
    F8Up,
}

impl ReplayInputExpectation {
    pub fn new(tag: std::num::NonZeroUsize, input: ReplayInput) -> Self {
        use ReplayInputEdge::{F8Down, F8Up, LeftDown, LeftUp};
        let events = match input {
            ReplayInput::LeftClick(_) => [LeftDown, LeftUp],
            ReplayInput::F8 => [F8Down, F8Up],
        };
        Self {
            tag,
            events,
            next: 0,
        }
    }

    pub fn classify_injected(
        &mut self,
        tag: usize,
        edge: Option<ReplayInputEdge>,
    ) -> ReplayMonitorEvent {
        if tag == self.tag.get()
            && self
                .events
                .get(self.next)
                .copied()
                .zip(edge)
                .is_some_and(|(expected, observed)| expected == observed)
        {
            self.next += 1;
            ReplayMonitorEvent::ExpectedReplayInput
        } else {
            ReplayMonitorEvent::ExternalSyntheticInput
        }
    }
}

pub struct ReplayPointerExpectation {
    tag: std::num::NonZeroUsize,
    point: Option<(i32, i32)>,
}

impl ReplayPointerExpectation {
    pub fn new(tag: std::num::NonZeroUsize, x: i32, y: i32) -> Self {
        Self {
            tag,
            point: Some((x, y)),
        }
    }

    pub fn classify_injected(&mut self, tag: usize, x: i32, y: i32) -> ReplayMonitorEvent {
        if self.tag.get() == tag && self.point == Some((x, y)) {
            self.point = None;
            ReplayMonitorEvent::ExpectedReplayInput
        } else {
            ReplayMonitorEvent::ExternalSyntheticInput
        }
    }
}

impl ReplayIntervention {
    pub fn observe(&self, phase: ReplayMonitorPhase, event: ReplayMonitorEvent) {
        let cancel = match event {
            ReplayMonitorEvent::ExpectedReplayInput => false,
            ReplayMonitorEvent::MouseMoved
            | ReplayMonitorEvent::MouseButton
            | ReplayMonitorEvent::MouseWheel
            | ReplayMonitorEvent::Keyboard
            | ReplayMonitorEvent::ExternalSyntheticInput
            | ReplayMonitorEvent::TargetFocusChanged => phase == ReplayMonitorPhase::Dispatching,
            ReplayMonitorEvent::TargetIdentityOrGeometryChanged
            | ReplayMonitorEvent::DisplayChanged
            | ReplayMonitorEvent::DesktopLocked
            | ReplayMonitorEvent::Suspend
            | ReplayMonitorEvent::MonitoringFailed
            | ReplayMonitorEvent::EmergencyStop
            | ReplayMonitorEvent::UserStop
            | ReplayMonitorEvent::Shutdown => true,
        };
        if cancel {
            let _ = self.cancelled.compare_exchange(
                0,
                event as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        }
    }

    pub fn check(&self) -> Result<(), ReplayError> {
        let cause = self.cancelled.load(Ordering::Acquire);
        use ReplayMonitorEvent as Event;
        let reason = match cause {
            0 => return Ok(()),
            n if n == Event::EmergencyStop as u8 => "f10",
            n if n == Event::UserStop as u8 => "user_stop",
            n if n == Event::Shutdown as u8 => "shutdown",
            n if n == Event::DisplayChanged as u8 => "display_change",
            n if n == Event::TargetIdentityOrGeometryChanged as u8 => "geometry_change",
            n if n == Event::TargetFocusChanged as u8 => "focus_changed",
            n if n == Event::DesktopLocked as u8 => "desktop_locked",
            n if n == Event::Suspend as u8 => "suspend",
            n if n == Event::MonitoringFailed as u8 => "monitoring_failed",
            _ => "unexpected_input",
        };
        Err(ReplayError::Interrupted(reason))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ReplayOperation {
    LeftClick { point: TargetPoint },
    F8,
    Manual,
    Blocked { reason: ReplayBlock },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayBlock {
    RightClick,
    Scroll,
    InvalidPoint,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStep {
    pub id: StepId,
    pub instruction: String,
    pub operation: ReplayOperation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayRevision {
    pub draft: SessionId,
    pub content_revision: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPlan {
    id: u64,
    revision: ReplayRevision,
    target: TargetId,
    steps: Vec<ReplayStep>,
    external: bool,
}

impl ReplayPlan {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub(crate) fn new(
        id: u64,
        revision: ReplayRevision,
        target: TargetId,
        workflow: &WorkflowDraft,
    ) -> Self {
        let steps = workflow
            .steps
            .iter()
            .map(|step| ReplayStep {
                id: step.id,
                instruction: step.instruction.clone(),
                operation: match step.source {
                    StepSource::Manual => ReplayOperation::Manual,
                    StepSource::Recorded { action, .. } => match action {
                        Action::Click {
                            button: MouseButton::Right,
                            ..
                        } => ReplayOperation::Blocked {
                            reason: ReplayBlock::RightClick,
                        },
                        Action::Click { point, .. }
                            if (0..point.width).contains(&point.x)
                                && (0..point.height).contains(&point.y) =>
                        {
                            ReplayOperation::LeftClick { point }
                        }
                        Action::Click { .. } => ReplayOperation::Blocked {
                            reason: ReplayBlock::InvalidPoint,
                        },
                        Action::Scroll { .. } => ReplayOperation::Blocked {
                            reason: ReplayBlock::Scroll,
                        },
                        Action::Shortcut { key: Shortcut::F8 } => ReplayOperation::F8,
                    },
                },
            })
            .collect();
        Self {
            id,
            revision,
            target,
            steps,
            external: false,
        }
    }

    pub fn for_external_target(mut self) -> Self {
        self.external = true;
        for step in &mut self.steps {
            if matches!(step.operation, ReplayOperation::LeftClick { .. }) {
                step.operation = ReplayOperation::Manual;
                step.instruction = format!("Perform the click manually: {}", step.instruction);
            }
        }
        self
    }

    pub fn steps(&self) -> &[ReplayStep] {
        &self.steps
    }

    /// Consumes the plan. A runtime caller must obtain the current revision
    /// from the coordinator while reserving replay ownership.
    pub fn approve(self, id: u64, current: ReplayRevision) -> Result<ApprovedReplay, ReplayError> {
        if self.id != id || self.revision != current {
            return Err(ReplayError::Stale);
        }
        if self
            .steps
            .iter()
            .any(|step| matches!(step.operation, ReplayOperation::Blocked { .. }))
        {
            return Err(ReplayError::Unsupported);
        }
        Ok(ApprovedReplay {
            plan: self,
            next: 0,
            version: 0,
            state: ReplayState::Waiting,
            paused_outcome: false,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayError {
    Stale,
    Unsupported,
    InvalidState,
    Cancelled,
    Interrupted(&'static str),
    FocusTimeout,
    SessionTimeout,
    HeldInput,
    TargetChanged,
    UncertainDelivery,
    SubmissionRejected,
    SubmissionPartial,
    HookTimeout,
    ReceiverTimeout,
    ReceiverMismatch,
}

impl ReplayError {
    pub fn as_app_error(self) -> crate::AppError {
        let (code, message) = match self {
            Self::Stale => (
                "replay_stale",
                "This replay approval is stale. Review the workflow again.",
            ),
            Self::Unsupported => (
                "replay_unsupported",
                "The workflow contains a blocked replay action.",
            ),
            Self::InvalidState => (
                "replay_unavailable",
                "Replay is unavailable in the current state.",
            ),
            Self::Interrupted(reason) => (reason, "Replay stopped after a safety intervention."),
            Self::FocusTimeout => (
                "replay_focus_timeout",
                "Replay stopped while waiting for receiver focus and released input.",
            ),
            Self::SessionTimeout => ("replay_session_timeout", "The replay session expired."),
            Self::HeldInput => (
                "replay_held_input",
                "Replay stopped because a key or button was held during dispatch.",
            ),
            Self::Cancelled => (
                "replay_cancelled",
                "Replay stopped after cancellation or unexpected input.",
            ),
            Self::TargetChanged => (
                "replay_target",
                "Replay stopped because the target or display could not be verified.",
            ),
            Self::UncertainDelivery => (
                "replay_delivery",
                "Input delivery was uncertain. Replay stopped without retrying.",
            ),
            Self::SubmissionRejected => (
                "replay_submit_rejected",
                "Windows accepted none of the expected input. Replay stopped without retrying.",
            ),
            Self::SubmissionPartial => (
                "replay_submit_partial",
                "Windows accepted only part of the input. Replay attempted release-only cleanup and stopped.",
            ),
            Self::HookTimeout => (
                "replay_hook_timeout",
                "Windows accepted the submission but the input hook did not confirm every expected event before the deadline.",
            ),
            Self::ReceiverTimeout => (
                "replay_receiver_timeout",
                "The input hook saw the expected events but the controlled receiver did not confirm them before the deadline.",
            ),
            Self::ReceiverMismatch => (
                "replay_receiver_mismatch",
                "The controlled receiver observed an unexpected event. Replay stopped without retrying.",
            ),
        };
        crate::AppError::new(code, message)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayState {
    Waiting,
    AwaitingOutcome,
    Paused,
    Complete,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayApproval {
    pub plan_id: u64,
    pub step_id: StepId,
    pub version: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayInput {
    LeftClick(TargetPoint),
    F8,
}

/// Check target and cancellation immediately before submission. Report
/// success at the evidence threshold of the selected target. The external
/// adapter reports tagged hook observation, with confirmation owned by core.
pub trait ReplayDispatch {
    fn dispatch_once(
        &mut self,
        target: &TargetId,
        input: ReplayInput,
        intervention: &ReplayIntervention,
    ) -> Result<(), ReplayError>;
}

pub struct ApprovedReplay {
    plan: ReplayPlan,
    next: usize,
    version: u64,
    state: ReplayState,
    paused_outcome: bool,
}

impl ApprovedReplay {
    pub fn state(&self) -> ReplayState {
        self.state
    }

    pub fn is_manual(&self) -> bool {
        self.plan
            .steps
            .get(self.next)
            .is_some_and(|step| step.operation == ReplayOperation::Manual)
    }

    pub fn current_step(&self) -> Option<&ReplayStep> {
        self.plan.steps.get(self.next)
    }

    pub fn next_approval(&self) -> Option<ReplayApproval> {
        if self.state != ReplayState::Waiting {
            return None;
        }
        self.token()
    }

    pub fn outcome_confirmation(&self) -> Option<ReplayApproval> {
        (self.state == ReplayState::AwaitingOutcome)
            .then(|| self.token())
            .flatten()
    }

    fn token(&self) -> Option<ReplayApproval> {
        self.plan.steps.get(self.next).map(|step| ReplayApproval {
            plan_id: self.plan.id,
            step_id: step.id,
            version: self.version,
        })
    }

    pub fn pause(&mut self) -> Result<(), ReplayError> {
        if !matches!(
            self.state,
            ReplayState::Waiting | ReplayState::AwaitingOutcome
        ) {
            return Err(ReplayError::InvalidState);
        }
        self.version = self
            .version
            .checked_add(1)
            .ok_or(ReplayError::InvalidState)?;
        self.paused_outcome = self.state == ReplayState::AwaitingOutcome;
        self.state = ReplayState::Paused;
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), ReplayError> {
        if self.state != ReplayState::Paused {
            return Err(ReplayError::InvalidState);
        }
        self.state = if self.paused_outcome {
            ReplayState::AwaitingOutcome
        } else {
            ReplayState::Waiting
        };
        Ok(())
    }

    pub fn cancel(&mut self) {
        if matches!(
            self.state,
            ReplayState::Waiting | ReplayState::Paused | ReplayState::AwaitingOutcome
        ) {
            self.state = ReplayState::Stopped;
        }
    }

    pub fn approve_step(
        &mut self,
        approval: ReplayApproval,
        dispatch: &mut dyn ReplayDispatch,
        intervention: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        if self.next_approval() != Some(approval) {
            return Err(ReplayError::Stale);
        }
        let input = match self.plan.steps[self.next].operation {
            ReplayOperation::LeftClick { point } => Some(ReplayInput::LeftClick(point)),
            ReplayOperation::F8 => Some(ReplayInput::F8),
            ReplayOperation::Manual => None,
            ReplayOperation::Blocked { .. } => return Err(ReplayError::Unsupported),
        };
        // Retire the approval before attempting delivery. Any dispatch error
        // is terminal, even if the adapter cannot determine what was received.
        self.state = ReplayState::Stopped;
        intervention.check()?;
        if let Some(input) = input {
            if self.plan.external {
                self.version = self
                    .version
                    .checked_add(1)
                    .ok_or(ReplayError::InvalidState)?;
            }
            dispatch.dispatch_once(&self.plan.target, input, intervention)?;
            intervention.check()?;
            if self.plan.external {
                self.state = ReplayState::AwaitingOutcome;
                return Ok(());
            }
        }
        self.advance();
        Ok(())
    }

    pub fn confirm_outcome(
        &mut self,
        confirmation: ReplayApproval,
        intervention: &ReplayIntervention,
    ) -> Result<(), ReplayError> {
        if self.outcome_confirmation() != Some(confirmation) {
            return Err(ReplayError::Stale);
        }
        intervention.check()?;
        self.advance();
        Ok(())
    }

    fn advance(&mut self) {
        self.next += 1;
        self.state = if self.next == self.plan.steps.len() {
            ReplayState::Complete
        } else {
            ReplayState::Waiting
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_intervention_survives_shutdown_and_focus_restoration_is_allowed() {
        let latch = ReplayIntervention::default();
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::TargetFocusChanged,
        );
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::MouseButton,
        );
        assert_eq!(latch.check(), Ok(()));
        latch.observe(
            ReplayMonitorPhase::Dispatching,
            ReplayMonitorEvent::MouseButton,
        );
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::Shutdown,
        );
        assert_eq!(
            latch.check(),
            Err(ReplayError::Interrupted("unexpected_input"))
        );
    }
    use crate::workflow::WorkflowStep;

    const CURRENT: ReplayRevision = ReplayRevision {
        draft: SessionId(14),
        content_revision: 5,
    };

    fn plan(sources: &[StepSource]) -> ReplayPlan {
        let steps = sources
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, source)| WorkflowStep {
                id: StepId(index as u64 + 1),
                instruction: "Fixture instruction".into(),
                source,
                capture: None,
            })
            .collect();
        ReplayPlan::new(
            1,
            CURRENT,
            TargetId("fixture".into()),
            &WorkflowDraft {
                title: "Fixture".into(),
                description: String::new(),
                steps,
                next_step_id: 10,
            },
        )
    }

    const F8: StepSource = StepSource::Recorded {
        sequence: 1,
        action: Action::Shortcut { key: Shortcut::F8 },
    };

    #[derive(Default)]
    struct Receiver {
        calls: Vec<ReplayInput>,
        error: Option<ReplayError>,
    }

    impl ReplayDispatch for Receiver {
        fn dispatch_once(
            &mut self,
            target: &TargetId,
            input: ReplayInput,
            intervention: &ReplayIntervention,
        ) -> Result<(), ReplayError> {
            intervention.check()?;
            assert_eq!(target.0, "fixture");
            self.calls.push(input);
            self.error.map_or(Ok(()), Err)
        }
    }

    #[test]
    fn plan_approval_checks_revision_and_plan_id() {
        let changed = ReplayRevision {
            content_revision: 6,
            ..CURRENT
        };
        assert!(matches!(
            plan(&[F8]).approve(1, changed),
            Err(ReplayError::Stale)
        ));
        assert!(matches!(
            plan(&[F8]).approve(2, CURRENT),
            Err(ReplayError::Stale)
        ));
    }

    #[test]
    fn manual_checkpoint_dispatches_nothing_and_approval_is_single_use() {
        let mut approved = plan(&[StepSource::Manual, F8]).approve(1, CURRENT).unwrap();
        let mut receiver = Receiver::default();
        let manual = approved.next_approval().unwrap();
        approved
            .approve_step(manual, &mut receiver, &ReplayIntervention::default())
            .unwrap();
        assert!(receiver.calls.is_empty());
        assert_eq!(
            approved.approve_step(manual, &mut receiver, &ReplayIntervention::default()),
            Err(ReplayError::Stale)
        );
        approved
            .approve_step(
                approved.next_approval().unwrap(),
                &mut receiver,
                &ReplayIntervention::default(),
            )
            .unwrap();
        assert_eq!(receiver.calls, [ReplayInput::F8]);
        assert_eq!(approved.state(), ReplayState::Complete);
    }

    #[test]
    fn external_click_is_manual_and_observed_f8_requires_a_fresh_confirmation() {
        let click = StepSource::Recorded {
            sequence: 2,
            action: Action::Click {
                button: MouseButton::Left,
                point: TargetPoint {
                    space: crate::CoordinateSpace::TargetClientPixels,
                    x: 1,
                    y: 1,
                    width: 10,
                    height: 10,
                },
            },
        };
        let mut approved = plan(&[click, F8])
            .for_external_target()
            .approve(1, CURRENT)
            .unwrap();
        let latch = ReplayIntervention::default();
        let mut receiver = Receiver::default();
        assert!(approved.is_manual());
        approved
            .approve_step(approved.next_approval().unwrap(), &mut receiver, &latch)
            .unwrap();
        assert!(receiver.calls.is_empty());
        let token = approved.next_approval().unwrap();
        approved.approve_step(token, &mut receiver, &latch).unwrap();
        assert_eq!(receiver.calls, [ReplayInput::F8]);
        assert_eq!(approved.state(), ReplayState::AwaitingOutcome);
        assert!(approved.next_approval().is_none());
        assert_eq!(
            approved.confirm_outcome(token, &latch),
            Err(ReplayError::Stale)
        );
        let confirmation = approved.outcome_confirmation().unwrap();
        approved.pause().unwrap();
        approved.resume().unwrap();
        assert_eq!(
            approved.confirm_outcome(confirmation, &latch),
            Err(ReplayError::Stale)
        );
        let fresh = approved.outcome_confirmation().unwrap();
        approved.confirm_outcome(fresh, &latch).unwrap();
        assert_eq!(approved.state(), ReplayState::Complete);
        assert_eq!(
            approved.confirm_outcome(fresh, &latch),
            Err(ReplayError::Stale)
        );
    }

    #[test]
    fn external_delivery_failure_or_cancellation_cannot_be_confirmed_as_success() {
        let mut approved = plan(&[F8])
            .for_external_target()
            .approve(1, CURRENT)
            .unwrap();
        let latch = ReplayIntervention::default();
        let mut receiver = Receiver {
            error: Some(ReplayError::HookTimeout),
            ..Receiver::default()
        };
        assert_eq!(
            approved.approve_step(approved.next_approval().unwrap(), &mut receiver, &latch),
            Err(ReplayError::HookTimeout)
        );
        assert!(approved.outcome_confirmation().is_none());
        assert!(approved.next_approval().is_none());
        let mut approved = plan(&[F8])
            .for_external_target()
            .approve(1, CURRENT)
            .unwrap();
        receiver.error = None;
        approved
            .approve_step(approved.next_approval().unwrap(), &mut receiver, &latch)
            .unwrap();
        latch.observe(
            ReplayMonitorPhase::Interactive,
            ReplayMonitorEvent::EmergencyStop,
        );
        assert_eq!(
            approved.confirm_outcome(approved.outcome_confirmation().unwrap(), &latch),
            Err(ReplayError::Interrupted("f10"))
        );
    }

    #[test]
    fn unsupported_step_blocks_the_plan() {
        let point = TargetPoint {
            space: crate::CoordinateSpace::TargetClientPixels,
            x: 1,
            y: 1,
            width: 10,
            height: 10,
        };
        let proposed = plan(&[
            F8,
            StepSource::Recorded {
                sequence: 2,
                action: Action::Click {
                    button: MouseButton::Right,
                    point,
                },
            },
        ]);
        assert!(matches!(
            proposed.steps()[1].operation,
            ReplayOperation::Blocked {
                reason: ReplayBlock::RightClick
            }
        ));
        assert!(matches!(
            proposed.approve(1, CURRENT),
            Err(ReplayError::Unsupported)
        ));
    }

    #[test]
    fn pause_retires_approval_and_cancellation_dispatches_nothing() {
        let mut approved = plan(&[F8]).approve(1, CURRENT).unwrap();
        let mut receiver = Receiver::default();
        let before_pause = approved.next_approval().unwrap();
        approved.pause().unwrap();
        approved.resume().unwrap();
        assert_eq!(
            approved.approve_step(before_pause, &mut receiver, &ReplayIntervention::default()),
            Err(ReplayError::Stale)
        );
        let current = approved.next_approval().unwrap();
        approved.cancel();
        assert_eq!(
            approved.approve_step(current, &mut receiver, &ReplayIntervention::default()),
            Err(ReplayError::Stale)
        );
        assert!(receiver.calls.is_empty());
    }

    #[test]
    fn adapter_error_stops_without_retry() {
        for error in [
            ReplayError::TargetChanged,
            ReplayError::UncertainDelivery,
            ReplayError::Cancelled,
        ] {
            let mut approved = plan(&[F8, F8]).approve(1, CURRENT).unwrap();
            let mut receiver = Receiver {
                error: Some(error),
                ..Receiver::default()
            };
            let step = approved.next_approval().unwrap();
            assert_eq!(
                approved.approve_step(step, &mut receiver, &ReplayIntervention::default()),
                Err(error)
            );
            assert_eq!(approved.state(), ReplayState::Stopped);
            assert_eq!(
                approved.approve_step(step, &mut receiver, &ReplayIntervention::default()),
                Err(ReplayError::Stale)
            );
            assert_eq!(receiver.calls.len(), 1);
        }
    }

    #[test]
    fn expected_tagged_edges_do_not_cancel_and_other_injected_events_do() {
        use ReplayInputEdge::{F8Down, F8Up, LeftDown};
        use ReplayMonitorEvent::{ExpectedReplayInput, ExternalSyntheticInput};
        let tag = std::num::NonZeroUsize::new(17).unwrap();
        let mut expected = ReplayInputExpectation::new(tag, ReplayInput::F8);
        assert_eq!(
            expected.classify_injected(18, Some(F8Down)),
            ExternalSyntheticInput
        );
        assert_eq!(
            expected.classify_injected(17, Some(F8Up)),
            ExternalSyntheticInput
        );
        assert_eq!(
            expected.classify_injected(17, Some(LeftDown)),
            ExternalSyntheticInput
        );
        assert_eq!(expected.classify_injected(17, None), ExternalSyntheticInput);

        let latch = ReplayIntervention::default();
        for edge in [F8Down, F8Up] {
            let observed = expected.classify_injected(17, Some(edge));
            assert_eq!(observed, ExpectedReplayInput);
            latch.observe(ReplayMonitorPhase::Dispatching, observed);
        }
        assert_eq!(latch.check(), Ok(()));
        latch.observe(
            ReplayMonitorPhase::Dispatching,
            expected.classify_injected(17, Some(F8Down)),
        );
        assert!(matches!(latch.check(), Err(ReplayError::Interrupted(_))));
    }

    #[test]
    fn interaction_is_allowed_only_outside_dispatch_and_cancellation_latches() {
        use ReplayMonitorEvent::*;
        use ReplayMonitorPhase::*;
        for event in [
            MouseMoved,
            MouseButton,
            MouseWheel,
            Keyboard,
            ExternalSyntheticInput,
            TargetFocusChanged,
        ] {
            let latch = ReplayIntervention::default();
            latch.observe(Interactive, event);
            assert_eq!(latch.check(), Ok(()));
            latch.observe(Dispatching, event);
            latch.observe(Interactive, ExpectedReplayInput);
            assert!(matches!(latch.check(), Err(ReplayError::Interrupted(_))));
        }
        for phase in [Interactive, Dispatching] {
            for event in [
                TargetIdentityOrGeometryChanged,
                DisplayChanged,
                DesktopLocked,
                Suspend,
                MonitoringFailed,
                EmergencyStop,
            ] {
                let latch = ReplayIntervention::default();
                latch.observe(phase, event);
                assert!(matches!(latch.check(), Err(ReplayError::Interrupted(_))));
            }
        }
    }

    #[test]
    fn intervention_before_or_during_dispatch_stops_without_advancing() {
        struct InterruptingReceiver(usize);
        impl ReplayDispatch for InterruptingReceiver {
            fn dispatch_once(
                &mut self,
                _: &TargetId,
                _: ReplayInput,
                latch: &ReplayIntervention,
            ) -> Result<(), ReplayError> {
                latch.check()?;
                self.0 += 1;
                latch.observe(
                    ReplayMonitorPhase::Dispatching,
                    ReplayMonitorEvent::MouseMoved,
                );
                Ok(())
            }
        }
        for already_cancelled in [false, true] {
            let mut approved = plan(&[F8, F8]).approve(1, CURRENT).unwrap();
            let latch = ReplayIntervention::default();
            let mut receiver = InterruptingReceiver(0);
            if already_cancelled {
                latch.observe(
                    ReplayMonitorPhase::Interactive,
                    ReplayMonitorEvent::EmergencyStop,
                );
            }
            assert!(matches!(
                approved.approve_step(approved.next_approval().unwrap(), &mut receiver, &latch),
                Err(ReplayError::Interrupted(_))
            ));
            assert_eq!(receiver.0, usize::from(!already_cancelled));
            assert_eq!(approved.state(), ReplayState::Stopped);
            assert!(approved.next_approval().is_none());
            assert_eq!(approved.resume(), Err(ReplayError::InvalidState));
        }
    }
}
