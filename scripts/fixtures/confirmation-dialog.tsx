import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { ConfirmationDialog } from '../../src/components/ConfirmationDialog';
import { Feedback } from '../../src/components/Feedback';
import { NoticeDialog } from '../../src/components/NoticeDialog';
import '../../src/styles/app.css';

let changeBusy: (busy: boolean) => void;
function Fixture() {
  const [shown, setShown] = useState(false);
  const [busy, setBusy] = useState(false);
  const [background, setBackground] = useState(0);
  const [notice, setNotice] = useState(false);
  changeBusy = setBusy;
  return <div style={{ height: 2200 }}>
    <button id="background" style={{ position: 'fixed', top: 4, left: 4 }} onClick={() => setBackground(background + 1)}>Background {background}</button>
    <button id="open" style={{ position: 'fixed', top: 40, left: 4 }} onClick={() => setShown(true)}>Open</button>
    <button id="notice" style={{ position: 'fixed', top: 80, left: 4 }} onClick={() => setNotice(true)}>Open notice</button>
    <Feedback id="inline-feedback" details={{ severity: 'warning', title: 'Export blocked', message: 'There are pending edits.',
      resolution: 'Apply the edits before exporting.', code: 'pending_edit_conflict' }} />
    {notice && <NoticeDialog details={{ severity: 'error', title: 'Replay stopped', message: 'Input delivery was uncertain.',
      impact: 'The target may have received it.', resolution: 'Check the target before another plan.', code: 'replay_delivery' }}
      close={() => setNotice(false)} />}
    {shown && <ConfirmationDialog title="Confirm test" busy={busy} dirty ready canSave
      progress={busy ? 'Saving…' : undefined} onDecision={() => setShown(false)}>
      <p>Confirm the test choice.</p>
    </ConfirmationDialog>}
  </div>;
}
Object.assign(window, { changeBusy: (busy: boolean) => changeBusy(busy) });
createRoot(document.getElementById('root')!).render(<Fixture />);
