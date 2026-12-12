import type { useRecording } from './useRecording';
import { useEffect, useState } from 'react';
import { ConfirmationDialog } from '../../components/ConfirmationDialog';
import type { LibraryEntry } from '../../types/persistence';
import { libraryOrders, libraryRows, type LibraryOrder } from './librarySort';

export function WorkflowLibrary({ workspace }: { workspace: ReturnType<typeof useRecording> }) {
  const { library, persistence, saveToLibrary, openFromLibrary, refreshLibrary, busy, confirmation, textEditor } = workspace;
  const [query, setQuery] = useState('');
  const [order, setOrder] = useState<LibraryOrder>('newest');
  useEffect(() => {
    if (workspace.saveNotice) setQuery('');
  }, [workspace.saveNotice]);
  const [deleting, setDeleting] = useState<LibraryEntry>();
  const entries = libraryRows(library, query, order);
  return (
    <section className="panel" aria-labelledby="library-heading">
      <h2 id="library-heading">Saved workflows</h2>
      <div className="library-filters">
        <label>Search saved workflows <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
        <label>Sort by <select value={order} onChange={(event) => setOrder(event.target.value as LibraryOrder)}>
          {Object.entries(libraryOrders).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
        </select></label>
      </div>
      <p>{persistence?.dirty ? 'Workflow has unsaved changes.' : persistence?.stored ? 'Current workflow is saved on this device.' : 'Save completed workflows to open them later.'}</p>
      {persistence?.previousPixelsMayBeSensitive && <p>Unsaved screenshot changes. The saved version may still contain sensitive pixels.</p>}
      {textEditor.hasPendingEdits && <p>Pending editor text. Save Workflow applies valid text before writing to disk.</p>}
      <div className="recording-controls">
        <button type="button" disabled={busy || confirmation || !persistence?.canSave}
          onClick={() => void saveToLibrary()}>Save Workflow</button>
        <button type="button" disabled={busy} onClick={() => void refreshLibrary()}>Refresh library</button>
      </div>
      {!library.length && <p>No saved workflows listed.</p>}
      {!!library.length && !entries.length && <p>No matching workflows.</p>}
      <div className="library-rows" aria-label="Workflow records">
        {entries.map((entry) => (
          <article className="library-row" key={entry.id}>
            {entry.error ? <span>{entry.id} · {entry.error.message}</span> : <>
              <div className="library-summary"><strong>{entry.title}</strong><small>Modified {entry.modifiedAtMs == null
                ? '— unavailable' : new Date(entry.modifiedAtMs).toLocaleString()}</small></div>
              <div className="library-actions">
              <button type="button" disabled={busy || confirmation || persistence?.state !== 'idle' || persistence.busy}
                onClick={() => void openFromLibrary(entry.id)}>Open Workflow</button>
              <button type="button" className="danger-action" disabled={busy || confirmation || persistence?.state !== 'idle' ||
                persistence.busy || persistence.dirty || textEditor.hasPendingEdits || entry.revision == null}
                onClick={() => setDeleting(entry)}>Delete</button>
              </div>
            </>}
          </article>
        ))}
      </div>
      {deleting && <ConfirmationDialog title="Delete saved workflow" busy={busy} ready dirty={false} canSave={false}
        onDecision={(decision) => {
          setDeleting(undefined);
          if (decision === 'continue' && deleting.revision != null) void workspace.removeSaved(deleting.id, deleting.revision);
        }}>
        <p>Delete “{deleting.title}” from the library? Any open draft stays in the editor. Exported files are unaffected.</p>
      </ConfirmationDialog>}
    </section>
  );
}
