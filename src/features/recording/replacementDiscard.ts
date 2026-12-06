import type { SessionSnapshot } from '../../types/foundation';

export interface ReplacementAttempt {
  sessionId: number;
  startingRevision: number;
}

export function observeReplacement(
  attempt: ReplacementAttempt | undefined,
  snapshot: SessionSnapshot,
  draftSessionId?: number,
): 'wait' | 'activated' | 'retired' {
  if (!attempt || snapshot.revision < attempt.startingRevision) return 'wait';
  // Only the draft created by this exact attempt proves activation, even
  // if the first observation of it arrives after the recording has stopped.
  if (draftSessionId === attempt.sessionId) return 'activated';
  if (snapshot.state === 'starting' && snapshot.sessionId === attempt.sessionId) return 'wait';
  return 'retired';
}
