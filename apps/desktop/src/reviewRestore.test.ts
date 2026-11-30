import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { ObjectVersion, RestoreChanges, RestoreItem, RestoreOutcome, RestoreRecord } from '@durio/protocol';
import { executeRestore, restoreMayHaveChangedDisk } from './reviewRestore.ts';

const REQUEST: RestoreChanges = { batchId: 'b1', scope: 'batch', paths: [], onConflict: 'holdBatch' };
const FILE: ObjectVersion = { kind: 'file', sha256: 'a'.repeat(64), size: 3 };

const item = (path: string, outcome: RestoreItem['outcome']): RestoreItem => ({
  path,
  change: { kind: 'modified' },
  target: FILE,
  before: { state: 'read', version: FILE },
  outcome,
});

const done = (items: RestoreItem[], state: RestoreRecord['state'] = 'restored'): RestoreOutcome => ({
  outcome: 'done',
  restore: {
    id: 'r1',
    batchId: 'b1',
    scope: 'batch',
    onConflict: 'holdBatch',
    basisCheckpoint: 'cp-1',
    requestedAt: 1000,
    endedAt: 2000,
    settledAt: null,
    state,
    items,
  },
});

test('executeRestore triggers rereadGit once when any item is restored, unknown, or unrecorded (ticket 140)', async () => {
  const cases: Array<[string, RestoreOutcome]> = [
    ['restored item', done([item('a.txt', { outcome: 'restored', replaced: false })])],
    ['unknown item', done([item('a.txt', { outcome: 'unknown', detail: 'write interrupted' })], 'partial')],
    ['interrupted null item', done([item('a.txt', null)], 'interrupted')],
    [
      'partial with outsideAgentReach + restored',
      done([
        item('keep.txt', { outcome: 'outsideAgentReach' }),
        item('a.txt', { outcome: 'restored', replaced: true }),
      ]),
    ],
  ];

  for (const [label, outcome] of cases) {
    let refreshes = 0;
    let rereads = 0;
    let noticed: RestoreOutcome | undefined;
    await executeRestore(REQUEST, {
      restore: async () => outcome,
      onOutcome: (actual) => {
        noticed = actual;
      },
      refreshReviews: () => {
        refreshes += 1;
      },
      rereadGit: async () => {
        rereads += 1;
      },
      onError: (e) => assert.fail(`${label}: unexpected error ${String(e)}`),
    });
    assert.equal(noticed, outcome, label);
    assert.equal(refreshes, 1, label);
    assert.equal(rereads, 1, `${label}: rereadGit must be called once`);
  }
});

test('executeRestore does not trigger rereadGit when restore is refused, held, failed, or rejects (ticket 140)', async () => {
  const nonMutating: Array<[string, RestoreOutcome]> = [
    ['refused', { outcome: 'refused', reason: { kind: 'writerActive' } }],
    [
      'held batch with conflicts and untouched items',
      done(
        [
          item('a.txt', { outcome: 'untouched', detail: '同批有冲突' }),
          item('b.txt', { outcome: 'conflict', conflict: { kind: 'mixedSource' } }),
          item('c.txt', { outcome: 'outsideAgentReach' }),
        ],
        'held',
      ),
    ],
    ['failed before disk change', done([item('a.txt', { outcome: 'failed', detail: 'EACCES' })], 'nothingRestored')],
  ];

  for (const [label, outcome] of nonMutating) {
    assert.equal(restoreMayHaveChangedDisk(outcome), false, label);
    let refreshes = 0;
    let rereads = 0;
    await executeRestore(REQUEST, {
      restore: async () => outcome,
      onOutcome: () => {},
      refreshReviews: () => {
        refreshes += 1;
      },
      rereadGit: async () => {
        rereads += 1;
      },
      onError: (e) => assert.fail(`${label}: unexpected error ${String(e)}`),
    });
    assert.equal(refreshes, 1, label);
    assert.equal(rereads, 0, `${label}: rereadGit must not be called`);
  }

  let rereads = 0;
  let capturedError: unknown;
  await executeRestore(REQUEST, {
    restore: async () => {
      throw new Error('ipc failed');
    },
    onOutcome: () => assert.fail('onOutcome must not run on rejection'),
    refreshReviews: () => assert.fail('refreshReviews must not run on rejection'),
    rereadGit: async () => {
      rereads += 1;
    },
    onError: (e) => {
      capturedError = e;
    },
  });
  assert.equal(rereads, 0);
  assert.match(String(capturedError), /ipc failed/);
});

test('App.tsx passes rereadGit to ReviewPanel and ReviewPanel wires restore through executeRestore (ticket 140)', () => {
  const app = readFileSync(new URL('./App.tsx', import.meta.url), 'utf8');
  const reviewPanel = readFileSync(new URL('./ReviewPanel.tsx', import.meta.url), 'utf8');
  assert.match(app, /rereadGit=\{files\.control\.git\.reread\}/, 'App.tsx must pass files.control.git.reread');
  assert.match(reviewPanel, /executeRestore\(/, 'ReviewPanel must execute restores via executeRestore');
  assert.match(reviewPanel, /rereadGit,/, 'ReviewPanel must forward rereadGit to executeRestore');
});
