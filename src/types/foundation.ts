import type { AppError } from './recording';

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  architecture: string;
}

export type CapabilityStatus = 'available' | 'notImplemented' | 'unsupported' | 'unavailable';

export interface PlatformCapabilities {
  recording: CapabilityStatus;
  replay: CapabilityStatus;
  screenshotCapture: CapabilityStatus;
  redaction: CapabilityStatus;
  pdfExport: CapabilityStatus;
  workflowImport: CapabilityStatus;
}

export interface SessionSnapshot {
  state: 'idle' | 'starting' | 'recording' | 'paused' | 'stopping';
  sessionId?: number;
  actionCount?: number;
  contentRevision?: number;
  error?: AppError;
  startupFailed?: boolean;
  revision: number;
}
