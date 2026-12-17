import { useEffect, useRef, useState } from 'react';
import { NoticeDialog } from '../components/NoticeDialog';
import { Feedback } from '../components/Feedback';
import { failureFeedback, type FeedbackDetails } from '../lib/feedback';
import { WorkflowLibrary } from '../features/recording/WorkflowLibrary';
import { cancelReplay, getReplayStatus } from '../lib/ipc';
import type { ReplayStatus } from '../features/replay/Replay';
import { ConfirmationDialog } from '../components/ConfirmationDialog';
import { Home } from '../features/home/Home';
import { Recording } from '../features/recording/Recording';
import { useRecording } from '../features/recording/useRecording';
import { Replay, replayStopFeedback } from '../features/replay/Replay';

export function App() {
  const pages = ['Home', 'Record', 'Editor', 'Library', 'Import Workflow', 'Export Workflow', 'Replay', 'Settings'] as const;
  const [page, setPage] = useState<(typeof pages)[number]>('Home');
  const recording = useRecording();
  const phase = recording.session?.state;
  const confirmation = recording.intent;
  const status = recording.intentStatus;
  const dirty = !!status?.dirty || recording.textEditor.hasPendingEdits;
  const previous = useRef(phase);
  const seenOpen = useRef(recording.openedWorkflow);
  const [replay, setReplay] = useState<ReplayStatus>();
  const [replayDisconnected, setReplayDisconnected] = useState(false);
  const [notice, setNotice] = useState<FeedbackDetails>();
  const [dismissedRecording, setDismissedRecording] = useState<string>();
  const [dismissedReplay, setDismissedReplay] = useState<number | null>();
  useEffect(() => {
    if (seenOpen.current !== recording.openedWorkflow) {
      seenOpen.current = recording.openedWorkflow;
      setPage('Editor');
    }
  }, [recording.openedWorkflow]);
  useEffect(() => {
    if (phase === 'idle' && ['recording', 'paused', 'stopping'].includes(previous.current ?? '')
      && !recording.session?.startupFailed) setPage('Editor');
    previous.current = phase;
  }, [phase, recording.session?.startupFailed]);
  useEffect(() => {
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    let healthTimer: ReturnType<typeof setTimeout>;
    async function poll() {
      healthTimer = setTimeout(() => { if (!disposed) setReplayDisconnected(true); }, 2000);
      try {
        const value = await getReplayStatus();
        if (!disposed) { setReplay(value); setReplayDisconnected(false); }
      }
      catch { if (!disposed) setReplayDisconnected(true); }
      finally {
        clearTimeout(healthTimer);
        if (!disposed) timer = setTimeout(() => void poll(), 400);
      }
    }
    void poll();
    return () => { disposed = true; clearTimeout(timer); clearTimeout(healthTimer); };
  }, []);
  const replayActive = replay && ['starting', 'waiting', 'focusReceiver', 'awaitingOutcome', 'paused'].includes(replay.phase);
  const recordingActive = phase && phase !== 'idle';
  const replayLabel = replay && {
    idle: '', starting: 'Starting replay', waiting: 'Waiting for approval',
    focusReceiver: replay.external ? `Focus ${replay.targetName ?? 'the selected window'}` : 'Focus the receiver',
    awaitingOutcome: 'Confirm replay outcome', paused: 'Replay paused', complete: 'Replay complete',
    stopped: replay.error && !['f10', 'user_stop'].includes(replay.error.code) ? 'Replay failed' : 'Replay stopped',
  }[replay.phase];
  const recordingLabel = recording.session?.error ? 'Recording failed' : phase && {
    idle: '', starting: 'Starting recording', recording: 'Recording', paused: 'Recording paused', stopping: 'Stopping recording',
  }[phase];
  const saveState = recording.textEditor.saveStatus.state;
  const saveLabel = page === 'Editor' || page === 'Library'
    ? recording.savingToLibrary ? 'Saving to library' : saveState === 'saving' ? 'Applying changes' : saveState === 'failed' ? 'Save failed'
      : recording.textEditor.hasPendingEdits ? 'Edits pending' : recording.persistence?.dirty
        ? 'Not saved to library' : recording.persistence?.stored ? 'Saved to library' : ''
    : '';
  const showReplay = replayActive || (page === 'Replay' && !!replayLabel);
  const showRecording = recordingActive || (page === 'Record' && !!recordingLabel);
  const replayFailure = replay && replayStopFeedback(replay);
  const sessionError = recording.session?.error;
  const recordingErrorKey = sessionError && `${recording.session?.revision}:${sessionError.code}`;
  const recordingFailure = sessionError && recordingErrorKey !== dismissedRecording ? {
    ...failureFeedback(sessionError, {
      title: recording.session?.startupFailed ? 'Recording could not start' : 'Recording interrupted',
      impact: recording.session?.startupFailed && recording.draft ? 'Your previous draft is still available.' : undefined,
    }), severity: 'error' as const,
  } : undefined;
  const requestFailure = notice ?? (!confirmation ? recording.error : undefined);
  const inlineFeedback = requestFailure && requestFailure.severity !== 'error' ? requestFailure : undefined;
  const modal = requestFailure?.severity === 'error' ? {
    details: requestFailure,
    close: notice ? () => setNotice(undefined) : recording.dismissError,
  } : replayFailure?.severity === 'error' && replay && dismissedReplay !== replay.planId ? {
    details: replayFailure, close: () => setDismissedReplay(replay.planId),
  } : recordingFailure ? {
    details: recordingFailure, close: () => setDismissedRecording(recordingErrorKey),
  } : undefined;
  const icons = ['\u2302', '\u25cf', '\u270e', '\u25a4', '\u2193', '\u2191', '\u25b7', '\u2699'];

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="wordmark">ShowHow</div>
        <nav aria-label="Main navigation">
          {pages.map((name, index) => <button key={name} type="button" aria-label={name} aria-current={page === name ? 'page' : undefined}
            onClick={() => setPage(name)}><span aria-hidden="true">{icons[index]}</span>{name}</button>)}
        </nav>
      </aside>
      <div className="app-content">
        {(page === 'Editor' || saveLabel || showReplay || showRecording || recording.connectionError || replayDisconnected || inlineFeedback) &&
        <header className="operation-toolbar" aria-label="Workflow actions and operation status">
          <div className="operation-badges" role="status">
            {showRecording && !recording.connectionError && <span className="operation-badge"
              data-tone={recording.session?.error || phase === 'recording' ? 'red' : 'amber'}>{recordingLabel}</span>}
            {showReplay && !replayDisconnected && <span className="operation-badge"
              data-tone={replayLabel === 'Replay failed' ? 'red' : replay?.phase === 'complete' ? 'green' : replay?.phase === 'stopped' ? 'neutral' : 'amber'}>{replayLabel}</span>}
            {recording.connectionError && <span className="operation-badge" data-tone="amber">Warning · Recording status unavailable · F9 stops</span>}
            {replayDisconnected && <span className="operation-badge" data-tone="amber">Warning · Replay status unavailable · F10 stops</span>}
            {saveLabel && <span className="operation-badge"
              data-tone={saveState === 'failed' ? 'red' : saveLabel === 'Saved to library' ? 'green' : 'amber'}>{saveLabel}</span>}
          </div>
          {page === 'Editor' && <button disabled={!recording.persistence?.canSave || recording.busy || !!confirmation}
            onClick={() => void recording.saveToLibrary()}>Save Workflow</button>}
          {page === 'Editor' && <button className="secondary-action"
            disabled={!recording.draftReady || recording.busy || !!confirmation || phase !== 'idle' || !recording.textEditor.pendingText}
            onClick={() => void recording.textEditor.saveAll()}>Save All Changes</button>}
          {page === 'Editor' && <button disabled={recording.busy || !!confirmation || !recording.draftReady ||
            !recording.draft?.workflow?.steps.length || recording.textEditor.hasPendingEdits || recording.persistence?.busy}
            onClick={() => void recording.exportWorkflowPdf()}>Export PDF</button>}
          {phase && phase !== 'idle' && phase !== 'stopping' && <button onClick={() => recording.control('stop')}>Stop recording · F9</button>}
          {replayActive && replay.planId != null && <button onClick={() => {
            if (replay.planId != null) void cancelReplay(replay.planId).catch((failure) => setNotice({
              ...failureFeedback(failure, { title: 'Could not stop replay from ShowHow', resolution: 'Press F10 to stop an active replay.' }),
              severity: 'error',
            }));
          }}>Stop replay · F10</button>}
          {inlineFeedback && <Feedback details={inlineFeedback} actions={
            <button type="button" className="secondary-action" onClick={notice ? () => setNotice(undefined) : recording.dismissError}>Dismiss</button>
          } />}
        </header>}
        {!confirmation && modal && <NoticeDialog key={modal.details.title} details={modal.details} close={modal.close} />}
        {!confirmation && !modal && recording.saveNotice && <NoticeDialog details={{ severity: 'success', title: 'Workflow saved',
          message: recording.saveNotice }} close={recording.dismissSaveNotice} />}
        {!confirmation && !modal && !recording.saveNotice && recording.appliedNotice &&
          <NoticeDialog details={{ severity: 'success', title: 'Changes applied',
            message: 'Your edits are applied to the draft. Use Save Workflow to save a copy to the Library.' }}
            close={recording.dismissAppliedNotice} />}
        {confirmation && <ConfirmationDialog
          title={confirmation.type === 'close' ? 'Close ShowHow' : confirmation.type === 'open' ? 'Open another workflow' : confirmation.type === 'import' ? 'Review workflow package' : 'Start a new recording'}
          busy={recording.busy} ready={!!status} dirty={dirty} canSave={!!status?.canSave}
          progress={recording.intentProgress ?? (!status && !recording.error ? 'Checking current work…' : undefined)}
          error={recording.error} onDecision={(decision) => void recording.resolveIntent(decision)}>
          {confirmation.type === 'import' && <p><strong>{confirmation.candidate.title}</strong><br />
            {confirmation.candidate.stepCount} steps · {confirmation.candidate.screenshotCount} screenshots. Opens as an unsaved workflow.</p>}
          <p>{dirty ? 'Save or discard your current work before continuing.' : 'Continue with this action?'}</p>
          {dirty && status && !status.canSave && <Feedback details={{ severity: 'warning', title: 'Save is unavailable',
            message: 'A completed workflow is required. Cancel this request to finish recording before saving.' }} />}
          {status?.previousPixelsMayBeSensitive &&
            <Feedback details={{ severity: 'warning', title: 'Sensitive pixels may remain',
              message: 'Discarding unsaved screenshot changes keeps the previous saved file, which may still contain sensitive pixels.' }} />}
        </ConfirmationDialog>}
        {page === 'Home' && <Home session={recording.session} connectionError={recording.connectionError} />}
        {page === 'Record' && <Recording workspace={recording} />}
        {page === 'Editor' && recording.importFeedback?.severity === 'success' && <Feedback details={recording.importFeedback}
          actions={<button type="button" onClick={recording.dismissImportFeedback}>Dismiss</button>} />}
        {page === 'Editor' && <Recording key="editor" workspace={recording} editor />}
        {page === 'Library' && <main><h1>Library</h1><WorkflowLibrary workspace={recording} /></main>}
        {page === 'Import Workflow' && <main><h1>Import Workflow</h1><section className="panel">
          <p>Open a .showhow file and review its contents. Import creates a new draft and sends no input.</p>
          <button type="button" disabled={recording.busy || !!confirmation || phase !== 'idle' || recording.persistence?.busy}
            onClick={() => void recording.importFromPackage()}>Choose .showhow file</button>
          {recording.importFeedback && <Feedback details={recording.importFeedback} />}
          {(phase !== 'idle' || recording.persistence?.busy) && <Feedback details={{ severity: 'info',
            title: 'Import is unavailable', message: 'Finish the active operation before importing.' }} />}
        </section></main>}
        {page === 'Export Workflow' && <main><h1>Export Workflow</h1><WorkflowLibrary workspace={recording} exportOnly /></main>}
        {page === 'Settings' && <main><h1>Settings</h1><section className="panel">
          <label><input type="checkbox" checked={recording.screenshots} disabled={phase !== 'idle' || recording.connectionError}
            aria-describedby={phase !== 'idle' || recording.connectionError ? 'capture-setting-feedback' : undefined}
            onChange={(event) => recording.changeScreenshots(event.target.checked)} /> Capture screenshots when recording</label>
          {(phase !== 'idle' || recording.connectionError) && <Feedback id="capture-setting-feedback" details={{ severity: 'info',
            title: 'Capture setting is locked', message: recording.connectionError || !phase
              ? 'Wait for ShowHow to verify the recording session.'
              : 'Finish the active recording before changing screenshot capture for the next session.' }} />}
          <p>Emergency controls: F9 stops recording. F10 stops replay.</p>
        </section><section className="panel" aria-labelledby="settings-about">
          <h2 id="settings-about">About ShowHow</h2>
          <p>Created by Ameen Maheen.</p>
          <p>Copyright &copy; 2026 Ameen Maheen. Licensed under the MIT License.</p>
        </section></main>}
        {page === 'Replay' && <Replay draft={recording.draft?.sessionId} status={replay} disconnected={replayDisconnected} onFeedback={setNotice}
          revision={recording.session?.contentRevision ?? 0}
          ready={recording.draftReady && recording.draft?.outcome?.status === 'complete' &&
            !recording.textEditor.hasPendingEdits && !recording.busy} />}
      </div>
    </div>
  );
}
