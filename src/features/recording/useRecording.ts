import { useEffect, useRef, useState } from 'react';
import {
  getPersistenceStatus, listWorkflows, saveWorkflow, deleteWorkflow, loadWorkflow, onWindowCloseRequest, resolveWindowClose, requestConfirmationAttention,
  applyPackage, discardPackage, inspectPackage, exportPackage,
  cancelPdfExport, exportPdf, discoverRecordingTargets, editWorkflow, getRecordingDraft, getSessionState, onRecordingChange,
  pauseRecording, redactScreenshot, resumeRecording, startRecording, stopRecording,
} from '../../lib/ipc';
import type { LibraryEntry, PersistenceStatus } from '../../types/persistence';
import { failureFeedback, FeedbackError, localWarning, type FeedbackDetails, type FailureContext } from '../../lib/feedback';
import type { SessionSnapshot } from '../../types/foundation';
import type { SaveWorkflowText, RecordingDraft, RecordingTarget, RedactionSelection, WorkflowEdit } from '../../types/recording';

import { observeReplacement, type ReplacementAttempt } from './replacementDiscard';
import { changeText, prepareTextSave, type PendingText, type TextField } from './workflowText';

type SaveStatus = { state: 'idle' | 'saving' | 'saved' } | { state: 'failed'; feedback: FeedbackDetails };

import { IntentQueue, runWorkflowDecision, type WorkflowIntent, type WorkflowDecision } from './workflowIntent';

const controls = { pause: pauseRecording, resume: resumeRecording, stop: stopRecording };

function warn(message: string) {
  return new FeedbackError(localWarning(message));
}

