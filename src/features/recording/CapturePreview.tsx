import { useEffect, useState } from 'react';
import { getScreenshotPreview } from '../../lib/ipc';
import { RedactionSurface, type RedactionControls } from './RedactionSurface';
import type { CaptureState } from '../../types/recording';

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

export function CapturePreview({ sessionId, imageId, close, redaction }: {
  sessionId: number; imageId: string; close: () => void; redaction?: RedactionControls;
}) {
  const [selecting, setSelecting] = useState(false);
  const [result, setResult] = useState<{ id: string; url?: string }>();
  useEffect(() => {
    let disposed = false;
    let url: string | undefined;
    void getScreenshotPreview(sessionId, imageId).then((bytes) => {
      if (!disposed) {
        url = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
        setResult({ id: imageId, url });
      }
    }).catch(() => {
      if (!disposed) setResult({ id: imageId });
    });
    return () => {
      disposed = true;
      if (url) URL.revokeObjectURL(url);
    };
  }, [sessionId, imageId]);

  return <div>
    <button type="button" onClick={close}>Hide screenshot</button>
    {redaction && result?.id === imageId && result.url && !selecting && (
      <button type="button" disabled={redaction.disabled} onClick={() => setSelecting(true)}>Select redaction</button>
    )}
    {result?.id !== imageId ? <p role="status">Loading screenshot</p> : result.url
      ? selecting && redaction
        ? <RedactionSurface url={result.url} controls={redaction} cancel={() => setSelecting(false)} />
        : <img className="capture-preview" src={result.url} alt="Recorded target window" />
      : <p role="status">Screenshot preview unavailable</p>}
  </div>;
}
