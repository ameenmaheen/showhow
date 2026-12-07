import assert from 'node:assert/strict';
import test from 'node:test';
import { IntentQueue, runWorkflowDecision } from '../src/features/recording/workflowIntent.ts';

for (const type of ['record', 'open', 'import', 'close']) {
  test(`${type} validates once and routes Save, Discard and Cancel`, async () => {
    for (const [decision, expected] of [
      ['save', ['validate', 'save', [type, 6, false]]],
      ['discard', ['validate', [type, 5, true]]],
      ['cancel', [type === 'close' ? 'cancel native close' : 'cancel locally']],
    ]) {
      const calls = [];
      await runWorkflowDecision(decision, {
        cancel: async () => { calls.push(type === 'close' ? 'cancel native close' : 'cancel locally'); },
        validate: async () => { calls.push('validate'); return 5; },
        save: async (revision) => { calls.push('save'); return revision + 1; },
        perform: async (revision, discard) => { calls.push([type, revision, discard]); },
      });
      assert.deepEqual(calls, expected);
    }
  });
}

test('native close queues once behind another intent or request', () => {
  const queue = new IntentQueue();
  const start = { type: 'record', target: 'test' };
  assert.equal(queue.offer(start), true);
  assert.equal(queue.offer(start), false);
  assert.equal(queue.offer({ type: 'open', id: 'another' }), false);
  assert.equal(queue.offer({ type: 'close' }), false);
  assert.equal(queue.offer({ type: 'close' }), false);
  assert.equal(queue.flush(), false);
  queue.finish({ ...start });
  assert.equal(queue.current, start);
  queue.finish(start);
  assert.equal(queue.flush(), true);
  const close = queue.current;
  assert.equal(close.type, 'close');
  assert.equal(queue.offer({ type: 'close' }), false);
  queue.finish(close);
  assert.equal(queue.flush(), false);
  assert.equal(queue.offer({ type: 'close' }, true), false);
  assert.equal(queue.flush(), true);
});

test('stale approval and failed Save never perform the destructive intent', async () => {
  const mustNotRun = async () => assert.fail('destructive intent ran');
  const pending = { title: 'Keep this edit' };
  await assert.rejects(runWorkflowDecision('discard', {
    cancel: mustNotRun, validate: async () => { throw new Error('stale'); },
    save: mustNotRun, perform: mustNotRun,
  }), /stale/);
  await assert.rejects(runWorkflowDecision('save', {
    cancel: mustNotRun, validate: async () => 4,
    save: async () => { throw new Error('sharing violation'); }, perform: mustNotRun,
  }), /sharing/);
  assert.equal(pending.title, 'Keep this edit');
});
