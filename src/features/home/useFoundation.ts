import { useEffect, useState } from 'react';
import { getAppInfo, getPlatformCapabilities } from '../../lib/ipc';
import type { AppInfo, PlatformCapabilities } from '../../types/foundation';

type FoundationView =
  | { status: 'loading' }
  | { status: 'error' }
  | { status: 'ready'; app: AppInfo; capabilities: PlatformCapabilities };

export function useFoundation() {
  const [view, setView] = useState<FoundationView>({ status: 'loading' });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let active = true;

    Promise.all([getAppInfo(), getPlatformCapabilities()]).then(
      ([app, capabilities]) => {
        if (active) setView({ status: 'ready', app, capabilities });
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
