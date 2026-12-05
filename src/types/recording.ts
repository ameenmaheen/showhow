export interface RecordingTarget {
  id: string;
  displayName: string;
}

export interface SessionCommand {
  sessionId: number;
  revision: number;
}

interface TargetPoint {
  space: 'targetClientPixels';
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Action =
  | { type: 'click'; button: 'left' | 'right'; point: TargetPoint }
  | { type: 'scroll'; axis: 'vertical' | 'horizontal'; delta: number; point: TargetPoint }
  | { type: 'shortcut'; key: 'f8' };

type CaptureReason = 'targetChanged' | 'unavailable' | 'encoding' | 'limit' | 'queueFull' |
  'superseded' | 'cancelled' | 'expired';

export type CaptureState =
  | { status: 'pending' }
  | { status: 'captured'; imageId: string; width: number; height: number }
  | { status: 'skipped' | 'failed'; reason: CaptureReason };

interface RecordedAction {
  sessionId: number;
  sequence: number;
  elapsedMs: number;
  action: Action;
  instruction: string;
  capture?: CaptureState;
}

export interface AppError {
  code: string;
  message: string;
}

export interface RecordingDraft {
  sessionId: number;
  actions: RecordedAction[];
  outcome: { status: 'complete' } | { status: 'incomplete'; error: AppError } | null;
}
