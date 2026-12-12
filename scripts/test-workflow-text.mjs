import assert from 'node:assert/strict';
import test from 'node:test';
import { changeText, prepareTextSave } from '../src/features/recording/workflowText.ts';

const draft = {
  title: 'Original',
  description: '',
  steps: [{ id: 5, instruction: 'Original first' }, { id: 2, instruction: 'Original second' }],
};

test('clearing a description sends an explicit empty optional field', () => {
  const existing = { ...draft, description: 'Old context' };
  const pending = changeText(undefined, 3, 'description', existing.description, '');
  assert.deepEqual(prepareTextSave(pending, 3, existing), { type: 'saveText', instructions: [], description: '' });
});

test('one save prepares all changed fields against stable step identities', () => {
  let pending = changeText(undefined, 3, 'title', draft.title, 'Café');
  pending = changeText(pending, 3, 'description', '', 'Context');
  pending = changeText(pending, 3, 5, 'Original first', 'Edit 1');
  pending = changeText(pending, 3, 2, 'Original second', 'Edit 2');
  assert.deepEqual(prepareTextSave(pending, 3, { ...draft, steps: [...draft.steps].reverse() }), {
    type: 'saveText', title: 'Café', description: 'Context',
    instructions: [{ stepId: 5, instruction: 'Edit 1' }, { stepId: 2, instruction: 'Edit 2' }],
  });
  assert.equal(pending.fields.size, 4);
});

test('conflicts preserve pending text and protect refreshed reviews', () => {
  const pending = changeText(undefined, 3, 'title', draft.title, 'Unsaved');
  assert.throws(() => prepareTextSave(pending, 4, draft), /was replaced/);
  assert.throws(() => prepareTextSave(pending, 3, { ...draft, title: 'Different' }), /changed/);
  assert.equal(pending.fields.get('title').value, 'Unsaved');
  assert.equal(prepareTextSave(pending, 3, { ...draft, title: 'Unsaved' }), undefined);
});

test('empty input is preserved for backend validation and reverting clears the field', () => {
  const pending = changeText(undefined, 3, 2, 'Original second', '');
  assert.deepEqual(prepareTextSave(pending, 3, draft).instructions, [{ stepId: 2, instruction: '' }]);
  assert.throws(() => prepareTextSave(pending, 3, { ...draft, steps: [] }), /changed/);
  assert.equal(changeText(pending, 3, 2, '', 'Original second'), undefined);
});
