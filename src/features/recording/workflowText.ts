
import type { SaveWorkflowText, WorkflowDraft } from '../../types/recording';

export type TextField = 'title' | 'description' | number;
interface TextChange {
  original: string;
  value: string;
}

export interface PendingText {
  sessionId: number;
  fields: ReadonlyMap<TextField, TextChange>;
}

class PendingTextConflict extends Error {
  readonly code = 'pending_edit_conflict';
}

export function changeText(
  pending: PendingText | undefined,
  sessionId: number,
  field: TextField,
  original: string,
  value: string,
): PendingText | undefined {
  if (pending && pending.sessionId !== sessionId) return pending;
  const fields = new Map(pending?.fields);
  const base = fields.get(field)?.original ?? original;
  if (value === base) fields.delete(field);
  else fields.set(field, { original: base, value });
  return fields.size ? { sessionId, fields } : undefined;
}

export function prepareTextSave(
  pending: PendingText,
  sessionId: number,
  workflow: WorkflowDraft,
): SaveWorkflowText | undefined {
  if (pending.sessionId !== sessionId) {
    throw new PendingTextConflict('The workflow was replaced. Copy or discard the pending edits before continuing.');
  }
  const edit: SaveWorkflowText = { type: 'saveText', instructions: [] };
  const steps = new Map(workflow.steps.map((step) => [step.id, step.instruction]));
  for (const [field, { original, value }] of pending.fields) {
    const current = typeof field === 'number' ? steps.get(field) : workflow[field];
    if (current === value) continue;
    if (current !== original) {
      throw new PendingTextConflict('An edited field changed in the workflow. Copy or discard the pending edits before continuing.');
    }
    if (typeof field === 'number') edit.instructions.push({ stepId: field, instruction: value });
    else edit[field] = value;
  }
  return edit.instructions.length || edit.title !== undefined || edit.description !== undefined
    ? edit : undefined;
}
