export type FeedbackSeverity = 'error' | 'warning' | 'info' | 'success';

export interface FeedbackDetails {
  severity: FeedbackSeverity;
  title: string;
  message: string;
  resolution?: string;
  impact?: string;
  code?: string;
}

export type FailureContext = Pick<FeedbackDetails, 'title' | 'resolution' | 'impact'> & { fallback?: string };

export class FeedbackError extends Error {
  readonly feedback: FeedbackDetails;
  constructor(feedback: FeedbackDetails) {
    super(feedback.message);
    this.feedback = feedback;
  }
}

const guidance: Readonly<Partial<Record<string, string>>> = {
  capture_unavailable: 'Turn off screenshot capture and start recording again.',
  cleanup_incomplete: 'Wait for cleanup to finish before starting another session.',
  desktop_busy: 'Stop the session in the other ShowHow window.',
  discovery_failed: 'Keep the target window open and choose Refresh windows.',
  export_destination: 'Try a different folder or filename.',
  export_exists: 'Choose a new filename.',
  export_empty: 'Add a workflow step in Editor before exporting.',
  export_text: 'Edit unsupported characters in the workflow and try again.',
  invalid_edit: 'Check the selected step and required fields, then try again.',
  invalid_redaction: 'Draw a new selection inside the screenshot and apply it.',
  invalid_state: 'Check the current session and use an available control.',
  invalid_target: 'Refresh the target list and select the window again.',
  package_candidate: 'Open the package again to start a new review.',
  pending_edit_conflict: 'Copy any edits you want to retain, then discard the pending edits before continuing.',
  preview_unavailable: 'Check the current step and reopen its screenshot if it still has one.',
  export_saved_pixels: 'Choose Save Workflow to update the Library, or export a package without screenshots.',
  replay_focus_timeout: 'Prepare a fresh plan. After approving the action, focus the selected target and release all inputs.',
  replay_stale: 'Prepare a fresh plan from the current workflow and target.',
  replay_target: 'Check the selected window and display. Prepare a fresh plan if the target is still eligible.',
  replay_unsupported: 'Review the blocked steps in the plan. Unsupported actions require manual handling outside that plan.',
  stale_session: 'Wait for the latest state, then retry the request.',
  step_limit: 'Remove a step before adding another.',
  store_busy: 'Wait for the current save, open or export to finish.',
  store_conflict: 'Open the latest saved version before trying to update it.',
  store_dirty: 'Save or explicitly discard the current work first.',
  store_sharing: 'Close the file in the other program and try again.',
  workflow_unavailable: 'Complete or open a workflow before editing.',
};

const warnings = new Set([
  'capture_unavailable', 'desktop_busy', 'export_busy', 'export_empty', 'export_exists',
  'invalid_edit', 'invalid_redaction', 'invalid_state', 'invalid_target', 'package_candidate', 'pending_edit_conflict',
  'preview_unavailable', 'replay_stale', 'replay_unsupported', 'session_busy',
  'stale_session', 'step_limit', 'store_busy', 'store_conflict', 'store_dirty', 'store_sharing',
  'workflow_unavailable',
]);

// Separate known backend messages that combine the reason with instructions.
const problemSummaries: Readonly<Partial<Record<string, string>>> = {
  capture_unavailable: 'Screenshot capture is unavailable.',
  control_timeout: 'ShowHow did not acknowledge the recording control.',
  export_empty: 'The workflow has no exportable steps.',
  export_exists: 'A file already exists at the selected destination.',
  export_destination: 'ShowHow could not write the export safely to the selected destination.',
  export_text: 'The PDF font cannot represent some workflow text.',
  invalid_redaction: 'The selection or permanent-redaction confirmation was invalid.',
  invalid_target: 'The selected window is no longer available.',
  package_candidate: 'The package review expired.',
  stale_session: 'The request refers to an older session state.',
  store_conflict: 'The saved workflow changed in another window.',
  store_dirty: 'The current workflow has unsaved work.',
  store_sharing: 'Another program is holding the saved workflow open.',
  workflow_unavailable: 'There is no completed workflow ready for editing.',
};

export function failureFeedback(error: unknown, context: FailureContext): FeedbackDetails {
  if (error instanceof FeedbackError) return error.feedback;
  // Rust AppError carries a stable code and a user-safe message. Raw IPC and
  // JavaScript exceptions can contain local paths or internal implementation details.
  const structured = typeof error === 'object' && error !== null &&
    'code' in error && typeof error.code === 'string' && /^[a-z][a-z0-9_]{0,79}$/.test(error.code) &&
    'message' in error && typeof error.message === 'string' && !!error.message.trim()
    ? { code: error.code, message: error.message } : undefined;
  const code = structured?.code;
  const summary = code && Object.hasOwn(problemSummaries, code) ? problemSummaries[code] : undefined;
  return {
    severity: code && warnings.has(code) ? 'warning' : 'error',
    title: context.title,
    message: summary ?? structured?.message ?? context.fallback ?? 'ShowHow could not complete the request.',
    resolution: code && Object.hasOwn(guidance, code) ? guidance[code] : context.resolution,
    impact: context.impact,
    code,
  };
}

export function localWarning(message: string, title = 'Action unavailable'): FeedbackDetails {
  return { severity: 'warning', title, message };
}
