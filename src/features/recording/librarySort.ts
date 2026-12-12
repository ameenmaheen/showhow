import type { LibraryEntry } from '../../types/persistence';

export const libraryOrders = {
  newest: 'Date Modified: newest first',
  oldest: 'Date Modified: oldest first',
  ascending: 'Name: A-Z',
  descending: 'Name: Z-A',
} as const;

export type LibraryOrder = keyof typeof libraryOrders;

export function libraryRows(entries: readonly LibraryEntry[], query: string, order: LibraryOrder) {
  const name = (entry: LibraryEntry) => entry.title ?? entry.id;
  return entries.filter((entry) => name(entry).toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()))
    .sort((a, b) => {
      const byName = name(a).localeCompare(name(b), undefined, { sensitivity: 'base' });
      const stable = a.id.localeCompare(b.id);
      if (order === 'ascending' || order === 'descending') return (order === 'ascending' ? byName : -byName) || stable;
      const x = a.modifiedAtMs;
      const y = b.modifiedAtMs;
      if (x == null || y == null) return Number(x == null) - Number(y == null) || byName || stable;
      return (order === 'newest' ? y - x : x - y) || byName || stable;
    });
}
