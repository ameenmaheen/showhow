import { useEffect, useRef, useState } from 'react';
import { NoticeDialog } from '../../components/NoticeDialog';
import { ConfirmationDialog } from '../../components/ConfirmationDialog';
import { approveReplay, approveReplayStep, pauseReplay,
  prepareReplay, resumeReplay } from '../../lib/ipc';
import { canApproveReplayPlan, currentReplayApproval } from './replayPolicy';

export interface ReplayApproval { planId: number; stepId: number; version: number }
export interface ReplayPlan {
  id: number;
  steps: { id: number; instruction: string; operation: { kind: 'leftClick' | 'f8' | 'manual' } |
    { kind: 'blocked'; reason: 'rightClick' | 'scroll' | 'invalidPoint' } }[];
}
export interface ReplayStatus {
  planId: number | null;
  approval: ReplayApproval | null;
  manual: boolean;
  step: ReplayPlan['steps'][number] | null;
  phase: 'idle' | 'starting' | 'waiting' | 'focusReceiver' | 'paused' | 'complete' | 'stopped';
  error: { code: string; message: string } | null;
}

const labels = {
  idle: 'Idle', starting: 'Opening controlled receiver', waiting: 'Waiting for step approval',
  focusReceiver: 'Focus the controlled receiver and release all keys and buttons',
  paused: 'Paused', complete: 'Replay complete', stopped: 'Replay stopped',
};
const blockedLabels = {
  rightClick: 'Right-click is blocked', scroll: 'Scroll is blocked', invalidPoint: 'Client coordinates are invalid',
};
function operationLabel(operation: ReplayPlan['steps'][number]['operation']) {
  if (operation.kind === 'blocked') return blockedLabels[operation.reason];
  return { leftClick: 'Left-click', f8: 'F8', manual: 'Manual checkpoint' }[operation.kind];
}

export function Replay({ draft, revision, ready, status, disconnected }: {
  draft?: number; revision: number; ready: boolean; status?: ReplayStatus; disconnected: boolean;
}) {
  const [plan, setPlan] = useState<ReplayPlan>();
  const [confirm, setConfirm] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [busy, setBusy] = useState(false);
  const handled = useRef<number | null>(null);
  const running = useRef(false);
  const version = useRef({ draft, revision });
  version.current = { draft, revision };
  const active = !!status && ['starting', 'waiting', 'focusReceiver', 'paused'].includes(status.phase);

  useEffect(() => {
    if (status?.phase === 'stopped' && status.error && handled.current !== status.planId) {
      handled.current = status.planId;
      setProblem(status.error.message + ' [' + status.error.code + ']');
    }
  }, [status]);

  useEffect(() => { setPlan(undefined); setConfirm(false); }, [draft, revision]);

  async function perform(action: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try { await action(); }
    catch (error) {
      setProblem(typeof error === 'object' && error !== null && 'message' in error
        ? String(error.message) : 'Replay could not perform the requested operation.');
    } finally {
      running.current = false;
      setBusy(false);
    }
  }

  const approval = currentReplayApproval(status, disconnected);
  const current = status?.step;
  const id = status?.planId;
  const approveEnabled = !!plan && canApproveReplayPlan(plan, status, ready);

  return <main className="workspace">
    <h1>Replay</h1>
    <p>Replay runs only in the ShowHow controlled receiver. Approve the plan and each input separately. F10 stops replay.</p>
    {!ready && !active && <p>Finish recording and use Save All Changes in Recording for pending text.
      Add or clear any unfinished manual note. Use Save Workflow if you also want a library copy.</p>}
    {disconnected && <p role="alert">Replay status unavailable. Press F10 to stop any active replay.</p>}
    <p role="status">{status && labels[status.phase]}</p>
    <button type="button" disabled={!ready || draft === undefined || active || busy || disconnected}
      onClick={() => void perform(async () => {
        if (draft === undefined) return;
        const prepared = await prepareReplay(draft, revision);
        if (version.current.draft === draft && version.current.revision === revision) setPlan(prepared);
      })}>Prepare for controlled receiver</button>
    {plan && <>
      <h2>Plan preview</h2>
      <ol>{plan.steps.map((step) => <li key={step.id} aria-current={step.id === approval?.stepId ? 'step' : undefined}>
        <strong>{operationLabel(step.operation)}</strong>
        {' · '}{step.instruction}
      </li>)}</ol>
      <button type="button" disabled={!approveEnabled || active || busy || disconnected}
        onClick={() => setConfirm(true)}>Review plan approval</button>
    </>}
    {approval && current && approval.stepId === current.id && <div>
      <p><strong>{operationLabel(current.operation)}</strong>{' · '}{current.instruction}</p>
      <button type="button" disabled={busy || disconnected}
        onClick={() => void perform(() => approveReplayStep(approval))}>
        {status?.manual ? 'Continue after manual checkpoint' : 'Approve this input'}
      </button>
    </div>}
    {active && id != null && <div className="recording-controls">
      {status?.phase === 'paused'
        ? <button type="button" disabled={busy || disconnected} onClick={() => void perform(() => resumeReplay(id))}>Resume</button>
        : <button type="button" disabled={busy || disconnected || status?.phase === 'starting'}
          onClick={() => void perform(() => pauseReplay(id))}>Pause</button>}
    </div>}
    {confirm && plan && !problem && <ConfirmationDialog title="Approve replay plan" busy={busy}
      ready={approveEnabled && !disconnected} dirty={false} canSave={false}
      onDecision={(decision) => {
        setConfirm(false);
        if (decision !== 'cancel') void perform(() => approveReplay(plan.id));
      }}>
      <p>Only the controlled receiver can receive replay input. Each executable step still requires approval.</p>
    </ConfirmationDialog>}
    {problem && <NoticeDialog title="Replay notice" message={problem} close={() => setProblem(undefined)} />}
  </main>;
}
