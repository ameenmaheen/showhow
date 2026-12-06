import { useEffect, useRef, useState } from 'react';
import {
  cancelPdfExport, exportPdf, discoverRecordingTargets, editWorkflow, getRecordingDraft, getSessionState, onRecordingChange,
  pauseRecording, redactScreenshot, resumeRecording, startRecording, stopRecording,
} from '../../lib/ipc';
import type { SessionSnapshot } from '../../types/foundation';
import type { RecordingDraft, RecordingTarget, RedactionSelection, WorkflowEdit } from '../../types/recording';

import { changeText, prepareTextSave, type PendingText, type TextField } from './workflowText';

type SaveStatus = { state: 'idle' | 'saving' | 'saved' } | { state: 'failed'; message: string };

const controls = { pause: pauseRecording, resume: resumeRecording, stop: stopRecording };

function errorMessage(error: unknown) {
  return typeof error === 'object' && error !== null && 'message' in error &&
    typeof error.message === 'string' ? error.message : 'ShowHow could not complete the request.';
}

export function useRecording() {
  const [session, setSession] = useState<SessionSnapshot>();
  const [review, setReview] = useState<{ revision: number; contentRevision: number; draft: RecordingDraft | null; requiresReplacement: boolean }>();
  const [approval, setApproval] = useState<{ revision: number; target: string }>();
  const [targets, setTargets] = useState<RecordingTarget[]>([]);
  const [selected, select] = useState('');
  const [screenshots, setScreenshots] = useState(false);
  const [busy, setBusy] = useState(false);
  const [pendingText, setPendingText] = useState<PendingText>();
  const [manualText, setManualText] = useState('');
  const [saveStatus, setSaveStatus] = useState<SaveStatus>({ state: 'idle' });
  const hasPendingEdits = !!pendingText || manualText.length > 0;
  const [error, setError] = useState('');
  const [connectionError, setConnectionError] = useState(false);
  const latest = useRef<SessionSnapshot>(undefined);
  const requesting = useRef(false);
  const pdfJob = useRef(0);
  const pdfCancelRequested = useRef(false);
  const [pdfProgress, setPdfProgress] = useState('');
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

  useEffect(() => {
    let disposed = false;
    let reading = false;
    let draftKey = '';
    let unsubscribe: (() => void) | undefined;

    async function sync() {
      if (reading || disposed) return;
      reading = true;
      const healthTimer = window.setTimeout(() => {
        if (!disposed) setConnectionError(true);
      }, 2000);
      try {
        const next = await getSessionState();
        if (disposed || !accept(next)) return;
        const key = `${next.revision}:${next.actionCount ?? 0}:${next.contentRevision ?? 0}`;
        if (key !== draftKey) {
          const found = await getRecordingDraft();
          if (!disposed && accept(found.snapshot)) {
            setReview({ revision: found.snapshot.revision, contentRevision: found.snapshot.contentRevision ?? 0, draft: found.draft, requiresReplacement: found.requiresReplacement });
            draftKey = `${found.snapshot.revision}:${found.snapshot.actionCount ?? 0}:${found.snapshot.contentRevision ?? 0}`;
          }
        }
        if (!disposed) setConnectionError(false);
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
    return () => {
      disposed = true;
      window.clearInterval(timer);
      unsubscribe?.();
    };
  }, []);

  async function request(operation: () => Promise<void>) {
    if (requesting.current) {
      setError('Another request is still running. Try again when it finishes.');
      return false;
    }
    requesting.current = true;
    setBusy(true);
    setError('');
    try {
      await operation();
      return true;
    } catch (failure) {
      setError(errorMessage(failure));
      return false;
    } finally {
      requesting.current = false;
      setBusy(false);
    }
  }

  function refresh() {
    return request(async () => {
      const found = await discoverRecordingTargets();
      setTargets(found);
      choose('');
    });
  }

  const draftReady = !connectionError && !!session && !!review && session.revision === review.revision &&
    (session.contentRevision ?? 0) === review.contentRevision;
  const confirmation = Boolean(approval && draftReady && session?.state === 'idle' &&
    approval.revision === session.revision && approval.target === selected);

  function start() {
    if (hasPendingEdits) {
      setError('Save or discard your pending edits before starting another recording.');
      return;
    }
    const current = latest.current;
    if (!current || !selected || !review || review.revision !== current.revision || connectionError) return;
    if (review.requiresReplacement) {
      setApproval({ revision: current.revision, target: selected });
      return;
    }
    return request(async () => {
      accept(await startRecording(selected, current.revision, false, screenshots));
      setScreenshots(false);
    });
  }

  function confirmReplacement() {
    if (hasPendingEdits || !confirmation || !approval) return;
    setApproval(undefined);
    return request(async () => {
      accept(await startRecording(approval.target, approval.revision, true, screenshots));
      setScreenshots(false);
    });
  }

  function choose(target: string) {
    setApproval(undefined);
    select(target);
  }

  function control(kind: keyof typeof controls) {
    return request(async () => {
      const current = latest.current;
      if (current?.sessionId && !connectionError) {
        accept(await controls[kind]({ sessionId: current.sessionId, revision: current.revision }));
      }
    });
  }

  function updateText(field: TextField, initial: string, value: string) {
    if (!review?.draft?.workflow || requesting.current) return;
    const sessionId = review.draft.sessionId;
    setPendingText((current) => changeText(current, sessionId, field, initial, value));
    setSaveStatus({ state: 'idle' });
  }

  function discardText() {
    if (requesting.current) return;
    setPendingText(undefined);
    setManualText('');
    setSaveStatus({ state: 'idle' });
  }

  function applyReview(updated: Awaited<ReturnType<typeof editWorkflow>>) {
    if (accept(updated.snapshot)) {
      setReview({ revision: updated.snapshot.revision, contentRevision: updated.snapshot.contentRevision ?? 0, draft: updated.draft, requiresReplacement: updated.requiresReplacement });
    }
  }

  async function saveAll() {
    if (!pendingText) return;
    if (requesting.current || session?.state !== 'idle' || !review?.draft?.workflow) {
      setSaveStatus({ state: 'failed', message: 'Wait for a completed Idle workflow and try again.' });
      return;
    }
    const { sessionId, workflow } = review.draft;
    setSaveStatus({ state: 'saving' });
    setError('');
    requesting.current = true;
    setBusy(true);
    try {
      // Submit the displayed revision even if a background refresh is in flight.
      // Rust will either acknowledge this exact batch or report a conflict.
      const change = prepareTextSave(pendingText, sessionId, workflow);
      if (change) applyReview(await editWorkflow({ sessionId, contentRevision: review.contentRevision, edit: change }));
      setPendingText((current) => current === pendingText ? undefined : current);
      setSaveStatus({ state: 'saved' });
    } catch (failure) {
      setSaveStatus({ state: 'failed', message: errorMessage(failure) });
    } finally {
      requesting.current = false;
      setBusy(false);
    }
  }

  function changeDraft(send: (version: { sessionId: number; contentRevision: number }) => ReturnType<typeof editWorkflow>) {
    if (!draftReady || session?.state !== 'idle' || !review?.draft?.workflow) {
      setError('The workflow is refreshing or unavailable. Try again when it is ready.');
      return Promise.resolve(false);
    }
    const version = { sessionId: review.draft.sessionId, contentRevision: review.contentRevision };
    return request(async () => {
      const updated = await send(version);
      applyReview(updated);
    });
  }

  function edit(change: WorkflowEdit) {
    if (pendingText || (manualText && change.type !== 'addManual')) {
      setError('Save or discard your pending edits before changing the workflow.');
      return Promise.resolve(false);
    }
    return changeDraft((version) => editWorkflow({ ...version, edit: change }));
  }

  function redact(stepId: number, imageId: string, selection: RedactionSelection) {
    if (hasPendingEdits) {
      setError('Save or discard your pending edits before applying redaction.');
      return Promise.resolve(false);
    }
    return changeDraft((version) => redactScreenshot({ ...version, stepId, imageId, selection, confirmed: true }));
  }

  function exportWorkflowPdf() {
    if (hasPendingEdits) {
      setError('Save or discard your pending edits before exporting.');
      return;
    }
    if (requesting.current || !draftReady || session?.state !== 'idle' || !review?.draft?.workflow?.steps.length) return;
    const version = { sessionId: review.draft.sessionId, contentRevision: review.contentRevision };
    const id = ++pdfJob.current;
    return request(async () => {
      pdfCancelRequested.current = false;
      setPdfRunning(true);
      setPdfCancellable(false);
      setPdfProgress('Choose a new PDF filename in the save dialog.');
      try {
        await exportPdf(version, id, (progress) => {
          if (pdfJob.current !== id || pdfCancelRequested.current) return;
          setPdfCancellable(true);
          setPdfProgress(progress.stage === 'render'
            ? `Preparing PDF · ${progress.completed} of ${progress.total} steps`
            : 'Saving PDF…');
        });
        setPdfProgress('PDF saved.');
      } catch (failure) {
        if (typeof failure === 'object' && failure !== null && 'code' in failure && failure.code === 'export_cancelled') {
          setPdfProgress('PDF export cancelled.');
        } else {
          setPdfProgress('');
          throw failure;
        }
      } finally {
        pdfJob.current++;
        setPdfRunning(false);
        setPdfCancellable(false);
      }
    });
  }

  async function cancelExport() {
    const id = pdfJob.current;
    pdfCancelRequested.current = true;
    setPdfCancellable(false);
    try {
      const cancelled = await cancelPdfExport(id);
      if (pdfJob.current === id) {
        setPdfProgress(cancelled ? 'Cancelling PDF export…' : 'Finishing PDF export…');
      }
    } catch (failure) {
      if (pdfJob.current === id) {
        pdfCancelRequested.current = false;
        setPdfCancellable(true);
        setError(errorMessage(failure));
      }
    }
  }

  const activeReview = session?.state === 'recording' || session?.state === 'paused';
  const draft = review?.draft ?? null;
  return {
    session, draft: activeReview && draft?.sessionId !== session.sessionId ? null : draft, draftReady,
    targets, selected, select: choose, busy, error, connectionError, refresh, start, control, edit, redact,
    exportWorkflowPdf, cancelExport, pdfRunning, pdfProgress, pdfCancellable,
    textEditor: { pendingText, saveStatus, saveAll, updateText, discardText, manualText, setManualText, hasPendingEdits },
    confirmation, cancelReplacement: () => setApproval(undefined), confirmReplacement,
    screenshots, changeScreenshots: (enabled: boolean) => { setApproval(undefined); setScreenshots(enabled); },
  };
}
