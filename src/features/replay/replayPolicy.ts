import type { ReplayPlan, ReplayStatus } from './Replay';

export function canApproveReplayPlan(plan: ReplayPlan, status: ReplayStatus | undefined, ready: boolean) {
  return ready && status?.planId !== plan.id &&
    plan.steps.length > 0 && plan.steps.every((step) => step.operation.kind !== 'blocked');
}

export function currentReplayApproval(status: ReplayStatus | undefined, disconnected: boolean) {
  if (disconnected || status?.phase !== 'waiting' || status.approval?.planId !== status.planId) return null;
  return status.approval;
}
