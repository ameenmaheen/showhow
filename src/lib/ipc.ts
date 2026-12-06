import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import type { RecordingDraft, RecordingTarget, SessionCommand, WorkflowCommand, RedactionCommand } from '../types/recording';
import type { AppInfo, PlatformCapabilities, SessionSnapshot } from '../types/foundation';

export type PdfProgress =
  | { stage: 'render'; completed: number; total: number }
  | { stage: 'save' };

export function exportPdf(
  request: { sessionId: number; contentRevision: number },
  jobId: number,
  update: (progress: PdfProgress) => void,
) {
  const progress = new Channel<PdfProgress>(update);
  return invoke<void>('export_pdf', { request, jobId, progress });
}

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

export function onRecordingChange(sync: () => void) {
  return getCurrentWebview().listen('showhow:session-changed', sync);
}
