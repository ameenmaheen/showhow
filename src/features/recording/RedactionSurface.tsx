import { useEffect, useRef, useState, type PointerEvent } from 'react';
import type { RedactionSelection } from '../../types/recording';
import { Feedback } from '../../components/Feedback';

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
  const [resized, setResized] = useState(false);
  const hadSelection = useRef(false);
  hadSelection.current = selection !== undefined;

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
      if (last.width !== next.width || last.height !== next.height) {
        if (hadSelection.current) setResized(true);
        clear();
      }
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
    setResized(false);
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
      <Feedback details={{ severity: 'warning', title: 'Permanent redaction',
        message: 'Applying redaction permanently replaces the selected pixels with black.',
        resolution: 'Drag inside the screenshot or focus it and use the arrow keys. Hold Shift to resize the selection.' }} announce={false} />
      {resized && !selection && <Feedback details={{ severity: 'warning', title: 'Selection cleared',
        message: 'The screenshot preview changed size.', resolution: 'Draw the selection again.' }} />}
      <div ref={stage} className="redaction-stage" tabIndex={controls.disabled ? -1 : 0}
        aria-label="Screenshot selection. Arrow keys move. Shift and arrow keys resize."
        onKeyDown={(event) => {
          const dx = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0;
          const dy = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0;
          if (controls.disabled || dragging || (!dx && !dy)) return;
          event.preventDefault();
          setResized(false);
          const { width, height } = event.currentTarget.getBoundingClientRect();
          const viewport = { width, height };
          const { left, top, right, bottom } = imageBounds(controls.width, controls.height, viewport);
          const sx = Math.min(selection?.start.x ?? left + (right - left) / 3, selection?.end.x ?? right);
          const sy = Math.min(selection?.start.y ?? top + (bottom - top) / 3, selection?.end.y ?? bottom);
          const ex = Math.max(selection?.start.x ?? left, selection?.end.x ?? left + (right - left) * 2 / 3);
          const ey = Math.max(selection?.start.y ?? top, selection?.end.y ?? top + (bottom - top) * 2 / 3);
          const x = Math.max(left - sx, Math.min(right - ex, dx * 8));
          const y = Math.max(top - sy, Math.min(bottom - ey, dy * 8));
          setSelection(event.shiftKey
            ? { viewport, start: { x: sx, y: sy }, end: { x: Math.max(sx, Math.min(right, ex + dx * 8)), y: Math.max(sy, Math.min(bottom, ey + dy * 8)) } }
            : { viewport, start: { x: sx + x, y: sy + y }, end: { x: ex + x, y: ey + y } });
        }} onPointerDown={start}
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
        <button type="button" disabled={controls.disabled || dragging || !hasArea}
          aria-describedby={controls.disabled || dragging || !hasArea ? 'redaction-apply-feedback' : undefined}
          onClick={() => {
          if (selection) void controls.apply(selection).then((applied) => { if (applied) cancel(); });
        }}>Apply permanent redaction</button>
        <button type="button" onClick={cancel} disabled={controls.disabled}>Cancel selection</button>
      </div>
      {(controls.disabled || dragging || !hasArea) && <Feedback id="redaction-apply-feedback" details={{
        severity: 'info', title: 'Apply redaction is unavailable',
        message: controls.disabled ? 'Wait for the draft to become editable.'
          : dragging ? 'Release the pointer to finish selecting the area.' : 'Select an area with a nonzero width and height.',
      }} />}
    </div>
  );
}
