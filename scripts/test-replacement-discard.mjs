import assert from 'node:assert/strict';
import test from 'node:test';
import { observeReplacement } from '../src/features/recording/replacementDiscard.ts';
import { changeText } from '../src/features/recording/workflowText.ts';

const attempt = { sessionId: 30, startingRevision: 8 };

test('failed startup retires discard and a later Open keeps new pending edits', () => {
  let pending = changeText(undefined, 11, 'title', 'Original', 'Unsaved original');
  let deferred = attempt;
  const review = (snapshot, draftId) => {
    const decision = observeReplacement(deferred, snapshot, draftId);
    if (decision !== 'wait') deferred = undefined;
    if (decision === 'activated') pending = undefined;
    return decision;
  };

  assert.equal(review({ state: 'idle', revision: 7 }, 11), 'wait');
  assert.equal(review({ state: 'starting', revision: 8, sessionId: 30 }, 11), 'wait');
  assert.equal(review({ state: 'idle', revision: 10 }, 11), 'retired');
  assert.equal(pending.fields.get('title').value, 'Unsaved original');

  // Open succeeds and replaces the original after explicit approval.
  pending = changeText(undefined, 31, 'title', 'Loaded workflow', 'New pending edit');
  review({ state: 'idle', revision: 11 }, 31);
  review({ state: 'idle', revision: 12 }, 31);
  assert.equal(pending.sessionId, 31);
  assert.equal(pending.fields.get('title').value, 'New pending edit');
});

test('even if failure is missed, a different draft never proves activation', () => {
  assert.equal(observeReplacement(attempt, { state: 'idle', revision: 13 }, 31), 'retired');
  assert.equal(observeReplacement(attempt, { state: 'recording', revision: 14, sessionId: 32 }, 32), 'retired');
});

test('cancelled startup preserves edits and a matching draft proves activation', () => {
  assert.equal(observeReplacement(attempt, { state: 'stopping', revision: 9, sessionId: 30 }, 11), 'retired');
  assert.equal(observeReplacement(attempt, { state: 'recording', revision: 9, sessionId: 30 }, 30), 'activated');
  assert.equal(observeReplacement(attempt, { state: 'idle', revision: 12 }, 30), 'activated');
});
