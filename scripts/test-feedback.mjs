import assert from 'node:assert/strict';
import test from 'node:test';
import { failureFeedback, FeedbackError, localWarning } from '../src/lib/feedback.ts';

test('recoverable backend errors retain the reason, code and recovery action', () => {
  const details = failureFeedback(
    { code: 'export_exists', message: 'A file already exists at the selected destination.' },
    { title: 'Could not export PDF', impact: 'Export does not edit the workflow.' },
  );
  assert.deepEqual(details, {
    severity: 'warning',
    title: 'Could not export PDF',
    message: 'A file already exists at the selected destination.',
    resolution: 'Choose a new filename.',
    impact: 'Export does not edit the workflow.',
    code: 'export_exists',
  });
});

test('unstructured exceptions and malformed codes do not leak exception details', () => {
  const context = { title: 'Could not load information', fallback: 'ShowHow could not read its current status.' };
  for (const error of [
    new Error('C:\\private\\document.showhow'),
    'C:\\private\\document.showhow',
    { code: 'file:/private/path', message: 'Private file' },
  ]) {
    const details = failureFeedback(error, context);
    assert.equal(details.severity, 'error');
    assert.equal(details.message, context.fallback);
    assert.equal(details.code, undefined);
    assert.equal(details.resolution, undefined);
    assert.equal(details.impact, undefined);
  }
});

test('critical faults preserve the code and only known consequences', () => {
  const details = failureFeedback(
    { code: 'synthetic_click_down_unobserved', message: 'The click may already have reached the target.' },
    { title: 'Replay stopped' },
  );
  assert.equal(details.severity, 'error');
  assert.equal(details.code, 'synthetic_click_down_unobserved');
  assert.equal(details.resolution, undefined);
  assert.equal(details.impact, undefined);
  assert.equal(failureFeedback({ code: 'constructor', message: 'Could not continue.' }, { title: 'Error' }).resolution, undefined);
});

test('local guard feedback keeps its explicit explanation', () => {
  const details = localWarning('Apply or discard pending edits before exporting.');
  assert.equal(failureFeedback(new FeedbackError(details), { title: 'Generic failure' }), details);
});
