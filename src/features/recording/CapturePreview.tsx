import { useEffect, useState } from 'react';
import { getScreenshotPreview } from '../../lib/ipc';
import type { CaptureState } from '../../types/recording';

const reasons = {
  targetChanged: 'Target identity, geometry, focus or isolation could not be verified.',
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
  return `Screenshot ${capture.status}. ${reasons[capture.reason]}`;
}

export function CapturePreview({ sessionId, imageId, close }: {
  sessionId: number; imageId: string; close: () => void;
}) {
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
    {result?.id !== imageId ? <p role="status">Loading screenshot</p> : result.url
      ? <img className="capture-preview" src={result.url} alt="Recorded target window" />
      : <p role="status">Screenshot preview unavailable</p>}
  </div>;
}
