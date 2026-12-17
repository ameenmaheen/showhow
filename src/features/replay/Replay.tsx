import { useEffect, useRef, useState } from 'react';
import { Feedback } from '../../components/Feedback';
import { failureFeedback, type FeedbackDetails } from '../../lib/feedback';
import { ConfirmationDialog } from '../../components/ConfirmationDialog';
import { approveReplay, approveReplayStep, confirmReplayOutcome, discoverReplayTargets, pauseReplay,
  prepareReplay, resumeReplay } from '../../lib/ipc';
import { canApproveReplayPlan, currentReplayApproval, currentReplayConfirmation } from './replayPolicy';
import type { RecordingTarget, TargetPoint } from '../../types/recording';

const receiverTarget = 'showhow-controlled-receiver';
const manualTarget = 'showhow-manual-review';

export interface ReplayApproval { planId: number; stepId: number; version: number }
interface ClickValues { width: number; height: number; dpi: number | null; systemDpi: number | null }
interface ClickMismatch {
  reason: 'missingQualification' | 'unsupportedProfile' | 'differentProfile' | 'targetUnavailable' | 'clientSize' | 'dpi' | 'clientSizeAndDpi';
  recorded: ClickValues;
  current: ClickValues | null;
}
export interface ReplayPlan {
  id: number;
  steps: { id: number; instruction: string; clickMismatch?: ClickMismatch; operation: { kind: 'leftClick'; point: TargetPoint } | { kind: 'f8' | 'manual' } |
    { kind: 'blocked'; reason: 'rightClick' | 'scroll' | 'invalidPoint' } }[];
}
export interface ReplayStatus {
  planId: number | null;
  approval: ReplayApproval | null;
  confirmation: ReplayApproval | null;
  external: boolean;
  targetName?: string | null;
  outcome: 'submittedAndObserved' | 'userConfirmed' | 'failedOrUncertain' | null;
  manual: boolean;
  step: ReplayPlan['steps'][number] | null;
  phase: 'idle' | 'starting' | 'waiting' | 'focusReceiver' | 'awaitingOutcome' | 'paused' | 'complete' | 'stopped';
  error: { code: string; message: string } | null;
  clickMismatch?: ClickMismatch;
}

const labels = {
  idle: 'Idle', starting: 'Checking replay target', waiting: 'Waiting for step approval',
  focusReceiver: 'Waiting for the target and released input controls',
  awaitingOutcome: 'Input submitted and observed. Check the application outcome.',
  paused: 'Paused', complete: 'Replay complete', stopped: 'Replay stopped',
};
const blockedLabels = {
  rightClick: 'Right-click is blocked', scroll: 'Scroll is blocked', invalidPoint: 'Client coordinates are invalid',
};
const mismatchReasons: Record<ClickMismatch['reason'], string> = {
  missingQualification: 'This click has no recorded DPI qualification.',
  unsupportedProfile: 'The recorded application profile is unsupported.',
  differentProfile: 'The recorded application profile does not match the selected target.',
  targetUnavailable: 'The current target measurements could not be verified.',
  clientSize: 'The client dimensions differ.',
  dpi: 'The DPI differs.',
  clientSizeAndDpi: 'The client dimensions and DPI differ.',
};
const stopReasons: Readonly<Partial<Record<string, string>>> = {
  f10: 'The F10 emergency stop was pressed.',
  user_stop: 'Replay was stopped from ShowHow.',
  geometry_change: 'The selected window identity or geometry changed or could no longer be verified.',
  display_change: 'The display configuration changed or could not be verified.',
  focus_changed: 'The replay target lost focus during dispatch.',
  desktop_locked: 'Windows locked the desktop.',
  suspend: 'Windows suspended the session.',
  monitoring_failed: 'ShowHow could no longer verify native input monitoring.',
  unexpected_keyboard: 'Unplanned keyboard input occurred during dispatch.',
  unexpected_mouse_move: 'Unplanned mouse movement occurred during dispatch.',
  unexpected_mouse_button: 'An unplanned mouse button event occurred during dispatch.',
  unexpected_mouse_wheel: 'Unplanned scrolling occurred during dispatch.',
};

