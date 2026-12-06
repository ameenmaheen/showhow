import { useState } from 'react';
import { Home } from '../features/home/Home';
import { Recording } from '../features/recording/Recording';
import { useRecording } from '../features/recording/useRecording';

export function App() {
  const [page, setPage] = useState<'home' | 'recording'>('home');
  const recording = useRecording();
  const phase = recording.session?.state;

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
      {page === 'home' ? <Home session={recording.session} connectionError={recording.connectionError} /> : <Recording workspace={recording} />}
    </div>
  );
}
