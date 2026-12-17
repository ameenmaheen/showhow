import { useEffect, useId, useRef } from 'react';
import type { FeedbackDetails } from '../lib/feedback';
import { Feedback } from './Feedback';

export function NoticeDialog({ details, close }: { details: FeedbackDetails; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const ok = useRef<HTMLButtonElement>(null);
  const heading = useId();
  const description = useId();
  useEffect(() => {
    const element = dialog.current;
    const previous = document.activeElement;
    element?.showModal();
    ok.current?.focus({ preventScroll: true });
    return () => {
      element?.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  }, []);
  return <dialog ref={dialog} className="confirmation-dialog" aria-labelledby={heading} aria-describedby={description}
    onCancel={(event) => { event.preventDefault(); close(); }}>
    <h2 id={heading}>{details.title}</h2>
    <Feedback id={description} details={details} announce={false} showTitle={false} />
    <button ref={ok} type="button" onClick={close}>OK</button>
  </dialog>;
}
