import { useState } from 'react';
import type { RedactionSelection, WorkflowDraft, WorkflowEdit } from '../../types/recording';
import { CapturePreview, captureLabel } from './CapturePreview';

interface Props {
  sessionId: number;
  workflow: WorkflowDraft;
  disabled: boolean;
  previewReady: boolean;
  edit: (change: WorkflowEdit) => Promise<boolean>;
  redact: (stepId: number, imageId: string, selection: RedactionSelection) => Promise<boolean>;
}

export function WorkflowEditor({ sessionId, workflow, disabled, previewReady, edit, redact }: Props) {
  const [openStep, setOpenStep] = useState<number>();
  const [manual, setManual] = useState('');


  return (
    <section className="panel" aria-labelledby="workflow-heading">
      <h2 id="workflow-heading">Workflow review</h2>
      <p>This draft is kept in memory and is lost when ShowHow closes.</p>
      <form className="workflow-form" key={JSON.stringify([workflow.title, workflow.description])} onSubmit={(event) => {
        event.preventDefault();
        const fields = new FormData(event.currentTarget);
        void edit({ type: 'setDetails', title: String(fields.get('title')), description: String(fields.get('description')) });
      }}>
        <fieldset disabled={disabled}>
          <label>Workflow title <input name="title" defaultValue={workflow.title} maxLength={160} required /></label>
          <label>Workflow description <textarea name="description" defaultValue={workflow.description} maxLength={2000} rows={2} /></label>
          <button type="submit">Save workflow details</button>
        </fieldset>
      </form>
      {!workflow.steps.length && <p>No steps in this workflow.</p>}
      <ol className="workflow-steps">
        {workflow.steps.map((step, index) => {
          const capture = step.capture;
          return (
            <li key={step.id}>
              <strong>{step.source.kind === 'manual' ? 'Documentation-only step' : `Recorded step · action ${step.source.sequence}`}</strong>
              <form className="workflow-form" key={step.instruction} onSubmit={(event) => {
                event.preventDefault();
                const fields = new FormData(event.currentTarget);
                void edit({ type: 'setInstruction', stepId: step.id, instruction: String(fields.get('instruction')) });
              }}>
                <fieldset disabled={disabled}>
                  <label>Instruction <textarea name="instruction" defaultValue={step.instruction} maxLength={2000} rows={2} required /></label>
                  <button type="submit">Save instruction</button>
                </fieldset>
              </form>
              <div className="recording-controls">
                <button type="button" aria-label={`Move step ${index + 1} up`} disabled={disabled || index === 0}
                  onClick={() => edit({ type: 'move', stepId: step.id, direction: 'up' })}>Move up</button>
                <button type="button" aria-label={`Move step ${index + 1} down`} disabled={disabled || index === workflow.steps.length - 1}
                  onClick={() => edit({ type: 'move', stepId: step.id, direction: 'down' })}>Move down</button>
                <button type="button" aria-label={`Delete step ${index + 1}`} disabled={disabled}
                  onClick={() => edit({ type: 'delete', stepId: step.id })}>Delete step</button>
              </div>
              <p>{capture ? captureLabel(capture) : 'No screenshot'}</p>
              {capture?.status === 'captured' && (
                <>
                  <small>Retained image {capture.asset.width} × {capture.asset.height} px</small>
                  <div className="recording-controls">
                    {openStep !== step.id && <button type="button" disabled={!previewReady} onClick={() => setOpenStep(step.id)}>Show screenshot</button>}
                    <button type="button" disabled={disabled}
                      onClick={() => edit({ type: 'removeScreenshot', stepId: step.id })}>Remove screenshot</button>
                  </div>
                  {previewReady && openStep === step.id && <CapturePreview key={capture.imageId} sessionId={sessionId} imageId={capture.imageId}
                    close={() => setOpenStep(undefined)} redaction={{ width: capture.width, height: capture.height, disabled,
                      apply: (selection) => redact(step.id, capture.imageId, selection) }} />}
                </>
              )}
            </li>
          );
        })}
      </ol>
      <form className="workflow-form" onSubmit={(event) => {
        event.preventDefault();
        if (!manual.trim()) return;
        void edit({ type: 'addManual', instruction: manual }).then((saved) => {
          if (saved) setManual((current) => current === manual ? '' : current);
        });
      }}>
        <fieldset disabled={disabled}>
          <label>Manual step instruction
            <textarea value={manual} onChange={(event) => setManual(event.target.value)} maxLength={2000} rows={2} required />
          </label>
          <button type="submit">Add documentation-only step</button>

        </fieldset>
      </form>
    </section>
  );
}
