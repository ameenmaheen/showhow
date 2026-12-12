import type { SessionSnapshot } from './foundation';
import type { AppError } from './recording';

export interface StoredVersion { id: string; revision: number }
export interface LibraryEntry {
  modifiedAtMs: number | null;
  id: string;
  title: string | null;
  revision: number | null;
  error: AppError | null;
}
export interface PersistenceStatus {
  state: SessionSnapshot['state'];
  revision: number;
  contentRevision: number;
  stored: StoredVersion | null;
  dirty: boolean;
  busy: boolean;
  canSave: boolean;
  previousPixelsMayBeSensitive: boolean;
}
