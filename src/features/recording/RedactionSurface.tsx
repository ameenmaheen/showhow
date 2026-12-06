import { useEffect, useRef, useState, type PointerEvent } from 'react';
import type { RedactionSelection } from '../../types/recording';

export interface RedactionControls {
  width: number;
  height: number;
  disabled: boolean;
  apply: (selection: RedactionSelection) => Promise<boolean>;
}

interface Point { x: number; y: number }

function imageBounds(width: number, height: number, viewport: { width: number; height: number }) {
  const scale = Math.min(viewport.width / width, viewport.height / height);
  const left = (viewport.width - width * scale) / 2;
  const top = (viewport.height - height * scale) / 2;
  return { left, top, right: left + width * scale, bottom: top + height * scale };
}

export function RedactionSurface({ url, controls, cancel }: {
  url: string; controls: RedactionControls; cancel: () => void;
}) {
  const stage = useRef<HTMLDivElement>(null);
  const drag = useRef<{ pointer: number; selection: RedactionSelection } | undefined>(undefined);
  const [selection, setSelection] = useState<RedactionSelection>();
  const [dragging, setDragging] = useState(false);

  function clear() {
    drag.current = undefined;
    setDragging(false);
    setSelection(undefined);
  }

  useEffect(() => {
    const element = stage.current;
    if (!element) return;
    let last = element.getBoundingClientRect();
    const observer = new ResizeObserver(() => {
      const next = element.getBoundingClientRect();
      if (last.width !== next.width || last.height !== next.height) clear();
      last = next;
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  function start(event: PointerEvent<HTMLDivElement>) {
    if (controls.disabled || drag.current || !event.isPrimary || event.button !== 0) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const viewport = { width: rect.width, height: rect.height };
    const point = { x: event.clientX - rect.left, y: event.clientY - rect.top };
    const { left, top, right, bottom } = imageBounds(controls.width, controls.height, viewport);
    if (point.x < left || point.x > right || point.y < top || point.y > bottom) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const next = { viewport, start: point, end: point };
    drag.current = { pointer: event.pointerId, selection: next };
    setDragging(true);
    setSelection(next);
  }

  function update(event: PointerEvent<HTMLDivElement>, finished: boolean) {
    const active = drag.current;
    if (!active || active.pointer !== event.pointerId) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const { viewport } = active.selection;
    if (controls.disabled || rect.width !== viewport.width || rect.height !== viewport.height) {
      clear();
      return;
    }
    const { left, top, right, bottom } = imageBounds(controls.width, controls.height, viewport);
    const end: Point = {
      x: Math.max(left, Math.min(right, event.clientX - rect.left)),
      y: Math.max(top, Math.min(bottom, event.clientY - rect.top)),
    };
    setSelection({ ...active.selection, end });
    if (finished) {
      drag.current = undefined;
      setDragging(false);
    }
  }

  const hasArea = selection && selection.start.x !== selection.end.x && selection.start.y !== selection.end.y;
  return (
    <div className="redaction-editor">
      <p>Drag over the area to remove. Applying redaction permanently replaces those pixels with black. There is no undo.</p>
      <div ref={stage} className="redaction-stage" onPointerDown={start}
        onPointerMove={(event) => update(event, false)} onPointerUp={(event) => update(event, true)}
        onPointerCancel={(event) => { if (drag.current?.pointer === event.pointerId) clear(); }}
        onLostPointerCapture={(event) => { if (drag.current?.pointer === event.pointerId) clear(); }}>
        <img draggable={false} src={url} alt="Screenshot for redaction" />
        {selection && <span className="redaction-selection" style={{
          left: Math.min(selection.start.x, selection.end.x),
          top: Math.min(selection.start.y, selection.end.y),
          width: Math.abs(selection.start.x - selection.end.x),
          height: Math.abs(selection.start.y - selection.end.y),
        }} />}
      </div>
      <div className="recording-controls">
        <button type="button" disabled={controls.disabled || dragging || !hasArea} onClick={() => {
          if (selection) void controls.apply(selection).then((applied) => { if (applied) cancel(); });
        }}>Apply permanent redaction</button>
        <button type="button" onClick={cancel} disabled={controls.disabled}>Cancel selection</button>
      </div>
    </div>
  );
}
