import assert from 'node:assert/strict';
import test from 'node:test';
import { libraryRows } from '../src/features/recording/librarySort.ts';
test('sorts saved timestamps independently of revisions and filters before ordering', () => {
  const rows = [
    {id:'b',title:'Guide Beta',revision:1,modifiedAtMs:200},
    {id:'a',title:'Guide Alpha',revision:98,modifiedAtMs:100},
    {id:'c',title:'Other',revision:200,modifiedAtMs:null},
  ];
  const ids = (query, order) => libraryRows(rows, query, order).map(x => x.id);
  assert.deepEqual(ids('', 'newest'), ['b','a','c']);
  assert.deepEqual(ids('', 'oldest'), ['a','b','c']);
  assert.deepEqual(ids('GUIDE', 'ascending'), ['a','b']);
  assert.deepEqual(ids('guide', 'descending'), ['b','a']);
  assert.deepEqual(rows.map(x => x.id), ['b','a','c']);
});
