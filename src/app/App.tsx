import { useEffect, useRef, useState } from 'react';
import { NoticeDialog } from '../components/NoticeDialog';
import { WorkflowLibrary } from '../features/recording/WorkflowLibrary';
import { cancelReplay, getReplayStatus } from '../lib/ipc';
import type { ReplayStatus } from '../features/replay/Replay';
import { ConfirmationDialog } from '../components/ConfirmationDialog';
import { Home } from '../features/home/Home';
import { Recording } from '../features/recording/Recording';
import { useRecording } from '../features/recording/useRecording';
import { Replay } from '../features/replay/Replay';

export function App() {
  const pages = ['Home', 'Record', 'Editor', 'Library', 'Replay', 'Settings'] as const;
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
  const [notice, setNotice] = useState('');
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
    focusReceiver: replay.external ? 'Focus the selected worksheet' : 'Focus the receiver',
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
  const icons = ['⌂', '●', '✎', '▤', '▷', '⚙'];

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
        {(page === 'Editor' || saveLabel || showReplay || showRecording || recording.connectionError || replayDisconnected) &&
        <header className="operation-toolbar" aria-label="Workflow actions and operation status">
          <div className="operation-badges" role="status">
            {showRecording && !recording.connectionError && <span className="operation-badge"
              data-tone={recording.session?.error || phase === 'recording' ? 'red' : 'amber'}>{recordingLabel}</span>}
            {showReplay && !replayDisconnected && <span className="operation-badge"
              data-tone={replayLabel === 'Replay failed' ? 'red' : replay?.phase === 'complete' ? 'green' : replay?.phase === 'stopped' ? 'neutral' : 'amber'}>{replayLabel}</span>}
            {recording.connectionError && <span className="operation-badge" data-tone="amber">Recording status unavailable · F9 stops</span>}
            {replayDisconnected && <span className="operation-badge" data-tone="amber">Replay status unavailable · F10 stops</span>}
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
            if (replay.planId != null) void cancelReplay(replay.planId).catch(() => setNotice('Could not send stop. Press F10.'));
          }}>Stop replay · F10</button>}
        </header>}
        {!confirmation && (notice || recording.error) && <NoticeDialog title="ShowHow notice"
          message={notice || recording.error} close={() => { setNotice(''); recording.dismissError(); }} />}
        {!confirmation && !notice && !recording.error && recording.saveNotice && <NoticeDialog title="Workflow saved"
          message={recording.saveNotice} close={recording.dismissSaveNotice} />}
        {!confirmation && !notice && !recording.error && !recording.saveNotice && recording.appliedNotice &&
          <NoticeDialog title="Changes applied" message="Your edits are applied to the draft. Use Save Workflow to save a copy to the Library."
            close={recording.dismissAppliedNotice} />}
        {confirmation && <ConfirmationDialog
          title={confirmation.type === 'close' ? 'Close ShowHow' : confirmation.type === 'open' ? 'Open another workflow' : confirmation.type === 'import' ? 'Review workflow package' : 'Start a new recording'}
          busy={recording.busy} ready={!!status} dirty={dirty} canSave={!!status?.canSave}
          progress={recording.intentProgress ?? (!status && !recording.error ? 'Checking current work…' : undefined)}
          error={recording.error} onDecision={(decision) => void recording.resolveIntent(decision)}>
          {confirmation.type === 'import' && <p><strong>{confirmation.candidate.title}</strong><br />
            {confirmation.candidate.stepCount} steps · {confirmation.candidate.screenshotCount} screenshots. Opens as an unsaved workflow.</p>}
          <p>{dirty ? 'Save or discard your current work before continuing.' : 'Continue with this action?'}</p>
          {dirty && status && !status.canSave && <p>Save is available after a recording completes.</p>}
          {status?.previousPixelsMayBeSensitive &&
            <p>Discarding unsaved screenshot changes leaves the previous saved file, which may still contain sensitive pixels.</p>}
        </ConfirmationDialog>}
        {page === 'Home' && <Home session={recording.session} connectionError={recording.connectionError} />}
        {page === 'Record' && <Recording workspace={recording} />}
        {page === 'Editor' && <Recording key="editor" workspace={recording} editor />}
        {page === 'Library' && <main><h1>Library</h1><WorkflowLibrary workspace={recording} /></main>}
        {page === 'Settings' && <main><h1>Settings</h1><section className="panel">
          <label><input type="checkbox" checked={recording.screenshots} disabled={phase !== 'idle'}
            onChange={(event) => recording.changeScreenshots(event.target.checked)} /> Capture screenshots when recording</label>
          <p>Emergency controls: F9 stops recording. F10 stops replay.</p>
        </section></main>}
        {page === 'Replay' && <Replay draft={recording.draft?.sessionId} status={replay} disconnected={replayDisconnected}
          revision={recording.session?.contentRevision ?? 0}
          ready={recording.draftReady && recording.draft?.outcome?.status === 'complete' &&
            !recording.textEditor.hasPendingEdits && !recording.busy} />}
      </div>
    </div>
  );
}
