import { useState } from 'react';
import { ConfirmationDialog } from '../components/ConfirmationDialog';
import { Home } from '../features/home/Home';
import { Recording } from '../features/recording/Recording';
import { useRecording } from '../features/recording/useRecording';

export function App() {
  const [page, setPage] = useState<'home' | 'recording'>('home');
  const recording = useRecording();
  const phase = recording.session?.state;
  const confirmation = recording.intent;
  const status = recording.intentStatus;
  const dirty = !!status?.dirty || recording.textEditor.hasPendingEdits;

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="wordmark">ShowHow</div>
        <nav aria-label="Main navigation">
          <button type="button" aria-current={page === 'home' ? 'page' : undefined} onClick={() => setPage('home')}>Home</button>
          <button type="button" aria-current={page === 'recording' ? 'page' : undefined} onClick={() => setPage('recording')}>Recording</button>
        </nav>
        {page === 'home' && recording.textEditor.hasPendingEdits &&
          <p role="status">Unsaved changes in Recording</p>}
        {recording.connectionError && <p role="status">Session status unavailable</p>}
        {!recording.connectionError && phase && phase !== 'idle' && <p className="recording-indicator" role="status">Session · {phase}</p>}
      </aside>
      <div>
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
        {page === 'home' ? <Home session={recording.session} connectionError={recording.connectionError} /> : <Recording workspace={recording} />}
      </div>
    </div>
  );
}
