import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { ConfirmationDialog } from '../../src/components/ConfirmationDialog';
import '../../src/styles/app.css';

let changeBusy: (busy: boolean) => void;
function Fixture() {
  const [shown, setShown] = useState(false);
  const [busy, setBusy] = useState(false);
  const [background, setBackground] = useState(0);
  changeBusy = setBusy;
  return <div style={{ height: 2200 }}>
    <button id="background" style={{ position: 'fixed', top: 4, left: 4 }} onClick={() => setBackground(background + 1)}>Background {background}</button>
    <button id="open" style={{ position: 'fixed', top: 40, left: 4 }} onClick={() => setShown(true)}>Open</button>
    {shown && <ConfirmationDialog title="Confirm test" busy={busy} dirty ready canSave
      progress={busy ? 'Saving…' : undefined} onDecision={() => setShown(false)}>
      <p>Confirm the test choice.</p>
    </ConfirmationDialog>}
  </div>;
}
Object.assign(window, { changeBusy: (busy: boolean) => changeBusy(busy) });
createRoot(document.getElementById('root')!).render(<Fixture />);
