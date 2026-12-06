import type { useRecording } from './useRecording';

export function WorkflowLibrary({ workspace }: { workspace: ReturnType<typeof useRecording> }) {
  const { library, persistence, saveToLibrary, openFromLibrary, refreshLibrary, busy, confirmation, textEditor } = workspace;
  return (
    <section className="panel" aria-labelledby="library-heading">
      <h2 id="library-heading">Saved workflows</h2>
      <p>{persistence?.dirty ? 'Workflow has unsaved changes.' : persistence?.stored ? 'Current workflow is saved on this device.' : 'Save completed workflows to open them later.'}</p>
      {persistence?.previousPixelsMayBeSensitive && <p>Unsaved screenshot changes. The saved version may still contain sensitive pixels.</p>}
      {textEditor.hasPendingEdits && <p>Pending editor text. Save Workflow applies valid text before writing to disk.</p>}
      <div className="recording-controls">
        <button type="button" disabled={busy || confirmation || !persistence?.canSave}
          onClick={() => void saveToLibrary()}>Save Workflow</button>
        <button type="button" disabled={busy} onClick={() => void refreshLibrary()}>Refresh library</button>
      </div>
      {!library.length && <p>No saved workflows listed.</p>}
      <ul>
        {library.map((entry) => (
          <li key={entry.id}>
            {entry.error ? <span>{entry.id} · {entry.error.message}</span> : <>
              {entry.title}
              <button type="button" disabled={busy || confirmation || persistence?.state !== 'idle' || persistence.busy}
                onClick={() => void openFromLibrary(entry.id)}>Open Workflow</button>
            </>}
          </li>
        ))}
      </ul>
    </section>
  );
}
