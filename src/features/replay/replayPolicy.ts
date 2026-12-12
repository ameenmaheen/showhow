import type { ReplayPlan, ReplayStatus } from './Replay';

export function canApproveReplayPlan(plan: ReplayPlan, status: ReplayStatus | undefined, ready: boolean) {
  return ready && status?.planId !== plan.id &&
    plan.steps.length > 0 && plan.steps.every((step) => step.operation.kind !== 'blocked');
}

export function currentReplayApproval(status: ReplayStatus | undefined, disconnected: boolean) {
  if (disconnected || status?.phase !== 'waiting' || status.approval?.planId !== status.planId) return null;
  return status.approval;
}

export function currentReplayConfirmation(status: ReplayStatus | undefined, disconnected: boolean) {
  const token = status?.confirmation;
  if (disconnected || !status?.external || status.phase !== 'awaitingOutcome' || !token ||
    token.planId !== status.planId || token.stepId !== status.step?.id) return null;
  return token;
}
