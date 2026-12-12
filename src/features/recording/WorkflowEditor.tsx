import { useState } from 'react';
import type { RedactionSelection, WorkflowDraft, WorkflowEdit } from '../../types/recording';
import { CapturePreview, captureLabel } from './CapturePreview';
import type { useRecording } from './useRecording';

interface Props {
  sessionId: number;
  workflow: WorkflowDraft;
  disabled: boolean;
  textDisabled: boolean;
  textEditor: ReturnType<typeof useRecording>['textEditor'];
  previewReady: boolean;
  exportPdf: () => void;
  cancelExport: () => void;
  pdfRunning: boolean;
  pdfProgress: string;
  pdfCancellable: boolean;
  edit: (change: WorkflowEdit) => Promise<boolean>;
  redact: (stepId: number, imageId: string, selection: RedactionSelection) => Promise<boolean>;
}

export function WorkflowEditor({ sessionId, workflow, disabled, textDisabled, textEditor, previewReady, edit, redact,
  cancelExport, pdfRunning, pdfProgress, pdfCancellable }: Props) {
  const [openStep, setOpenStep] = useState<number>();
  const [selectedStep, setSelectedStep] = useState<number>();
  const { pendingText, saveStatus, updateText, discardText, manualText, setManualText, hasPendingEdits } = textEditor;
  const originalSession = !pendingText || pendingText.sessionId === sessionId;
  const changes = originalSession ? pendingText?.fields : undefined;
  const structureDisabled = disabled || hasPendingEdits;
  const selectedId = workflow.steps.some((step) => step.id === selectedStep) ? selectedStep : workflow.steps[0]?.id;

  return (
    <section className="panel" aria-labelledby="workflow-heading">
      <h2 id="workflow-heading">Workflow review</h2>
      <p>Save Workflow writes the current draft to your local library. Save All Changes applies text to the editor.</p>
      <div className="workflow-save">
        <div className="recording-controls">
          {hasPendingEdits && <button type="button" className="discard-workflow" disabled={textDisabled} onClick={discardText}>Discard unsaved changes</button>}
        </div>
        <p role="status">{saveStatus.state === 'saving' ? 'Saving…' : saveStatus.state === 'failed' ? 'Save failed. Unsaved changes kept.' :
          hasPendingEdits ? 'Unsaved changes' : saveStatus.state === 'saved' ? 'Saved in editor' : 'No pending text edits'}</p>
        {saveStatus.state === 'failed' && <p role="alert">{saveStatus.message}</p>}
        {!originalSession && <p role="alert">These edits belong to a different workflow. Discard them to continue.</p>}
      </div>
      <div className="recording-controls">
        {pdfRunning && <button type="button" disabled={!pdfCancellable} onClick={cancelExport}>Cancel export</button>}
      </div>
      <p>Save or discard pending text edits and add or clear any new manual step before exporting. Review screenshots for sensitive information.</p>
      {pdfProgress && <p role="status">{pdfProgress}</p>}
      <div className="workflow-form">
        <fieldset disabled={textDisabled || !originalSession}>
          <label>Workflow title <input value={changes?.get('title')?.value ?? workflow.title} maxLength={160}
            onChange={(event) => updateText('title', workflow.title, event.target.value)} /></label>
          <label>Workflow description (optional) <textarea value={changes?.get('description')?.value ?? workflow.description} maxLength={2000} rows={2}
            onChange={(event) => updateText('description', workflow.description, event.target.value)} /></label>
        </fieldset>
      </div>
      {!workflow.steps.length && <p>No steps in this workflow.</p>}
      <div className="step-workspace">
      <nav className="step-navigation" aria-label="Workflow steps">
        {workflow.steps.map((step, index) => <button type="button" key={step.id}
          aria-current={selectedId === step.id ? 'step' : undefined}
          onClick={() => { setSelectedStep(step.id); setOpenStep(undefined); }}>
          {index + 1}. {step.instruction}
        </button>)}
      </nav>
      <ol className="workflow-steps">
        {workflow.steps.map((step, index) => {
          if (step.id !== selectedId) return null;
          const capture = step.capture;
          return (
            <li key={step.id}>
              <strong>{step.source.kind === 'manual' ? 'Documentation-only step' : `Recorded step · action ${step.source.sequence}`}</strong>
              <div className="workflow-form">
                <fieldset disabled={textDisabled || !originalSession}>
                  <label>Instruction <textarea value={changes?.get(step.id)?.value ?? step.instruction} maxLength={2000} rows={2}
                    onChange={(event) => updateText(step.id, step.instruction, event.target.value)} /></label>
                </fieldset>
              </div>
              <div className="recording-controls">
                <button type="button" aria-label={`Move step ${index + 1} up`} disabled={structureDisabled || index === 0}
                  onClick={() => edit({ type: 'move', stepId: step.id, direction: 'up' })}>Move up</button>
                <button type="button" aria-label={`Move step ${index + 1} down`} disabled={structureDisabled || index === workflow.steps.length - 1}
                  onClick={() => edit({ type: 'move', stepId: step.id, direction: 'down' })}>Move down</button>
                <button type="button" aria-label={`Delete step ${index + 1}`} disabled={structureDisabled}
                  onClick={() => edit({ type: 'delete', stepId: step.id })}>Delete step</button>
              </div>
              <p>{capture ? captureLabel(capture) : 'No screenshot'}</p>
              {capture?.status === 'captured' && (
                <>
                  <small>Retained image {capture.asset.width} × {capture.asset.height} px</small>
                  <div className="recording-controls">
                    {openStep !== step.id && <button type="button" disabled={!previewReady} onClick={() => setOpenStep(step.id)}>Show screenshot</button>}
                    <button type="button" disabled={structureDisabled}
                      onClick={() => edit({ type: 'removeScreenshot', stepId: step.id })}>Remove screenshot</button>
                  </div>
                  {previewReady && openStep === step.id && <CapturePreview key={capture.imageId} sessionId={sessionId} imageId={capture.imageId}
                    close={() => setOpenStep(undefined)} redaction={{ width: capture.width, height: capture.height, disabled: structureDisabled,
                      apply: (selection) => redact(step.id, capture.imageId, selection) }} />}
                </>
              )}
            </li>
          );
        })}
      </ol>
      </div>
      <form className="workflow-form" onSubmit={(event) => {
        event.preventDefault();
        if (!manualText.trim()) return;
        void edit({ type: 'addManual', instruction: manualText }).then((saved) => {
          if (saved) setManualText((current) => current === manualText ? '' : current);
        });
      }}>
        <fieldset disabled={disabled || !!pendingText}>
          <label>Manual step instruction
            <textarea value={manualText} onChange={(event) => setManualText(event.target.value)} maxLength={2000} rows={2} required />
          </label>
          <button type="submit">Add documentation-only step</button>
          {manualText && <button type="button" onClick={() => setManualText('')}>Clear new step</button>}

        </fieldset>
      </form>
    </section>
  );
}
