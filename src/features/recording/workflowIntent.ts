import type { PackageReview } from '../../lib/ipc';

export type WorkflowIntent = { type: 'import'; candidate: PackageReview } | { type: 'close' } | { type: 'open'; id: string } | { type: 'record'; target: string };
export type WorkflowDecision = 'save' | 'discard' | 'cancel' | 'continue';

export class IntentQueue {
  current?: WorkflowIntent;
  private closeQueued = false;

  offer(next: WorkflowIntent, busy = false) {
    if (next.type === 'close' && (this.current || busy)) {
      if (this.current?.type !== 'close') this.closeQueued = true;
      return false;
    }
    if (this.current || busy) return false;
    this.current = next;
    return true;
  }

  finish(expected: WorkflowIntent) {
    if (this.current !== expected) return;
    this.current = undefined;
  }

  flush() {
    if (this.current || !this.closeQueued) return false;
    this.closeQueued = false;
    this.current = { type: 'close' };
    return true;
  }
}

export async function runWorkflowDecision<T>(
  decision: WorkflowDecision,
  handlers: {
    cancel: () => Promise<void>;
    validate: () => Promise<T>;
    save: (current: T) => Promise<T>;
    perform: (current: T, discard: boolean) => Promise<void>;
  },
) {
  if (decision === 'cancel') {
    await handlers.cancel();
    return;
  }
  const current = await handlers.validate();
  const status = decision === 'save' ? await handlers.save(current) : current;
  await handlers.perform(status, decision === 'discard');
}
