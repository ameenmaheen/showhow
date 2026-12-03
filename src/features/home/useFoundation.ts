import { useEffect, useState } from 'react';
import { getAppInfo, getPlatformCapabilities, getSessionState } from '../../lib/ipc';
import type { AppInfo, PlatformCapabilities, SessionSnapshot } from '../../types/foundation';

type FoundationView =
  | { status: 'loading' }
  | { status: 'error' }
  | { status: 'ready'; app: AppInfo; capabilities: PlatformCapabilities; session: SessionSnapshot };

export function useFoundation() {
  const [view, setView] = useState<FoundationView>({ status: 'loading' });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let active = true;

    Promise.all([getAppInfo(), getPlatformCapabilities(), getSessionState()]).then(
      ([app, capabilities, session]) => {
        if (active) setView({ status: 'ready', app, capabilities, session });
      },
      () => {
        if (active) setView({ status: 'error' });
      },
    );

    return () => {
      active = false;
    };
  }, [attempt]);

  function retry() {
    setView({ status: 'loading' });
    setAttempt((previous) => previous + 1);
  }

  return { view, retry };
}