function clickMismatchMessage(mismatch: ClickMismatch) {
  const values = (value: ClickValues) => `${value.width} × ${value.height} client pixels, window DPI ${value.dpi ?? 'unknown'}, system DPI ${value.systemDpi ?? 'unknown'}`;
  return `Automatic replay unavailable. ${mismatchReasons[mismatch.reason]} Recorded: ${values(mismatch.recorded)}. Current: ${mismatch.current ? values(mismatch.current) : 'unavailable'}.`;
}
function operationLabel(operation: ReplayPlan['steps'][number]['operation']) {
  if (operation.kind === 'blocked') return blockedLabels[operation.reason];
  if (operation.kind === 'leftClick') return `Left-click at client pixel (${operation.point.x}, ${operation.point.y})`;
  return { f8: 'F8', manual: 'Manual checkpoint' }[operation.kind];
}

export function replayStopFeedback(status: ReplayStatus): FeedbackDetails | undefined {
  if (status.phase !== 'stopped' || !status.error) return undefined;
  const code = status.error.code;
  const intentional = code === 'f10' || code === 'user_stop';
  const uncertain = code.startsWith('synthetic_') || code === 'unexpected_synthetic_input' ||
    ['replay_delivery', 'replay_submit_partial', 'replay_hook_timeout', 'replay_receiver_timeout', 'replay_receiver_mismatch'].includes(code);
  const details = failureFeedback(status.error, {
    title: intentional ? 'Replay stopped' : 'Replay could not continue',
    impact: uncertain ? 'The last input may already have reached the target. ShowHow did not retry it.' : undefined,
    resolution: uncertain ? 'Check the result in the target before preparing another plan.' : undefined,
  });
  const message = Object.hasOwn(stopReasons, code) ? stopReasons[code] ?? details.message : details.message;
  return {
    ...details,
    severity: intentional ? 'info' : 'error',
    message: status.clickMismatch ? `${message} ${clickMismatchMessage(status.clickMismatch)}` : message,
  };
}

