import type { LibraryEntry, PersistenceStatus } from '../types/persistence';
import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import type { SaveWorkflowText, RecordingDraft, RecordingTarget, SessionCommand, WorkflowCommand, RedactionCommand } from '../types/recording';
import type { AppInfo, PlatformCapabilities, SessionSnapshot } from '../types/foundation';
import type { ReplayApproval, ReplayPlan, ReplayStatus } from '../features/replay/Replay';

export const discoverReplayTargets = () => invoke<RecordingTarget[]>('discover_replay_targets');
export const prepareReplay = (draft: number, contentRevision: number, target: string) =>
  invoke<ReplayPlan>('prepare_replay', { revision: { draft, contentRevision }, target });
export const confirmReplayOutcome = (confirmation: ReplayApproval, confirmed: boolean) =>
  invoke<void>('confirm_replay_outcome', { confirmation, confirmed });
export const approveReplay = (id: number) => invoke<void>('approve_replay', { id });
export const approveReplayStep = (approval: ReplayApproval) => invoke<void>('approve_replay_step', { approval });
export const getReplayStatus = () => invoke<ReplayStatus>('get_replay_status');
export const pauseReplay = (id: number) => invoke<void>('pause_replay', { id });
export const resumeReplay = (id: number) => invoke<void>('resume_replay', { id });
export const cancelReplay = (id: number) => invoke<void>('cancel_replay', { id });

export type PdfProgress =
  | { stage: 'render'; completed: number; total: number }
  | { stage: 'save' };

export interface SavedExport { id: string; storedRevision: number; revision: number }

export function exportPdf(
  request: { sessionId: number; contentRevision: number } | SavedExport,
  jobId: number,
  update: (progress: PdfProgress) => void,
) {
  const progress = new Channel<PdfProgress>(update);
  return invoke<void>('export_pdf', { request, jobId, progress });
}

export interface PackageReview { id: number; title: string; stepCount: number; screenshotCount: number }

export function exportPackage(
  request: { revision: number; contentRevision: number; includeScreenshots: boolean; saved?: SavedExport },
  jobId: number,
  update: (progress: PdfProgress) => void,
) {
  return invoke<void>('export_workflow', { request, jobId, progress: new Channel(update) });
}
export const inspectPackage = (update: (progress: 'validating') => void) =>
  invoke<PackageReview>('import_workflow', { progress: new Channel(update) });
export const discardPackage = (id: number) => invoke<void>('discard_package_review', { id });
export const applyPackage = (id: number, revision: number, discard: boolean) =>
  invoke<PersistenceStatus>('apply_package_review', { id, revision, discard });

export const cancelPdfExport = (jobId: number) =>
  invoke<boolean>('cancel_pdf_export', { jobId });

export const getAppInfo = () => invoke<AppInfo>('get_app_info');
export const getPlatformCapabilities = () =>
  invoke<PlatformCapabilities>('get_platform_capabilities');
export const getSessionState = () => invoke<SessionSnapshot>('get_session_state');

export const discoverRecordingTargets = () => invoke<RecordingTarget[]>('discover_recording_targets');
export const getRecordingDraft = () =>
  invoke<{ snapshot: SessionSnapshot; draft: RecordingDraft | null; requiresReplacement: boolean }>('get_recording_draft');
export const startRecording = (targetId: string, revision: number, replaceDraft: boolean, screenshots: boolean) =>
  invoke<SessionSnapshot>('start_recording', { targetId, revision, replaceDraft, screenshots });
export const getScreenshotPreview = (sessionId: number, imageId: string) =>
  invoke<ArrayBuffer>('get_screenshot_preview', { sessionId, imageId });
export const editWorkflow = (command: WorkflowCommand) =>
  invoke<{ snapshot: SessionSnapshot; draft: RecordingDraft | null; requiresReplacement: boolean }>('edit_workflow', { command });
export const redactScreenshot = (command: RedactionCommand) =>
  invoke<{ snapshot: SessionSnapshot; draft: RecordingDraft | null; requiresReplacement: boolean }>('redact_screenshot', { command });
export const pauseRecording = (command: SessionCommand) =>
  invoke<SessionSnapshot>('pause_recording', { command });
export const resumeRecording = (command: SessionCommand) =>
  invoke<SessionSnapshot>('resume_recording', { command });
export const stopRecording = (command: SessionCommand) =>
  invoke<SessionSnapshot>('stop_recording', { command });

export const getPersistenceStatus = () => invoke<PersistenceStatus>('get_persistence_status');
export const listWorkflows = () => invoke<LibraryEntry[]>('list_workflows');
export const deleteWorkflow = (id: string, storedRevision: number, revision: number) =>
  invoke<void>('delete_workflow', { id, storedRevision, revision, confirmed: true });
export const saveWorkflow = (revision: number, contentRevision: number, edit?: SaveWorkflowText) =>
  invoke<PersistenceStatus>('save_workflow', { request: { revision, contentRevision, edit } });
export const loadWorkflow = (id: string, revision: number, discard: boolean) =>
  invoke<PersistenceStatus>('load_workflow', { request: { id, revision, discard } });
export const resolveWindowClose = (revision: number, decision: 'close' | 'discard' | 'cancel') =>
  invoke<void>('resolve_window_close', { revision, decision });
export const requestConfirmationAttention = (nativeClose: boolean) =>
  invoke<void>('request_confirmation_attention', { nativeClose });
export const onWindowCloseRequest = (request: () => void) =>
  getCurrentWebview().listen('showhow:close-requested', request);

export function onRecordingChange(sync: () => void) {
  return getCurrentWebview().listen('showhow:session-changed', sync);
}
