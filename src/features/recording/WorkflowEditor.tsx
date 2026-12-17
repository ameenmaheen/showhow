import { useState } from 'react';
import type { RedactionSelection, WorkflowDraft, WorkflowEdit } from '../../types/recording';
import { CapturePreview, CaptureFeedback } from './CapturePreview';
import { Feedback } from '../../components/Feedback';
import type { FeedbackDetails } from '../../lib/feedback';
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
  pdfProgress?: FeedbackDetails;
  pdfCancellable: boolean;
  persistenceBusy?: boolean;
  edit: (change: WorkflowEdit) => Promise<boolean>;
  redact: (stepId: number, imageId: string, selection: RedactionSelection) => Promise<boolean>;
}

export function WorkflowEditor({ sessionId, workflow, disabled, textDisabled, textEditor, previewReady, edit, redact,
  cancelExport, pdfRunning, pdfProgress, pdfCancellable, persistenceBusy }: Props) {
  const [openStep, setOpenStep] = useState<number>();
  const [selectedStep, setSelectedStep] = useState<number>();
  const { pendingText, saveStatus, updateText, discardText, manualText, setManualText, hasPendingEdits } = textEditor;
  const originalSession = !pendingText || pendingText.sessionId === sessionId;
  const changes = originalSession ? pendingText?.fields : undefined;
  const structureDisabled = disabled || hasPendingEdits;
  const selectedId = workflow.steps.some((step) => step.id === selectedStep) ? selectedStep : workflow.steps[0]?.id;

  return (
    <section className="panel" aria-label="Workflow review">
      <p>Save Workflow writes the current draft to your local library. Save All Changes applies text to the editor.</p>
      <div className="workflow-save">
        {hasPendingEdits && <div className="recording-controls">
          <button type="button" className="discard-workflow" disabled={textDisabled} onClick={discardText}>Discard unsaved changes</button>
        </div>}
        {saveStatus.state === 'failed' ? <Feedback details={saveStatus.feedback} /> :
          <p role="status">{saveStatus.state === 'saving' ? 'Applying changes…' : hasPendingEdits ? 'Unsaved changes' :
            saveStatus.state === 'saved' ? 'Saved in editor' : 'No pending text edits'}</p>}
        {!originalSession && <Feedback details={{ severity: 'warning', title: 'Edits belong to another workflow',
          message: 'The pending edits cannot be applied to this draft.', resolution: 'Copy any text you want to keep before discarding it.' }} />}
      </div>
      {structureDisabled && <Feedback details={{ severity: 'info', title: 'Step changes are unavailable', message: hasPendingEdits
        ? 'Apply or discard pending edits before changing steps, screenshots or redactions.'
        : 'Finish the active operation and wait for the workflow to be ready.' }} />}
      {pdfRunning && <div className="recording-controls">
        <button type="button" disabled={!pdfCancellable} onClick={cancelExport}>Cancel export</button>
      </div>}
      {pdfRunning && !pdfCancellable && <Feedback details={{ severity: 'info', title: 'Cancel export is unavailable here',
        message: pdfProgress?.title === 'Choose export destination' ? 'Use Cancel in the Save dialog.'
          : 'Wait for ShowHow to finish or acknowledge the current export step.' }} />}
      {!pdfRunning && (hasPendingEdits || disabled || persistenceBusy || !workflow.steps.length) &&
        <Feedback details={{ severity: 'info', title: 'PDF export is unavailable',
          message: hasPendingEdits ? 'Apply or discard pending edits, including any unfinished manual step.'
            : !workflow.steps.length ? 'Add at least one step before exporting.' : 'Finish active operations and wait for the current workflow to be ready.' }} />}
      {pdfProgress && <Feedback details={pdfProgress} />}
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
          <span className="step-number">{index + 1}.</span> <span>{step.instruction}</span>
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
              {capture ? <CaptureFeedback capture={capture} /> : <p>No screenshot</p>}
              {capture?.status === 'captured' && (
                <>
                  <small>Retained image {capture.asset.width} × {capture.asset.height} px</small>
                  <div className="recording-controls">
                    {openStep !== step.id && <button type="button" disabled={!previewReady} onClick={() => setOpenStep(step.id)}>Show screenshot</button>}
                    <button type="button" disabled={structureDisabled}
                      onClick={() => edit({ type: 'removeScreenshot', stepId: step.id })}>Remove screenshot</button>
                  </div>
                  {previewReady && openStep === step.id && <CapturePreview key={capture.imageId} sessionId={sessionId} imageId={capture.imageId} asset={capture.asset}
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
