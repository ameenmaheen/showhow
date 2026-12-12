import { useEffect, useId, useRef } from 'react';

export function NoticeDialog({ title, message, close }: { title: string; message: string; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const heading = useId();
  const details = useId();
  useEffect(() => {
    const element = dialog.current;
    const previous = document.activeElement;
    element?.showModal();
    return () => {
      element?.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  }, []);
  return <dialog ref={dialog} className="confirmation-dialog" aria-labelledby={heading} aria-describedby={details}
    onCancel={(event) => { event.preventDefault(); close(); }}>
    <h2 id={heading}>{title}</h2>
    <p id={details}>{message}</p>
    <button type="button" onClick={close}>OK</button>
  </dialog>;
}
