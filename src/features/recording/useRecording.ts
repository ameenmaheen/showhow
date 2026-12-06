import { useEffect, useRef, useState } from 'react';
import {
  discoverRecordingTargets, editWorkflow, getRecordingDraft, getSessionState, onRecordingChange,
  pauseRecording, redactScreenshot, resumeRecording, startRecording, stopRecording,
} from '../../lib/ipc';
import type { SessionSnapshot } from '../../types/foundation';
import type { RecordingDraft, RecordingTarget, RedactionSelection, WorkflowEdit } from '../../types/recording';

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
  const [error, setError] = useState('');
  const [connectionError, setConnectionError] = useState(false);
  const latest = useRef<SessionSnapshot>(undefined);
  const requesting = useRef(false);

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
    if (requesting.current) return false;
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
    if (!confirmation || !approval) return;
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

  function changeDraft(send: (version: { sessionId: number; contentRevision: number }) => ReturnType<typeof editWorkflow>) {
    if (!draftReady || session?.state !== 'idle' || !review?.draft?.workflow) return Promise.resolve(false);
    const version = { sessionId: review.draft.sessionId, contentRevision: review.contentRevision };
    return request(async () => {
      const updated = await send(version);
      if (accept(updated.snapshot)) {
        setReview({ revision: updated.snapshot.revision, contentRevision: updated.snapshot.contentRevision ?? 0, draft: updated.draft, requiresReplacement: updated.requiresReplacement });
      }
    });
  }

  function edit(change: WorkflowEdit) {
    return changeDraft((version) => editWorkflow({ ...version, edit: change }));
  }

  function redact(stepId: number, imageId: string, selection: RedactionSelection) {
    return changeDraft((version) => redactScreenshot({ ...version, stepId, imageId, selection, confirmed: true }));
  }

  const activeReview = session?.state === 'recording' || session?.state === 'paused';
  const draft = review?.draft ?? null;
  return {
    session, draft: activeReview && draft?.sessionId !== session.sessionId ? null : draft, draftReady,
    targets, selected, select: choose, busy, error, connectionError, refresh, start, control, edit, redact,
    confirmation, cancelReplacement: () => setApproval(undefined), confirmReplacement,
    screenshots, changeScreenshots: (enabled: boolean) => { setApproval(undefined); setScreenshots(enabled); },
  };
}