export function Replay({ draft, revision, ready, status, disconnected, onFeedback }: {
  draft?: number; revision: number; ready: boolean; status?: ReplayStatus; disconnected: boolean;
  onFeedback: (feedback: FeedbackDetails) => void;
}) {
  const [plan, setPlan] = useState<ReplayPlan>();
  const [targets, setTargets] = useState<RecordingTarget[]>();
  const [target, setTarget] = useState(receiverTarget);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  const version = useRef({ draft, revision });
  version.current = { draft, revision };
  const active = !!status && ['starting', 'waiting', 'focusReceiver', 'awaitingOutcome', 'paused'].includes(status.phase);
  const external = active ? status?.external : target !== receiverTarget && target !== manualTarget;
  const selectedName = target === receiverTarget ? 'ShowHow controlled receiver' :
    target === manualTarget ? 'Manual review' : targets?.find((entry) => entry.id === target)?.displayName;
  const targetName = active ? status?.targetName ?? 'Active replay target' : selectedName;

  useEffect(() => { setPlan(undefined); setConfirm(false); }, [draft, revision]);

  async function perform(action: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try { await action(); }
    catch (error) {
      onFeedback(failureFeedback(error, { title: 'Replay request failed', resolution: 'Check the current plan and operation status.' }));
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
  const stopFeedback = status && replayStopFeedback(status);

  return <main className="workspace">
    <h1>Replay</h1>
    <p>Approve the plan and each input separately. F10 stops replay.</p>
    <div className="recording-controls">
      <label>Replay target
        <select value={active ? 'active-target' : target}
          disabled={active || busy} onChange={(event) => {
            setTarget(event.target.value); setPlan(undefined); setConfirm(false);
          }}>
          {active && <option value="active-target">{targetName}</option>}
          <option value={manualTarget}>Manual review (no automatic input)</option>
          <option value={receiverTarget}>ShowHow controlled receiver</option>
          {targets?.map((entry) => <option value={entry.id} key={entry.id}>{entry.displayName}</option>)}
        </select>
      </label>
      <button type="button" disabled={active || busy} onClick={() => void perform(async () => {
        setPlan(undefined); setConfirm(false); setTarget(receiverTarget);
        setTargets(await discoverReplayTargets());
      })}>Find external windows</button>
    </div>
    {targets?.length === 0 && !active && <Feedback details={{ severity: 'warning', title: 'No eligible external window',
      message: 'ShowHow could not verify a supported external window.',
      resolution: 'Open one supported window and search again, or choose Manual review for an unsupported application.' }} />}
    {external && <p>Use the same application layout and display settings as the recording.
      Only qualified actions with matching recorded size and DPI can run automatically.</p>}
    {!active && target === manualTarget && <p>Use this option for unsupported applications. Follow each instruction yourself. ShowHow sends no input.</p>}
    {!ready && !active && <Feedback details={{ severity: 'info', title: 'Replay is unavailable',
      message: 'Replay needs a ready, completed workflow without pending edits.',
      resolution: 'Finish recording or open a workflow. Apply pending text with Save All Changes in Editor and add or clear any unfinished manual step.' }} />}
    {disconnected && <Feedback details={{ severity: 'warning', title: 'Replay status unavailable',
      message: 'ShowHow is retrying the status connection.', resolution: 'Press F10 if you need to stop an active replay.' }} />}
    <p role="status">{status && labels[status.phase]}</p>
    {status?.phase === 'focusReceiver' && <Feedback details={{
      severity: 'info', title: 'Switch to the selected target',
      message: 'ShowHow requests focus after you approve an input. If the window stays behind, use Alt+Tab and release all keys and buttons.',
      resolution: 'Use F10 to cancel if the target is unavailable or the wrong window opens.',
    }} />}
    {status?.outcome === 'userConfirmed' && <p>User-confirmed outcome.</p>}
    {stopFeedback && <Feedback details={stopFeedback} announce={stopFeedback.severity !== 'error'} />}
    <button type="button" disabled={!ready || draft === undefined || active || busy || disconnected}
      onClick={() => void perform(async () => {
        if (draft === undefined) return;
        const prepared = await prepareReplay(draft, revision, target);
        if (version.current.draft === draft && version.current.revision === revision) setPlan(prepared);
      })}>Prepare replay plan</button>
    {approval && current && approval.stepId === current.id && <div className="panel">
      <p><strong>{operationLabel(current.operation)}</strong>{' · '}{current.instruction}</p>
      {current.clickMismatch && <Feedback details={{ severity: 'warning', title: 'Manual checkpoint', message: clickMismatchMessage(current.clickMismatch) }} />}
      <button type="button" disabled={busy || disconnected}
        onClick={() => void perform(() => approveReplayStep(approval))}>
        {status?.manual ? 'Continue after manual checkpoint' : 'Approve this input'}
      </button>
    </div>}
    {confirmation && <div className="panel">
      <p><strong>{current?.instruction}</strong></p>
      <p>Check the result in {targetName}. If you missed it, use Alt+Tab to inspect the target and return here. Confirm only if you saw the expected outcome.</p>
      <div className="recording-controls">
        <button type="button" disabled={busy || disconnected} onClick={() =>
          void perform(() => confirmReplayOutcome(confirmation, true))}>Confirm outcome</button>
        <button type="button" disabled={busy || disconnected} onClick={() =>
          void perform(() => confirmReplayOutcome(confirmation, false))}>Outcome uncertain — stop</button>
      </div>
    </div>}
    {plan && <>
      <h2>Plan preview</h2>
      <ol className="replay-plan-steps">{plan.steps.map((step) => <li key={step.id} aria-current={step.id === approval?.stepId ? 'step' : undefined}>
        <strong>{operationLabel(step.operation)}</strong>
        {' · '}{step.instruction}
        {step.clickMismatch && <Feedback details={{ severity: 'warning', title: 'Manual checkpoint', message: clickMismatchMessage(step.clickMismatch) }} />}
      </li>)}</ol>
      {plan.steps.some((step) => step.operation.kind === 'blocked') && <Feedback details={{ severity: 'warning', title: 'Plan approval blocked',
        message: 'This plan contains unsupported actions.', resolution: 'Review each blocked step. Edit the workflow and prepare a fresh plan.' }} />}
      <button type="button" disabled={!approveEnabled || active || busy || disconnected}
        onClick={() => setConfirm(true)}>Review plan approval</button>
    </>}
    {active && id != null && <div className="recording-controls">
      {status?.phase === 'paused'
        ? <button type="button" disabled={busy || disconnected} onClick={() => void perform(() => resumeReplay(id))}>Resume</button>
        : <button type="button" disabled={busy || disconnected || status?.phase === 'starting'}
          onClick={() => void perform(() => pauseReplay(id))}>Pause</button>}
    </div>}
    {confirm && plan && <ConfirmationDialog title="Approve replay plan" busy={busy}
      ready={approveEnabled && !disconnected} dirty={false} canSave={false}
      onDecision={(decision) => {
        setConfirm(false);
        if (decision !== 'cancel') void perform(() => approveReplay(plan.id));
      }}>
      <p>Target: {targetName}. Each executable step requires approval. {external && 'Check every result before continuing.'}</p>
    </ConfirmationDialog>}
  </main>;
}
