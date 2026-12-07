import { useState } from 'react';
import { CapturePreview, captureLabel } from './CapturePreview';
import { WorkflowLibrary } from './WorkflowLibrary';
import { WorkflowEditor } from './WorkflowEditor';
import type { useRecording } from './useRecording';

export function Recording({ workspace }: { workspace: ReturnType<typeof useRecording> }) {
  const { session, draft, targets, selected, select, busy, error, connectionError,
    refresh, start, control, draftReady, confirmation,
    screenshots, changeScreenshots, edit, redact,
    exportWorkflowPdf, exportWorkflowPackage, importFromPackage, cancelExport, pdfRunning, pdfProgress, pdfCancellable, textEditor } = workspace;
  const [openImage, setOpenImage] = useState<{ session: number; id: string }>();
  const [includeScreenshots, setIncludeScreenshots] = useState(true);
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
          <button type="button" disabled={busy || !selected || phase !== 'idle' || !draftReady || confirmation} onClick={start}>Start recording</button>
        </div>
        <p>
          <label><input type="checkbox" checked={screenshots} disabled={busy || phase !== 'idle'}
            aria-describedby="capture-privacy" onChange={(event) => changeScreenshots(event.target.checked)} />
            Capture screenshots after recorded actions
          </label>
        </p>
        <p id="capture-privacy">Screenshots may contain sensitive information. Review them before sharing. Screenshots stay in memory until you save the workflow to the local library.</p>

      </section>
      <section className="panel" aria-labelledby="recording-session-heading">
        <h2 id="recording-session-heading">Session</h2>
        <p role="status">{connectionError ? 'Status unavailable' : <><span className="session">{phase ?? 'Loading'}</span>{phase && phase !== 'idle' && ` · ${session?.actionCount ?? 0} accepted actions`}</>}</p>
        {phase === 'starting' && <p>Preparing the selected window. Wait for Recording before sending input.</p>}
        {phase === 'recording' && <p>Switch to the selected external window. Input is accepted only while that window is in front.</p>}
        {phase === 'idle' && !session?.startupFailed && draft?.outcome?.status === 'complete' &&
          !workspace.persistence?.stored && <p>{draft.actions.length ? `Last recording accepted ${draft.actions.length} actions.` : 'No actions were captured. Start again, wait for Recording, then focus the selected window and press F8.'}</p>}
        <p>F6 pauses, F7 resumes, F9 stops. F8 is the only recorded key. Use these shortcuts without modifiers.</p>
        <div className="recording-controls">
          {phase === 'paused'
            ? <button type="button" disabled={busy} onClick={() => control('resume')}>Resume</button>
            : <button type="button" disabled={busy || phase !== 'recording'} onClick={() => control('pause')}>Pause</button>}
          <button type="button" disabled={busy || !phase || phase === 'idle' || phase === 'stopping'} onClick={() => control('stop')}>Stop</button>
        </div>
        {error && <p role="alert">{error}</p>}
        {session?.error && <p role="alert">{session.startupFailed
          ? `Recording could not start. ${session.error.message} Your previous work is still available.`
          : session.error.message}</p>}
        {connectionError && <p role="alert">Connection interrupted. Retrying. Use F9 to stop an active session.</p>}
      </section>
      <WorkflowLibrary workspace={workspace} />
      <section className="panel" aria-labelledby="package-heading">
        <h2 id="package-heading">Portable workflow packages</h2>
        <p>Packages contain workflow actions and instructions. Review screenshots before sharing.</p>
        <label><input type="checkbox" checked={includeScreenshots} disabled={busy || confirmation}
          onChange={(event) => setIncludeScreenshots(event.target.checked)} /> Include screenshots</label>
        <div className="recording-controls">
          <button type="button" disabled={busy || confirmation || phase !== 'idle'}
            onClick={() => void importFromPackage()}>Import .showhow</button>
          <button type="button" disabled={busy || confirmation || phase !== 'idle' || !draftReady || !draft?.workflow || textEditor.hasPendingEdits}
            onClick={() => void exportWorkflowPackage(includeScreenshots)}>Export .showhow</button>
        </div>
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
