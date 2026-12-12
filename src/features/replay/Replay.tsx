import { useEffect, useRef, useState } from 'react';
import { NoticeDialog } from '../../components/NoticeDialog';
import { ConfirmationDialog } from '../../components/ConfirmationDialog';
import { approveReplay, approveReplayStep, confirmReplayOutcome, discoverReplayTargets, pauseReplay,
  prepareReplay, resumeReplay } from '../../lib/ipc';
import { canApproveReplayPlan, currentReplayApproval, currentReplayConfirmation } from './replayPolicy';
import type { RecordingTarget } from '../../types/recording';

const receiverTarget = 'showhow-controlled-receiver';

export interface ReplayApproval { planId: number; stepId: number; version: number }
export interface ReplayPlan {
  id: number;
  steps: { id: number; instruction: string; operation: { kind: 'leftClick' | 'f8' | 'manual' } |
    { kind: 'blocked'; reason: 'rightClick' | 'scroll' | 'invalidPoint' } }[];
}
export interface ReplayStatus {
  planId: number | null;
  approval: ReplayApproval | null;
  confirmation: ReplayApproval | null;
  external: boolean;
  outcome: 'submittedAndObserved' | 'userConfirmed' | 'failedOrUncertain' | null;
  manual: boolean;
  step: ReplayPlan['steps'][number] | null;
  phase: 'idle' | 'starting' | 'waiting' | 'focusReceiver' | 'awaitingOutcome' | 'paused' | 'complete' | 'stopped';
  error: { code: string; message: string } | null;
}

const labels = {
  idle: 'Idle', starting: 'Checking replay target', waiting: 'Waiting for step approval',
  focusReceiver: 'Focus the selected target and release all keys and buttons',
  awaitingOutcome: 'Input submitted and observed. Check the application outcome.',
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
  const [targets, setTargets] = useState<RecordingTarget[]>();
  const [target, setTarget] = useState(receiverTarget);
  const [confirm, setConfirm] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [busy, setBusy] = useState(false);
  const handled = useRef<number | null>(null);
  const running = useRef(false);
  const version = useRef({ draft, revision });
  version.current = { draft, revision };
  const active = !!status && ['starting', 'waiting', 'focusReceiver', 'awaitingOutcome', 'paused'].includes(status.phase);
  const external = active ? status?.external : target !== receiverTarget;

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
  const confirmation = currentReplayConfirmation(status, disconnected);
  const current = status?.step;
  const id = status?.planId;
  const approveEnabled = !!plan && canApproveReplayPlan(plan, status, ready);

  return <main className="workspace">
    <h1>Replay</h1>
    <p>Approve the plan and each input separately. F10 stops replay.</p>
    <div className="recording-controls">
      <label>Replay target
        <select value={active && status?.external ? targets?.[0]?.id ?? 'active-external' : target}
          disabled={active || busy} onChange={(event) => {
            setTarget(event.target.value); setPlan(undefined); setConfirm(false);
          }}>
          <option value={receiverTarget}>ShowHow controlled receiver</option>
          {targets?.map((entry) => <option value={entry.id} key={entry.id}>{entry.displayName}</option>)}
          {active && status?.external && !targets?.length && <option value="active-external">Microsoft Excel</option>}
        </select>
      </label>
      <button type="button" disabled={active || busy} onClick={() => void perform(async () => {
        setPlan(undefined); setConfirm(false); setTarget(receiverTarget);
        setTargets(await discoverReplayTargets());
      })}>Find external windows</button>
    </div>
    {targets?.length === 0 && !active && <p>No eligible external window. Open a single standard-user Microsoft Excel workbook.</p>}
    {external && <p>Microsoft Excel worksheet only, on one monitor. F8 toggles Extend Selection. Use a blank workbook.
      Left-clicks become manual checkpoints. Check the result in Excel after every submitted input.</p>}
    {!ready && !active && <p>Finish recording and use Save All Changes in Recording for pending text.
      Add or clear any unfinished manual note. Use Save Workflow if you also want a library copy.</p>}
    {disconnected && <p role="alert">Replay status unavailable. Press F10 to stop any active replay.</p>}
    <p role="status">{status && labels[status.phase]}</p>
    {status?.outcome === 'userConfirmed' && <p>User-confirmed outcome.</p>}
    {status?.outcome === 'failedOrUncertain' && <p>Failed or uncertain outcome{status.error ? ` [${status.error.code}]` : ''}.</p>}
    <button type="button" disabled={!ready || draft === undefined || active || busy || disconnected}
      onClick={() => void perform(async () => {
        if (draft === undefined) return;
        const prepared = await prepareReplay(draft, revision, target);
        if (version.current.draft === draft && version.current.revision === revision) setPlan(prepared);
      })}>{external ? 'Prepare for Microsoft Excel' : 'Prepare for controlled receiver'}</button>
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
    {confirmation && <div className="panel">
      <p><strong>{current?.instruction}</strong></p>
      <p>Return after checking Extend Selection in Excel. Confirm only if you saw the expected outcome.</p>
      <div className="recording-controls">
        <button type="button" disabled={busy || disconnected} onClick={() =>
          void perform(() => confirmReplayOutcome(confirmation, true))}>Confirm outcome</button>
        <button type="button" disabled={busy || disconnected} onClick={() =>
          void perform(() => confirmReplayOutcome(confirmation, false))}>Outcome uncertain — stop</button>
      </div>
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
      <p>{external ? 'Replay applies only to the selected Excel worksheet. Check every result before continuing.'
        : 'Only the controlled receiver can receive inputs for this plan.'} Each executable step requires approval.</p>
    </ConfirmationDialog>}
    {problem && <NoticeDialog title="Replay notice" message={problem} close={() => setProblem(undefined)} />}
  </main>;
}
