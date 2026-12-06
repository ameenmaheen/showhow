import { useState } from 'react';
import { CapturePreview, captureLabel } from './CapturePreview';
import { WorkflowEditor } from './WorkflowEditor';
import type { useRecording } from './useRecording';

export function Recording({ workspace }: { workspace: ReturnType<typeof useRecording> }) {
  const { session, draft, targets, selected, select, busy, error, connectionError,
    refresh, start, control, draftReady, confirmation, cancelReplacement, confirmReplacement,
    screenshots, changeScreenshots, edit, redact,
    exportWorkflowPdf, cancelExport, pdfRunning, pdfProgress, pdfCancellable, textEditor } = workspace;
  const [openImage, setOpenImage] = useState<{ session: number; id: string }>();
  const phase = connectionError ? undefined : session?.state;
  return (
    <main id="recording">
      <header>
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
          <button type="button" disabled={busy || !selected || phase !== 'idle' || !draftReady || confirmation || textEditor.hasPendingEdits} onClick={start}>Start recording</button>
        </div>
        <p>
          <label><input type="checkbox" checked={screenshots} disabled={busy || phase !== 'idle'}
            aria-describedby="capture-privacy" onChange={(event) => changeScreenshots(event.target.checked)} />
            Capture screenshots after recorded actions
          </label>
        </p>
        <p id="capture-privacy">Screenshots may contain sensitive information. Review them before sharing. Images stay in memory.</p>
        {confirmation && (
          <div role="group" aria-label="Draft replacement confirmation">
            <p>Replace the current draft, including its edits and screenshots, when the new recording starts?</p>
            <div className="recording-controls">
              <button type="button" onClick={confirmReplacement}>Replace draft and start</button>
              <button type="button" onClick={cancelReplacement}>Keep draft</button>
            </div>
          </div>
        )}
      </section>
      <section className="panel" aria-labelledby="recording-session-heading">
        <h2 id="recording-session-heading">Session</h2>
        <p role="status">{connectionError ? 'Status unavailable' : <><span className="session">{phase ?? 'Loading'}</span>{phase && ` · ${session?.actionCount ?? 0} accepted actions`}</>}</p>
        <p>F6 pauses, F7 resumes, F9 stops. F8 is the only recorded key. Use these shortcuts without modifiers.</p>
        <div className="recording-controls">
          {phase === 'paused'
            ? <button type="button" disabled={busy} onClick={() => control('resume')}>Resume</button>
            : <button type="button" disabled={busy || phase !== 'recording'} onClick={() => control('pause')}>Pause</button>}
          <button type="button" disabled={busy || !phase || phase === 'idle' || phase === 'stopping'} onClick={() => control('stop')}>Stop</button>
        </div>
        {error && <p role="alert">{error}</p>}
        {session?.error && <p role="alert">{session.error.message}</p>}
        {connectionError && <p role="alert">Connection interrupted. Retrying. Use F9 to stop an active session.</p>}
      </section>
      {draft?.workflow ? (
        <WorkflowEditor key={draft.sessionId} sessionId={draft.sessionId} workflow={draft.workflow}
          disabled={busy || phase !== 'idle' || !draftReady || confirmation} previewReady={draftReady} edit={edit} redact={redact}
          exportPdf={exportWorkflowPdf} cancelExport={cancelExport} pdfRunning={pdfRunning}
          pdfProgress={pdfProgress} pdfCancellable={pdfCancellable} textEditor={textEditor}
          textDisabled={busy || phase !== 'idle' || confirmation} />
      ) : <section className="panel" aria-labelledby="recording-draft-heading">
        <h2 id="recording-draft-heading">Action review</h2>
        {draft?.outcome?.status === 'complete' && <p>Complete draft · {draft.actions.length} actions</p>}
        {draft?.outcome?.status === 'incomplete' && <p role="alert">Incomplete draft. {draft.outcome.error.message}</p>}
        {!draft?.actions.length && <p>No actions to review.</p>}
        {!!draft?.actions.length && (
          <ol className="action-list">
            {draft.actions.map(({ sequence, action, instruction, elapsedMs, capture }) => (
              <li key={sequence}>
                {instruction} <small>{elapsedMs} ms</small>
                {'point' in action && <small> · ({action.point.x}, {action.point.y}) in {action.point.width} × {action.point.height}</small>}
                {action.type === 'scroll' && <small> · {action.delta} wheel units</small>}
                {capture && <div><small>{captureLabel(capture)}</small></div>}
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
    </main>
  );
}
