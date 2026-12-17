import { useEffect, useState } from 'react';
import { getScreenshotPreview } from '../../lib/ipc';
import { RedactionSurface, type RedactionControls } from './RedactionSurface';
import type { CaptureState, ScreenshotAssetMetadata } from '../../types/recording';
import { Feedback } from '../../components/Feedback';
import { failureFeedback, type FeedbackDetails } from '../../lib/feedback';

const reasons = {
  targetChanged: 'Target identity, geometry, focus or isolation could not be verified.',
  targetIdentity: 'The recording target identity could not be verified.',
  targetForeground: 'The selected window lost foreground focus or was minimized.',
  targetWindowBounds: 'The target window bounds could not be verified.',
  targetFrameBounds: 'The visible DWM frame bounds could not be verified.',
  targetClientBounds: 'The target client bounds could not be verified.',
  targetMonitorBounds: 'The target frame could not be verified within one monitor.',
  targetDpi: 'The target DPI coordinate context could not be verified.',
  geometryChanged: 'Target geometry or DPI changed before or during capture.',
  indicatorIsolation: 'The recording indicator could not be verified as a separate window.',
  xcapTarget: 'XCap could not resolve the selected window.',
  xcapBounds: 'XCap bounds did not match the verified target frame.',
  frameDimensions: 'The captured image did not match the verified target frame.',
  unavailable: 'The window capture did not return an image.',
  encoding: 'The image could not be encoded.',
  limit: 'A screenshot size or draft storage limit was reached.',
  queueFull: 'The capture worker was busy.',
  superseded: 'A newer action replaced this capture request.',
  cancelled: 'Recording paused or stopped before capture completed.',
  expired: 'Capture did not complete in the post-action window.',
} as const;

export function captureLabel(capture: CaptureState) {
  if (capture.status === 'pending') return 'Screenshot pending';
  if (capture.status === 'removed') return 'Screenshot removed';
  if (capture.status === 'captured') return 'Screenshot captured';
  return `Screenshot ${capture.status}. ${reasons[capture.reason]} [${capture.reason}]`;
}

export function CaptureFeedback({ capture }: { capture: CaptureState }) {
  if (capture.status !== 'skipped' && capture.status !== 'failed') return <p>{captureLabel(capture)}</p>;
  return <Feedback details={{
    severity: capture.status === 'failed' ? 'error' : 'warning',
    title: capture.status === 'failed' ? 'Screenshot capture failed' : 'Screenshot skipped',
    message: reasons[capture.reason],
    impact: 'The recorded action remains in the draft without a screenshot.',
    resolution: capture.reason === 'targetForeground' ? 'Keep the selected window in front when capturing future actions.' : undefined,
    code: capture.reason,
  }} />;
}

export function CapturePreview({ sessionId, imageId, close, redaction, asset }: {
  sessionId: number; imageId: string; close: () => void; redaction?: RedactionControls; asset?: ScreenshotAssetMetadata;
}) {
  const marker = asset?.clickMarker;
  const position = asset && marker && marker.every(Number.isInteger)
    && marker[0] >= 0 && marker[0] < asset.sourceWidth
    && marker[1] >= 0 && marker[1] < asset.sourceHeight
    ? { left: `${100 * (marker[0] + 0.5) / asset.sourceWidth}%`,
        top: `${100 * (marker[1] + 0.5) / asset.sourceHeight}%` }
    : undefined;
  const [showMarker, setShowMarker] = useState(true);
  const [selecting, setSelecting] = useState(false);
  const [result, setResult] = useState<{ id: string; url?: string; failure?: FeedbackDetails }>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let disposed = false;
    let url: string | undefined;
    void getScreenshotPreview(sessionId, imageId).then((bytes) => {
      if (!disposed) {
        url = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
        setResult({ id: imageId, url });
      }
    }).catch((failure) => {
      if (!disposed) setResult({ id: imageId, failure: {
        ...failureFeedback(failure, { title: 'Screenshot preview unavailable',
          fallback: 'ShowHow could not load the screenshot preview.', resolution: 'Retry the preview or reopen the current step.',
          impact: 'Redaction is unavailable until the preview loads.' }), severity: 'warning',
      } });
    });
    return () => {
      disposed = true;
      if (url) URL.revokeObjectURL(url);
    };
  }, [sessionId, imageId, attempt]);

  return <div>
    <button type="button" onClick={close}>Hide screenshot</button>
    {redaction && result?.id === imageId && result.url && !selecting && (
      <button type="button" disabled={redaction.disabled} onClick={() => setSelecting(true)}>Select redaction</button>
    )}
    {redaction?.disabled && result?.id === imageId && result.url && !selecting &&
      <Feedback details={{ severity: 'info', title: 'Redaction is unavailable',
        message: 'The screenshot must be in a ready, editable draft.', resolution: 'Finish active operations and apply or discard pending edits.' }} />}
    {result?.id !== imageId ? <p role="status">Loading screenshot</p> : result.url
      ? selecting && redaction
        ? <RedactionSurface url={result.url} controls={redaction} cancel={() => setSelecting(false)} />
        : <>
          {position && <label className="capture-marker-toggle">
            <input type="checkbox" checked={showMarker} onChange={(event) => setShowMarker(event.target.checked)} /> Show click position
          </label>}
          <div className="capture-marker-stage">
            <img className="capture-preview" src={result.url} alt="Recorded target window" />
            {position && showMarker && <span className="capture-marker" style={position} aria-hidden="true" />}
          </div>
        </>
      : result.failure && <Feedback details={result.failure} actions={<button type="button" onClick={() => {
        setResult(undefined);
        setAttempt((value) => value + 1);
      }}>Retry preview</button>} />}
  </div>;
}
