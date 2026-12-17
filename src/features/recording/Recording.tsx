import { useState } from 'react';
import { CapturePreview, CaptureFeedback } from './CapturePreview';
import { Feedback } from '../../components/Feedback';
import { failureFeedback } from '../../lib/feedback';
import { WorkflowEditor } from './WorkflowEditor';
import type { useRecording } from './useRecording';

export function Recording({ workspace, editor = false }: { workspace: ReturnType<typeof useRecording>; editor?: boolean }) {
  const { session, draft, targets, selected, select, busy, connectionError,
    refresh, start, control, draftReady, confirmation,
    screenshots, changeScreenshots, edit, redact,
    exportWorkflowPdf, exportWorkflowPackage, importFromPackage, cancelExport, pdfRunning, pdfProgress, pdfCancellable, textEditor } = workspace;
  const [openImage, setOpenImage] = useState<{ session: number; id: string }>();
  const [includeScreenshots, setIncludeScreenshots] = useState(true);
  const phase = connectionError ? undefined : session?.state;
  const startBlocked = connectionError ? 'Wait for the recording status to reconnect before starting.'
    : busy || confirmation ? 'Finish the current request before starting a recording.'
    : phase && phase !== 'idle' ? 'Stop the current recording before starting another.'
    : !draftReady ? 'Wait for ShowHow to verify the current draft.'
    : !selected ? targets.length ? 'Choose a window from the list.' : 'Open the target window, then choose Refresh windows.'
    : undefined;
  return (
    <main id="recording">
      {!editor && <><header>
        <h1>Recording</h1>
        <p>Choose an external window, start recording, then switch to that window.</p>
      </header>
      <section className="panel" aria-labelledby="recording-target-heading">
        <h2 id="recording-target-heading">Target window</h2>
        <div className="recording-controls">
          <button type="button" disabled={busy || phase !== 'idle'} onClick={refresh}>Refresh windows</button>
          <label>
            Window
            <select value={selected} onChange={(event) => select(event.target.value)} disabled={busy || phase !== 'idle'}>
              <option value="">Select a discovered window</option>
              {targets.map((target) => <option key={target.id} value={target.id}>{target.displayName}</option>)}
            </select>
          </label>
          <button type="button" disabled={busy || !selected || phase !== 'idle' || !draftReady || confirmation}
            aria-describedby={startBlocked ? 'record-start-feedback' : undefined} onClick={start}>Start recording</button>
        </div>
        {startBlocked && <Feedback id="record-start-feedback" details={{ severity: 'info',
          title: 'Start recording is unavailable', message: startBlocked }} />}
        <p>
          <label><input type="checkbox" checked={screenshots} disabled={busy || phase !== 'idle'}
            aria-describedby="capture-privacy" onChange={(event) => changeScreenshots(event.target.checked)} />
            Capture screenshots after recorded actions
          </label>
        </p>
        <Feedback id="capture-privacy" details={{ severity: 'warning', title: 'Screenshots may contain sensitive information',
          message: 'Screenshots remain in memory until you save the workflow to the local library.',
          resolution: 'Review screenshots before sharing.' }} announce={false} />

      </section>
      <section className="panel" aria-labelledby="recording-session-heading">
        <h2 id="recording-session-heading">Session</h2>
        <p role="status">{connectionError ? 'Status unavailable' : <><span className="session">{phase ?? 'Loading'}</span>{phase && phase !== 'idle' && ` · ${session?.actionCount ?? 0} accepted actions`}</>}</p>
        {phase === 'starting' && <p>Preparing the selected window. Wait for Recording before sending input.</p>}
        {phase === 'recording' && <p>Switch to the selected external window. Input is accepted only while that window is in front.</p>}
        {phase === 'idle' && !session?.startupFailed && draft?.outcome?.status === 'complete' &&
          !workspace.persistence?.stored && (draft.actions.length ? <p>Last recording accepted {draft.actions.length} actions.</p>
          : <Feedback details={{ severity: 'warning', title: 'No actions captured', message: 'The last recording completed without accepting any actions.',
            resolution: 'Start again, wait for Recording, then focus the selected window before using a supported input.' }} />)}
        <p>F6 pauses, F7 resumes, F9 stops. F8 is the only recorded key. Use these shortcuts without modifiers.</p>
        <div className="recording-controls">
          {phase === 'paused'
            ? <button type="button" disabled={busy} onClick={() => control('resume')}>Resume</button>
            : <button type="button" disabled={busy || phase !== 'recording'} onClick={() => control('pause')}>Pause</button>}
          <button type="button" disabled={busy || !phase || phase === 'idle' || phase === 'stopping'} onClick={() => control('stop')}>Stop</button>
        </div>
        {session?.error && <Feedback details={failureFeedback(session.error, {
          title: session.startupFailed ? 'Could not start recording' : 'Recording interrupted',
          impact: session.startupFailed && draft ? 'The previous draft is still available.' : undefined,
        })} announce={false} />}
        {connectionError && <Feedback details={{ severity: 'warning', title: 'Recording connection interrupted',
          message: 'ShowHow is retrying the status connection.', resolution: 'Use F9 if you need to stop an active session.' }} />}
      </section>
      </>}
      {editor && <><h1>Editor</h1>
      {draft?.workflow ? (
        <WorkflowEditor key={draft.sessionId} sessionId={draft.sessionId} workflow={draft.workflow}
          disabled={busy || phase !== 'idle' || !draftReady || confirmation} previewReady={draftReady} edit={edit} redact={redact}
          exportPdf={exportWorkflowPdf} cancelExport={cancelExport} pdfRunning={pdfRunning}
          pdfProgress={pdfProgress} pdfCancellable={pdfCancellable} persistenceBusy={workspace.persistence?.busy} textEditor={textEditor}
          textDisabled={busy || phase !== 'idle' || confirmation} />
      ) : <section className="panel" aria-labelledby="recording-draft-heading">
        <h2 id="recording-draft-heading">Action review</h2>
        {draft?.outcome?.status === 'complete' && <p>Complete draft · {draft.actions.length} actions</p>}
        {draft?.outcome?.status === 'incomplete' && <Feedback details={failureFeedback(draft.outcome.error, {
          title: 'Incomplete recording',
          impact: 'Accepted actions are available for review. This draft cannot be used as a completed workflow.',
        })} />}
        {!draft?.actions.length && <Feedback details={{ severity: 'info', title: 'No actions to review',
          message: 'Complete a recording, open a saved workflow, or import a .showhow package to use Editor.' }} />}
        {!!draft?.actions.length && (
          <ol className="action-list">
            {draft.actions.map(({ sequence, action, instruction, elapsedMs, capture }) => (
              <li key={sequence}>
                {instruction} <small>{elapsedMs} ms</small>
                {'point' in action && <small> · ({action.point.x}, {action.point.y}) in {action.point.width} × {action.point.height}</small>}
                {action.type === 'scroll' && <small> · {action.delta} wheel units</small>}
                {capture && <CaptureFeedback capture={capture} />}
                {capture?.status === 'captured' && (
                  openImage?.session === draft.sessionId && openImage.id === capture.imageId
                    ? <CapturePreview sessionId={draft.sessionId} imageId={capture.imageId} close={() => setOpenImage(undefined)} />
                    : <button type="button" onClick={() => setOpenImage({ session: draft.sessionId, id: capture.imageId })}>Show screenshot</button>
                )}
              </li>
            ))}
          </ol>
        )}
      </section>}
      <details className="panel">
        <summary>Portable workflow packages</summary>
        <Feedback details={{ severity: 'warning', title: 'Review before sharing',
          message: 'Packages contain workflow actions and instructions. Included screenshots may contain sensitive information.' }} announce={false} />
        {(busy || confirmation || phase !== 'idle' || !draftReady || !draft?.workflow || textEditor.hasPendingEdits) &&
          <Feedback details={{ severity: 'info', title: 'Package export is unavailable', message: textEditor.hasPendingEdits
            ? 'Apply or discard pending edits before exporting.' : 'Finish the current operation and complete or open a workflow.' }} />}
        <label><input type="checkbox" checked={includeScreenshots} disabled={busy || confirmation}
          onChange={(event) => setIncludeScreenshots(event.target.checked)} /> Include screenshots</label>
        <div className="recording-controls">
          <button type="button" disabled={busy || confirmation || phase !== 'idle'}
            onClick={() => void importFromPackage()}>Import .showhow</button>
          <button type="button" disabled={busy || confirmation || phase !== 'idle' || !draftReady || !draft?.workflow || textEditor.hasPendingEdits}
            onClick={() => void exportWorkflowPackage(includeScreenshots)}>Export .showhow</button>
        </div>
      </details>
      </>}
    </main>
  );
}
