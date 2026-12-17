export interface RecordingTarget {
  id: string;
  displayName: string;
}

export interface SessionCommand {
  sessionId: number;
  revision: number;
}

export interface TargetPoint {
  qualification?: { profile: 'excelWorksheet' | 'windowsCalculator' | 'unknown'; dpi: number; systemDpi: number };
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
  'superseded' | 'cancelled' | 'expired'
  | 'targetIdentity' | 'targetForeground' | 'targetWindowBounds' | 'targetFrameBounds' | 'targetClientBounds' | 'targetMonitorBounds' | 'targetDpi' | 'geometryChanged' | 'indicatorIsolation' | 'xcapTarget' | 'xcapBounds' | 'frameDimensions';

export type CaptureState =
  | { status: 'pending' }
  | { status: 'removed' }
  | { status: 'captured'; imageId: string; width: number; height: number; asset: ScreenshotAssetMetadata }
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
  workflow?: WorkflowDraft;
  outcome: { status: 'complete' } | { status: 'incomplete'; error: AppError } | null;
}

export interface ScreenshotAssetMetadata {
  clickMarker?: [number, number];
  width: number;
  height: number;
  sourceWidth: number;
  sourceHeight: number;
  dpi: number;
  coordinateSpace: 'targetWindowPixels';
}

export interface WorkflowDraft {
  title: string;
  description: string;
  steps: {
    id: number;
    instruction: string;
    source: { kind: 'recorded'; sequence: number; action: Action } | { kind: 'manual' };
    capture?: CaptureState;
  }[];
}

export type SaveWorkflowText = {
  type: 'saveText';
  title?: string;
  description?: string;
  instructions: { stepId: number; instruction: string }[];
  manualInstruction?: string;
};

export type WorkflowEdit =
  | SaveWorkflowText
  | { type: 'setDetails'; title: string; description: string }
  | { type: 'setInstruction'; stepId: number; instruction: string }
  | { type: 'addManual'; instruction: string }
  | { type: 'move'; stepId: number; direction: 'up' | 'down' }
  | { type: 'delete'; stepId: number }
  | { type: 'removeScreenshot'; stepId: number };

export interface WorkflowCommand {
  sessionId: number;
  contentRevision: number;
  edit: WorkflowEdit;
}

export interface RedactionSelection {
  viewport: { width: number; height: number };
  start: { x: number; y: number };
  end: { x: number; y: number };
}

export interface RedactionCommand {
  sessionId: number;
  contentRevision: number;
  stepId: number;
  imageId: string;
  confirmed: boolean;
  selection: RedactionSelection;
}
