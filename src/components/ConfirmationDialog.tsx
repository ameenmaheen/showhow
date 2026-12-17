import { useEffect, useId, useRef, type ReactNode } from 'react';
import type { WorkflowDecision } from '../features/recording/workflowIntent';
import type { FeedbackDetails } from '../lib/feedback';
import { Feedback } from './Feedback';

interface Props {
  title: string;
  children: ReactNode;
  busy: boolean;
  ready: boolean;
  dirty: boolean;
  canSave: boolean;
  progress?: string;
  error?: FeedbackDetails | string;
  onDecision: (decision: WorkflowDecision) => void;
}

export function ConfirmationDialog({ title, children, busy, ready, dirty, canSave, progress, error, onDecision }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const heading = useId();
  const details = useId();

  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    const previous = document.activeElement;
    element.showModal();
    cancel.current?.focus({ preventScroll: true });
    return () => {
      element.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
    };
  }, []);

  return (
    <dialog ref={dialog} className="confirmation-dialog" aria-labelledby={heading} aria-describedby={details}
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onDecision('cancel');
      }}>
      <h2 id={heading}>{title}</h2>
      <div id={details}>{children}</div>
      {progress && <p role="status" tabIndex={-1}>{progress}</p>}
      {error && <Feedback details={typeof error === 'string'
        ? { severity: 'error', title: 'Could not continue', message: error } : error} />}
      <div className="recording-controls">
        {dirty ? <>
          <button type="button" disabled={!ready || busy || !canSave} onClick={() => onDecision('save')}>Save &amp; Continue</button>
          <button type="button" disabled={!ready || busy} onClick={() => onDecision('discard')}>Discard</button>
        </> : <button type="button" disabled={!ready || busy} onClick={() => onDecision('continue')}>Continue</button>}
        <button ref={cancel} type="button" disabled={busy} onClick={() => onDecision('cancel')}>Cancel</button>
      </div>
    </dialog>
  );
}
