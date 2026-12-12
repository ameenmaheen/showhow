import assert from 'node:assert/strict';
import test from 'node:test';
import { canApproveReplayPlan, currentReplayApproval } from '../src/features/replay/replayPolicy.ts';

test('a blocked or consumed plan cannot be approved in the preview', () => {
  const plan = { id: 1, steps: [{ operation: { kind: 'f8' } }] };
  assert.equal(canApproveReplayPlan(plan, undefined, true), true);
  assert.equal(canApproveReplayPlan(plan, { planId: 1 }, true), false);
  assert.equal(canApproveReplayPlan(plan, undefined, false), false);
  assert.equal(canApproveReplayPlan({ ...plan, steps: [{ operation: { kind: 'blocked' } }] }, undefined, true), false);
});

test('only a connected current waiting snapshot can offer step approval', () => {
  const approval = { planId: 3, stepId: 42, version: 2 };
  const status = { planId: 3, phase: 'waiting', approval };
  assert.equal(currentReplayApproval(status, false), approval);
  assert.equal(currentReplayApproval(status, true), null);
  assert.equal(currentReplayApproval({ ...status, phase: 'paused' }, false), null);
  assert.equal(currentReplayApproval({ ...status, planId: 2 }, false), null);
});
