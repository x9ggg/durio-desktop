import assert from 'node:assert/strict';
import test from 'node:test';
import type { RunPage, RunSummary } from '@durio/protocol';
import {
  EMPTY_RUN_LIST,
  NO_PICK,
  isPicked,
  nearBottom,
  pickBefore,
  pickLine,
  readNextPage,
  rereadRunList,
  selectionOf,
  togglePick,
} from './runListView.ts';

/** 宿主的键集翻页替身：`ids` 新的在前，每页 2 条，位置是 Run 在受理顺序中的序号。 */
function host(ids: string[]) {
  const position = (id: string) => ids.length - ids.indexOf(id);
  const read = async (after: number | null): Promise<RunPage> => {
    const older = ids.filter((id) => after === null || position(id) < after);
    const runs = older.slice(0, 2).map((id) => ({ id }) as RunSummary);
    return { runs, next: older.length > 2 ? position(runs[1]!.id) : null };
  };
  return { ids, read };
}

const ids = (runs: RunSummary[]) => runs.map((r) => r.id);

test('the run list reads the next page after the last one shown, and stops when nothing is older', async () => {
  const { read } = host(['r5', 'r4', 'r3', 'r2', 'r1']);
  const first = await rereadRunList(read, 1);
  assert.deepEqual(ids(first.runs), ['r5', 'r4']);
  const second = await readNextPage(first, read);
  const third = await readNextPage(second, read);
  assert.deepEqual(ids(third.runs), ['r5', 'r4', 'r3', 'r2', 'r1']);
  assert.equal(third.next, null);
  assert.equal(await readNextPage(third, read), third, 'nothing more to read');
  assert.deepEqual(EMPTY_RUN_LIST, { runs: [], next: null, pages: 0 });
});

test('a host change rereads as many pages as are shown from the top, so a new run comes first and none repeats', async () => {
  const fake = host(['r4', 'r3', 'r2', 'r1']);
  const shown = await readNextPage(await rereadRunList(fake.read, 1), fake.read);
  fake.ids.unshift('r5');
  const reread = await rereadRunList(fake.read, shown.pages);
  assert.deepEqual(ids(reread.runs), ['r5', 'r4', 'r3', 'r2']);
  assert.equal(reread.pages, 2);
  assert.deepEqual(ids((await readNextPage(reread, fake.read)).runs), ['r5', 'r4', 'r3', 'r2', 'r1']);
  assert.deepEqual(ids((await rereadRunList(fake.read, 0)).runs), ['r5', 'r4'], 'at least the first page');
});

test('scrolling to the bottom of the list asks for the next page', () => {
  assert.equal(nearBottom({ scrollTop: 0, clientHeight: 400, scrollHeight: 2000 }), false);
  assert.equal(nearBottom({ scrollTop: 1560, clientHeight: 400, scrollHeight: 2000 }), true);
  assert.equal(nearBottom({ scrollTop: 0, clientHeight: 400, scrollHeight: 300 }), true, 'a list shorter than its box');
});

test('runs are picked one by one, and choosing a date picks every run accepted before that local day', () => {
  const a = { id: 'a', acceptedAt: new Date(2026, 9, 31, 23, 59).getTime() } as RunSummary;
  const b = { id: 'b', acceptedAt: new Date(2026, 10, 1, 0, 0).getTime() } as RunSummary;
  assert.equal(selectionOf(NO_PICK), null, 'nothing chosen');
  const one = togglePick(NO_PICK, 'a');
  const two = togglePick(one, 'b');
  assert.deepEqual(selectionOf(two), { kind: 'runs', runIds: ['a', 'b'] });
  assert.deepEqual(selectionOf(togglePick(two, 'a')), { kind: 'runs', runIds: ['b'] });
  assert.deepEqual([isPicked(one, a), isPicked(one, b)], [true, false]);

  const before = pickBefore('2026-11-01');
  assert.deepEqual(selectionOf(before), { kind: 'before', before: new Date(2026, 10, 1).getTime() });
  assert.deepEqual([isPicked(before, a), isPicked(before, b)], [true, false]);
  assert.equal(pickBefore(''), NO_PICK, 'clearing the date chooses nothing');
  assert.deepEqual(
    selectionOf(togglePick(before, 'b')),
    { kind: 'runs', runIds: ['b'] },
    'picking a run leaves the date',
  );
});

test('the selection line counts the picked runs, and for a date waits for the host’s count', () => {
  assert.equal(pickLine(NO_PICK, undefined), '');
  assert.equal(pickLine(togglePick(NO_PICK, 'a'), undefined), '已选 1 个 Run');
  const before = pickBefore('2026-11-01');
  assert.equal(pickLine(before, undefined), '2026-11-01 之前的全部 Run：正在统计…');
  assert.equal(pickLine(before, 1234), '2026-11-01 之前的全部 Run：共 1234 个');
});