export function useRecording() {
  const [session, setSession] = useState<SessionSnapshot>();
  const [review, setReview] = useState<{ revision: number; contentRevision: number; draft: RecordingDraft | null; requiresReplacement: boolean }>();
  const [intent, setIntent] = useState<WorkflowIntent>();
  const [intentStatus, setIntentStatus] = useState<PersistenceStatus>();
  const [intentProgress, setIntentProgress] = useState<string>();
  const intents = useRef(new IntentQueue());
  const [persistence, setPersistence] = useState<PersistenceStatus>();
  const [library, setLibrary] = useState<LibraryEntry[]>([]);
  const [openedWorkflow, setOpenedWorkflow] = useState(0);
  const [saveNotice, setSaveNotice] = useState('');
  const [appliedNotice, setAppliedNotice] = useState(false);
  const libraryRequest = useRef(0);
  const [targets, setTargets] = useState<RecordingTarget[]>([]);
  const [selected, select] = useState('');
  const [screenshots, setScreenshots] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pendingText, setPendingText] = useState<PendingText>();
  const [manualText, setManualText] = useState('');
  const [saveStatus, setSaveStatus] = useState<SaveStatus>({ state: 'idle' });
  const [savingToLibrary, setSavingToLibrary] = useState(false);
  const hasPendingEdits = !!pendingText || manualText.length > 0;
  const [error, setFeedback] = useState<FeedbackDetails>();
  const [connectionError, setConnectionError] = useState(false);
  const latest = useRef<SessionSnapshot>(undefined);
  const requesting = useRef(false);
  const discardAttempt = useRef<ReplacementAttempt>(undefined);
  const latestReview = useRef<Awaited<ReturnType<typeof getRecordingDraft>>>(undefined);
  const pdfJob = useRef(0);
  const pdfCancelRequested = useRef(false);
  const [pdfProgress, setPdfProgress] = useState<FeedbackDetails>();
  const [pdfRunning, setPdfRunning] = useState(false);
  const [pdfCancellable, setPdfCancellable] = useState(false);

  function accept(next: SessionSnapshot) {
    const previous = latest.current;
    if (previous && (next.revision < previous.revision ||
      (next.revision === previous.revision && ((next.actionCount ?? 0) < (previous.actionCount ?? 0) ||
        (next.contentRevision ?? 0) < (previous.contentRevision ?? 0))))) return false;
    latest.current = next;
    setSession(next);
    return true;
  }

  function setError(value?: string | FeedbackDetails) {
    setFeedback(typeof value === 'string' ? localWarning(value) : value);
  }

  useEffect(() => {
    let disposed = false;
    let reading = false;
    let draftKey = '';
    let unsubscribe: (() => void) | undefined;
    let unsubscribeClose: (() => void) | undefined;

    async function sync() {
      if (reading || disposed) return;
      reading = true;
      const healthTimer = window.setTimeout(() => {
        if (!disposed) setConnectionError(true);
      }, 2000);
      try {
        const next = await getSessionState();
        if (disposed) return;
        window.clearTimeout(healthTimer);
        setConnectionError(false);
        if (!accept(next)) return;
        const key = `${next.revision}:${next.actionCount ?? 0}:${next.contentRevision ?? 0}`;
        if (key !== draftKey) {
          try {
            const found = await getRecordingDraft();
            if (!disposed && applyReview(found)) {
              draftKey = `${found.snapshot.revision}:${found.snapshot.actionCount ?? 0}:${found.snapshot.contentRevision ?? 0}`;
            }
          } catch { /* Retry the draft independently on the next poll. */ }
        }
        try {
          const status = await getPersistenceStatus();
          if (!disposed) setPersistence((current) => !current || status.revision >= current.revision ? status : current);
        } catch { /* Library commands report errors on demand. */ }
      } catch {
        if (!disposed) setConnectionError(true);
      } finally {
        window.clearTimeout(healthTimer);
        reading = false;
      }
    }

    void sync();
    const timer = window.setInterval(sync, 400);
    void onRecordingChange(sync).then((unlisten) => {
      if (disposed) unlisten();
      else unsubscribe = unlisten;
    }).catch(() => { /* Periodic snapshots recover when subscriptions are unavailable. */ });
    void onWindowCloseRequest(() => {
      if (intents.current.offer({ type: 'close' }, requesting.current)) showConfirmation();
    }).then((unlisten) => {
      if (disposed) unlisten();
      else unsubscribeClose = unlisten;
    }).catch(() => setError({ severity: 'error', title: 'Close protection unavailable', message: 'ShowHow could not attach its window close handler.', resolution: 'Save your work before closing ShowHow.' }));
    const libraryVersion = ++libraryRequest.current;
    void listWorkflows().then((entries) => {
      if (!disposed && libraryRequest.current === libraryVersion) setLibrary(entries);
    }).catch((failure) => {
      if (!disposed && libraryRequest.current === libraryVersion) setError(failureFeedback(failure, { title: 'Could not load saved workflows', resolution: 'Choose Refresh library to try again.' }));
    });
    return () => {
      disposed = true;
      window.clearInterval(timer);
      unsubscribe?.();
      unsubscribeClose?.();
    };
  }, []);

  useEffect(() => {
    if (intent?.type !== 'close') return;
    let disposed = false;
    void getPersistenceStatus().then((status) => {
      if (!disposed && intents.current.current === intent) {
        setIntentStatus(status);
        setPersistence(status);
      }
    }).catch((failure) => { if (!disposed) setError(failureFeedback(failure, { title: 'Could not load current workflow information', resolution: 'Refresh and try again.' })); });
    return () => { disposed = true; };
  }, [intent]);

  function showConfirmation(status?: PersistenceStatus) {
    const current = intents.current.current;
    setError();
    setIntentProgress(undefined);
    setIntentStatus(status);
    setIntent(current);
    if (current) void requestConfirmationAttention(current.type === 'close').catch(() => {});
  }

  function flushConfirmation() {
    if (intents.current.flush()) showConfirmation();
  }

  async function request(operation: () => Promise<void>, context: FailureContext = { title: 'Request failed' }) {
    if (requesting.current) {
      setError('Another request is still running. Try again when it finishes.');
      return false;
    }
    requesting.current = true;
    setBusy(true);
    setError();
    try {
      await operation();
      return true;
    } catch (failure) {
      setError(failureFeedback(failure, context));
      return false;
    } finally {
      requesting.current = false;
      setBusy(false);
      flushConfirmation();
    }
  }

  function refresh() {
    return request(async () => {
      const found = await discoverRecordingTargets();
      setTargets(found);
      choose('');
    }, { title: 'Could not refresh recording windows', resolution: 'Keep the target window open and choose Refresh windows again.' });
  }

  const draftReady = !connectionError && !!session && !!review && session.revision === review.revision &&
    (session.contentRevision ?? 0) === review.contentRevision;
  const confirmation = Boolean(intent);

  function start() {
    if (selected) return requestIntent({ type: 'record', target: selected });
  }

  function openFromLibrary(id: string) {
    return requestIntent({ type: 'open', id });
  }

  const [importFeedback, setImportFeedback] = useState<FeedbackDetails>();

  function importFromPackage() {
    if (intents.current.current) return;
    return request(async () => {
      setImportFeedback({ severity: "info", title: "Open workflow package", message: "Choose a .showhow file. ShowHow validates it before asking you to import it." });
      try {
        const candidate = await inspectPackage(() => setImportFeedback({
          severity: 'info', title: 'Validating workflow package',
          message: 'Checking the file and its contents before showing the import preview.',
        }));
        setImportFeedback(undefined);
        try {
          const status = await getPersistenceStatus();
          setPersistence(status);
          if (intents.current.offer({ type: 'import', candidate })) showConfirmation(status);
          else await discardPackage(candidate.id);
        } catch (failure) {
          await discardPackage(candidate.id);
          throw failure;
        }
      } catch (failure) {
        if (!(typeof failure === 'object' && failure !== null && 'code' in failure && failure.code === 'export_cancelled')) {
          setImportFeedback(undefined);
          throw failure;
        }
        setImportFeedback({ severity: 'info', title: 'Import cancelled', message: 'The current workflow was kept.' });
      }
    }, { title: 'Could not read workflow package', resolution: 'Choose a valid .showhow package and try again.' });
  }

  function requestIntent(next: WorkflowIntent) {
    if (intents.current.current) return;
    return request(async () => {
      const status = await getPersistenceStatus();
      setPersistence(status);
      if (status.dirty || hasPendingEdits) {
        if (intents.current.offer(next)) showConfirmation(status);
      } else {
        await performIntent(next, status, false);
      }
    }, { title: next.type === 'record' ? 'Could not start recording' : 'Could not open workflow' });
  }

  async function performIntent(next: WorkflowIntent, status: PersistenceStatus, discard: boolean) {
    if (next.type === 'close') {
      await resolveWindowClose(status.revision, discard ? 'discard' : 'close');
    } else if (next.type === 'open' || next.type === 'import') {
      setPersistence(await (next.type === 'open'
        ? loadWorkflow(next.id, status.revision, discard)
        : applyPackage(next.candidate.id, status.revision, discard)));
      setOpenedWorkflow((value) => value + 1);
      if (next.type === 'import') setImportFeedback({ severity: 'success', title: 'Workflow imported', message: 'Review the new draft in Editor. Choose Save Workflow to add it to the Library.' });
      else setImportFeedback(undefined);
      discardAttempt.current = undefined;
      clearPendingText();
      try {
        applyReview(await getRecordingDraft());
      } catch {
        // Open already succeeded. The session poll will obtain the new review.
        setConnectionError(true);
      }
    } else {
      discardAttempt.current = undefined;
      const starting = await startRecording(next.target, status.revision, discard, screenshots);
      accept(starting);
      if (discard && starting.sessionId !== undefined) {
        discardAttempt.current = { sessionId: starting.sessionId, startingRevision: starting.revision };
        // A review may arrive before IPC acknowledges the start.
        if (latestReview.current) reconcileDiscard(latestReview.current);
      }
      setScreenshots(false);
    }
  }

  function resolveIntent(decision: WorkflowDecision) {
    const next = intents.current.current;
    if (!next || next !== intent || requesting.current) return;
    return request(async () => {
      setIntentProgress(decision === 'save' ? 'Saving workflow…' : decision === 'cancel' ? 'Cancelling…' : 'Checking current work…');
      try {
        await runWorkflowDecision(decision, {
          cancel: async () => {
            if (next.type === 'close') await resolveWindowClose(0, 'cancel');
            if (next.type === 'import') {
              await discardPackage(next.candidate.id);
              setImportFeedback({ severity: 'info', title: 'Import cancelled', message: 'The current workflow was kept.' });
            }
          },
          validate: async () => {
            const status = await getPersistenceStatus();
            setPersistence(status);
            setIntentStatus(status);
            if (!intentStatus || status.revision !== intentStatus.revision) {
              throw warn('The workflow state changed. Review the current choices and confirm again.');
            }
            if (decision === 'continue' && (status.dirty || hasPendingEdits)) {
              throw warn('Save or discard unsaved work before continuing.');
            }
            return status;
          },
          save: async (status) => persistCurrent(status.revision),
          perform: async (status, discard) => {
            setIntentProgress(next.type === 'record' ? 'Starting recording…' : (next.type === 'open' || next.type === 'import') ? 'Opening workflow…' : 'Closing ShowHow…');
            await performIntent(next, status, discard);
          },
        });
        intents.current.finish(next);
        setIntent(undefined);
        setIntentStatus(undefined);
      } finally {
        setIntentProgress(undefined);
      }
    }, { title: 'Could not complete workflow confirmation', resolution: 'Review the current choices before continuing.' });
  }

  function refreshLibrary() {
    return request(async () => {
      libraryRequest.current++;
      setLibrary(await listWorkflows());
    }, { title: 'Could not refresh the library', resolution: 'Choose Refresh library to try again.' });
  }

  function saveToLibrary() {
    return request(async () => {
      setSavingToLibrary(true);
      try {
        const status = await persistCurrent();
        if (status.stored) setSaveNotice('Workflow saved to the local Library.');
      } finally {
        setSavingToLibrary(false);
      }
    }, { title: 'Could not save workflow' });
  }

  function removeSaved(id: string, storedRevision: number) {
    return request(async () => {
      if (hasPendingEdits) throw warn('Apply or discard pending edits before deleting.');
      const current = await getPersistenceStatus();
      await deleteWorkflow(id, storedRevision, current.revision);
      libraryRequest.current++;
      setLibrary((entries) => entries.filter((entry) => entry.id !== id));
      try {
        setPersistence(await getPersistenceStatus());
        setLibrary(await listWorkflows());
      }
      catch (failure) { setError({ ...failureFeedback(failure, {
        title: 'Library refresh incomplete', impact: 'The workflow was deleted from the library.',
        resolution: 'Choose Refresh library to update the list.',
      }), severity: 'warning' }); }
    }, { title: 'Could not delete saved workflow' });
  }

  async function persistCurrent(expectedRevision?: number) {
    let status = await getPersistenceStatus();
    if (expectedRevision !== undefined && status.revision !== expectedRevision) {
      throw warn('The workflow changed before saving. Review and confirm again.');
    }
    if (!status.canSave || !review?.draft?.workflow) throw warn('Only a completed Idle workflow can be saved.');
    if (review.contentRevision !== status.contentRevision) throw warn('The workflow changed. Wait for it to refresh, then save again.');
    const { sessionId, workflow } = review.draft;
    const change = pendingText ? prepareTextSave(pendingText, sessionId, workflow) : undefined;
    const edits: SaveWorkflowText | undefined = manualText
      ? { ...(change ?? { type: 'saveText', instructions: [] }), manualInstruction: manualText }
      : change;
    try {
      status = await saveWorkflow(status.revision, status.contentRevision, edits);
    } catch (failure) {
      if (status.previousPixelsMayBeSensitive) {
        throw new FeedbackError(failureFeedback(failure, { title: 'Could not save workflow',
          impact: 'The previous saved file may still contain sensitive pixels.' }));
      }
      throw failure;
    }
    setPersistence(status);
    const saved = status.stored;
    if (saved) {
      const entry = { ...saved, title: edits?.title ?? workflow.title, error: null, modifiedAtMs: null };
      setLibrary((entries) => [entry, ...entries.filter((row) => row.id !== saved.id)]);
    }
    clearPendingText();
    if (intents.current.current) setIntentStatus(status);
    // Listing is independent of a successful publication.
    try {
      libraryRequest.current++;
      setLibrary(await listWorkflows());
    } catch (failure) {
      setError({ ...failureFeedback(failure, {
        title: 'Library refresh incomplete', impact: 'The workflow was saved before the refresh failed.',
        resolution: 'Choose Refresh library to update the list.',
      }), severity: 'warning' });
    }
    return status;
  }

  function choose(target: string) {
    select(target);
  }

  function control(kind: keyof typeof controls) {
    return request(async () => {
      const current = latest.current;
      if (current?.sessionId && (!connectionError || kind === 'stop')) {
        accept(await controls[kind]({ sessionId: current.sessionId, revision: current.revision }));
      } else {
        throw warn(kind === 'stop'
          ? 'The current session could not be verified. Press F9 to stop an active recording.'
          : 'Wait for recording status to reconnect before changing the session.');
      }
    }, { title: `Could not ${kind} recording`, resolution: kind === 'stop' ? 'Press F9 to stop an active recording.' : undefined });
  }

  function updateText(field: TextField, initial: string, value: string) {
    if (!review?.draft?.workflow || requesting.current) return;
    const sessionId = review.draft.sessionId;
    setPendingText((current) => changeText(current, sessionId, field, initial, value));
    setSaveStatus({ state: 'idle' });
  }

  function discardText() {
    if (!requesting.current) clearPendingText();
  }

  function clearPendingText() {
    setPendingText(undefined);
    setManualText('');
    setSaveStatus({ state: 'idle' });
  }

  function reconcileDiscard(updated: Awaited<ReturnType<typeof getRecordingDraft>>) {
    const outcome = observeReplacement(discardAttempt.current, updated.snapshot, updated.draft?.sessionId);
    if (outcome === 'wait') return;
    discardAttempt.current = undefined;
    if (outcome === 'activated') clearPendingText();
  }

  function applyReview(updated: Awaited<ReturnType<typeof getRecordingDraft>>) {
    if (!accept(updated.snapshot)) return false;
    latestReview.current = updated;
    reconcileDiscard(updated);
    setReview({ revision: updated.snapshot.revision, contentRevision: updated.snapshot.contentRevision ?? 0, draft: updated.draft, requiresReplacement: updated.requiresReplacement });
    return true;
  }

  async function saveAll() {
    if (!pendingText) return;
    if (requesting.current || session?.state !== 'idle' || !review?.draft?.workflow) {
      setSaveStatus({ state: 'failed', feedback: localWarning('Wait for a completed idle workflow and try again.', 'Could not apply changes') });
      return;
    }
    const { sessionId, workflow } = review.draft;
    setSaveStatus({ state: 'saving' });
    setError();
    requesting.current = true;
    setBusy(true);
    try {
      // Submit the displayed revision even if a background refresh is in flight.
      // Rust will either acknowledge this exact batch or report a conflict.
      const change = prepareTextSave(pendingText, sessionId, workflow);
      if (change) applyReview(await editWorkflow({ sessionId, contentRevision: review.contentRevision, edit: change }));
      setPendingText((current) => current === pendingText ? undefined : current);
      setSaveStatus({ state: 'saved' });
      setAppliedNotice(true);
    } catch (failure) {
      setSaveStatus({ state: 'failed', feedback: failureFeedback(failure, { title: 'Could not apply changes', impact: 'Pending text edits were kept.' }) });
    } finally {
      requesting.current = false;
      setBusy(false);
      flushConfirmation();
    }
  }

  function changeDraft(send: (version: { sessionId: number; contentRevision: number }) => ReturnType<typeof editWorkflow>,
    context: FailureContext) {
    if (!draftReady || session?.state !== 'idle' || !review?.draft?.workflow) {
      setError('The workflow is refreshing or unavailable. Try again when it is ready.');
      return Promise.resolve(false);
    }
    const version = { sessionId: review.draft.sessionId, contentRevision: review.contentRevision };
    return request(async () => {
      const updated = await send(version);
      applyReview(updated);
    }, context);
  }

  function edit(change: WorkflowEdit) {
    if (pendingText || (manualText && change.type !== 'addManual')) {
      setError('Save or discard your pending edits before changing the workflow.');
      return Promise.resolve(false);
    }
    return changeDraft((version) => editWorkflow({ ...version, edit: change }), { title: 'Could not edit workflow' });
  }

  function redact(stepId: number, imageId: string, selection: RedactionSelection) {
    if (hasPendingEdits) {
      setError('Save or discard your pending edits before applying redaction.');
      return Promise.resolve(false);
    }
    return changeDraft((version) => redactScreenshot({ ...version, stepId, imageId, selection, confirmed: true }),
      { title: 'Could not apply redaction', resolution: 'Check the latest screenshot before sharing it.' });
  }

  function exportWorkflowPdf() { return runExport(); }

  function exportWorkflowPackage(includeScreenshots: boolean) { return runExport(includeScreenshots); }

  function exportSavedWorkflow(entry: { id: string; revision: number }, includeScreenshots?: boolean) {
    return runExport(includeScreenshots, entry);
  }

  function runExport(includeScreenshots?: boolean, savedEntry?: { id: string; revision: number }) {
    const format = includeScreenshots === undefined ? 'PDF' : 'package';
    if (!savedEntry && hasPendingEdits) {
      setError('Save or discard your pending edits before exporting.');
      return;
    }
    if (requesting.current || session?.state !== 'idle' || persistence?.busy || confirmation ||
        (!savedEntry && (!draftReady || !review?.draft?.workflow ||
        (includeScreenshots === undefined && !review.draft.workflow.steps.length)))) {
      setError('Finish the current operation and select a workflow with exportable steps.');
      return;
    }
    const version = review?.draft ? { sessionId: review.draft.sessionId, contentRevision: review.contentRevision } : undefined;
    const id = ++pdfJob.current;
    return request(async () => {
      pdfCancelRequested.current = false;
      setPdfRunning(true);
      setPdfCancellable(false);
      setPdfProgress({ severity: 'info', title: 'Choose export destination', message: `Choose a new ${format} filename in the save dialog.` });
      try {
        const update: Parameters<typeof exportPdf>[2] = (progress) => {
          if (pdfJob.current !== id || pdfCancelRequested.current) return;
          setPdfCancellable(true);
          setPdfProgress({ severity: 'info', title: 'Export in progress', message: progress.stage === 'render'
            ? `Preparing PDF · ${progress.completed} of ${progress.total} steps`
            : `Saving ${format}…` });
        };
        const status = await getPersistenceStatus();
        const saved = savedEntry && { id: savedEntry.id, storedRevision: savedEntry.revision, revision: status.revision };
        if (includeScreenshots === undefined) {
          if (saved) await exportPdf(saved, id, update);
          else if (version) await exportPdf(version, id, update);
          else throw warn('The draft changed before export. Reopen it and try again.');
        } else {
          await exportPackage({ revision: saved ? status.revision : review?.revision ?? 0,
            contentRevision: version?.contentRevision ?? 0, includeScreenshots, saved }, id, update);
        }
        setPdfProgress({ severity: 'success', title: 'Export complete', message: `${format === 'PDF' ? 'PDF' : 'Workflow package'} saved.` });
      } catch (failure) {
        if (typeof failure === 'object' && failure !== null && 'code' in failure && failure.code === 'export_cancelled') {
          setPdfProgress({ severity: 'info', title: 'Export cancelled', message: 'The export was cancelled.', code: 'export_cancelled' });
        } else {
          setPdfProgress(undefined);
          throw failure;
        }
      } finally {
        pdfJob.current++;
        setPdfRunning(false);
        setPdfCancellable(false);
      }
    }, { title: `Could not export ${format === 'PDF' ? 'PDF' : 'workflow package'}`,
      impact: 'Export does not edit the workflow.' });
  }

  async function cancelExport() {
    const id = pdfJob.current;
    pdfCancelRequested.current = true;
    setPdfCancellable(false);
    try {
      const cancelled = await cancelPdfExport(id);
      if (pdfJob.current === id) {
        setPdfProgress({ severity: 'info', title: 'Export in progress',
          message: cancelled ? 'Waiting for the export to acknowledge cancellation.' : 'Finishing export…' });
      }
    } catch (failure) {
      if (pdfJob.current === id) {
        pdfCancelRequested.current = false;
        setPdfCancellable(true);
        setError(failureFeedback(failure, { title: 'Could not cancel export', resolution: 'Check the current export status before trying again.' }));
      }
    }
  }

  const activeReview = session?.state === 'recording' || session?.state === 'paused';
  const draft = review?.draft ?? null;
  return {
    session, draft: activeReview && draft?.sessionId !== session.sessionId ? null : draft, draftReady,
    targets, selected, select: choose, busy, error, connectionError, refresh, start, control, edit, redact,
    exportWorkflowPdf, exportWorkflowPackage, exportSavedWorkflow, importFromPackage, importFeedback,
    dismissImportFeedback: () => setImportFeedback(undefined), cancelExport, pdfRunning, pdfProgress, pdfCancellable,
    textEditor: { pendingText, saveStatus, saveAll, updateText, discardText, manualText, setManualText, hasPendingEdits },
    confirmation, intent, intentStatus, intentProgress, resolveIntent, persistence, library, saveToLibrary, savingToLibrary, openFromLibrary, refreshLibrary, removeSaved,
    dismissError: () => setError(), openedWorkflow, saveNotice,
    dismissSaveNotice: () => setSaveNotice(''), appliedNotice,
    dismissAppliedNotice: () => setAppliedNotice(false),
    screenshots, changeScreenshots: setScreenshots,
  };
}
