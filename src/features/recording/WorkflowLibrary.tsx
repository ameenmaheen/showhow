import type { useRecording } from './useRecording';
import { useEffect, useState } from 'react';
import { ConfirmationDialog } from '../../components/ConfirmationDialog';
import { Feedback } from '../../components/Feedback';
import { failureFeedback } from '../../lib/feedback';
import type { LibraryEntry } from '../../types/persistence';
import { libraryOrders, libraryRows, type LibraryOrder } from './librarySort';

export function WorkflowLibrary({ workspace, exportOnly = false }: { workspace: ReturnType<typeof useRecording>; exportOnly?: boolean }) {
  const { library, persistence, saveToLibrary, openFromLibrary, refreshLibrary, busy, confirmation, textEditor } = workspace;
  const [query, setQuery] = useState('');
  const [includeScreenshots, setIncludeScreenshots] = useState(true);
  const [order, setOrder] = useState<LibraryOrder>('newest');
  useEffect(() => {
    if (workspace.saveNotice) setQuery('');
  }, [workspace.saveNotice]);
  const [deleting, setDeleting] = useState<LibraryEntry>();
  const entries = libraryRows(library, query, order);
  const libraryBusy = busy || confirmation || persistence?.state !== 'idle' || persistence.busy;
  const deleteBlocked = libraryBusy || persistence?.dirty || textEditor.hasPendingEdits;
  return (
    <section className="panel" aria-label="Saved workflows">
      {exportOnly && <h2>Saved workflows</h2>}
      <div className="library-filters">
        <label>Search saved workflows <input type="search" value={query} onChange={(event) => setQuery(event.target.value)} /></label>
        <label>Sort by <select value={order} onChange={(event) => setOrder(event.target.value as LibraryOrder)}>
          {Object.entries(libraryOrders).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
        </select></label>
      </div>
      <p>{persistence?.dirty ? 'Workflow has unsaved changes.' : persistence?.stored ? 'Current workflow is saved on this device.' : 'Save completed workflows to open them later.'}</p>
      {persistence?.previousPixelsMayBeSensitive && <Feedback details={{ severity: 'warning', title: 'Saved version may contain sensitive pixels',
        message: 'Screenshot changes are still unsaved.', resolution: 'Choose Save Workflow before sharing the saved version.' }} />}
      {textEditor.hasPendingEdits && <Feedback details={{ severity: 'info', title: 'Editor has pending changes',
        message: 'Save Workflow applies valid pending text before writing to disk.' }} />}
      <div className="recording-controls">
        {!exportOnly && <button type="button" disabled={busy || confirmation || !persistence?.canSave}
          aria-describedby={!persistence?.canSave ? 'library-save-feedback' : undefined}
          onClick={() => void saveToLibrary()}>Save Workflow</button>}
        <button type="button" disabled={busy} onClick={() => void refreshLibrary()}>Refresh library</button>
      </div>
      {!exportOnly && !persistence?.canSave && <Feedback id="library-save-feedback" details={{ severity: 'info',
        title: 'Save Workflow is unavailable', message: 'Complete or open an editable workflow and wait for active operations to finish.' }} />}
      <p>Exports use the saved version. Review it for sensitive information before sharing.</p>
      <label><input type="checkbox" checked={includeScreenshots} disabled={!!libraryBusy}
        onChange={(event) => setIncludeScreenshots(event.target.checked)} /> Include screenshots in .showhow exports</label>
      {workspace.pdfProgress && <Feedback details={workspace.pdfProgress} actions={workspace.pdfRunning && workspace.pdfCancellable &&
        <button type="button" onClick={() => void workspace.cancelExport()}>Cancel export</button>} />}
      {!library.length && <p>No saved workflows listed. Choose Refresh library to check again.</p>}
      {!!library.length && !entries.length && <p>No matching workflows.</p>}
      {!!entries.length && (libraryBusy || (!exportOnly && deleteBlocked)) && <Feedback id="library-operation-feedback" details={{
        severity: 'info', title: libraryBusy ? 'Library actions are unavailable' : 'Delete is unavailable',
        message: libraryBusy ? 'Finish the active operation and wait for the library status to refresh.'
          : 'Save or explicitly discard current work before deleting a saved workflow.',
      }} />}
      <div className="library-rows" aria-label="Workflow records">
        {entries.map((entry) => {
          const sensitive = persistence?.previousPixelsMayBeSensitive && persistence.stored?.id === entry.id;
          return (
          <article className="library-row" key={entry.id}>
            {entry.error ? <Feedback details={failureFeedback(entry.error, {
              title: 'Saved workflow unavailable', impact: 'This record cannot be opened from the library.',
            })} announce={false} /> : <>
              <div className="library-summary"><strong>{entry.title}</strong><small>Modified {entry.modifiedAtMs == null
                ? '— unavailable' : new Date(entry.modifiedAtMs).toLocaleString()}</small></div>
              <div className="library-actions">
              <button type="button" disabled={!!libraryBusy || !!sensitive || entry.revision == null}
                aria-label={`Export PDF for ${entry.title}`}
                onClick={() => entry.revision != null && void workspace.exportSavedWorkflow({ id: entry.id, revision: entry.revision })}>Export PDF</button>
              <button type="button" disabled={!!libraryBusy || (!!sensitive && includeScreenshots) || entry.revision == null}
                aria-label={`Export .showhow for ${entry.title}`}
                onClick={() => entry.revision != null && void workspace.exportSavedWorkflow({ id: entry.id, revision: entry.revision }, includeScreenshots)}>Export .showhow</button>
              {!exportOnly && <><button type="button" disabled={busy || confirmation || persistence?.state !== 'idle' || persistence.busy}
                aria-describedby={libraryBusy ? 'library-operation-feedback' : undefined}
                onClick={() => void openFromLibrary(entry.id)}>Open Workflow</button>
              <button type="button" className="danger-action" disabled={busy || confirmation || persistence?.state !== 'idle' ||
                persistence.busy || persistence.dirty || textEditor.hasPendingEdits || entry.revision == null}
                aria-describedby={deleteBlocked ? 'library-operation-feedback' : undefined}
                onClick={() => setDeleting(entry)}>Delete</button></>}
              </div>
            </>}
          </article>
        ); })}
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
