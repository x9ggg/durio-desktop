// Behaviour tests for the pure helpers that turn raw observations into recorded facts.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { classifyFsError, summarizeWatch } from './facts.js';

test('classifyFsError maps Rust io::Error text to errno codes', () => {
  assert.deepEqual(classifyFsError('Operation not permitted (os error 1)'), { code: 'EPERM', errno: 1 });
  assert.deepEqual(classifyFsError('Permission denied (os error 13)'), { code: 'EACCES', errno: 13 });
  assert.deepEqual(classifyFsError('No such file or directory (os error 2)'), { code: 'ENOENT', errno: 2 });
});

test('classifyFsError recognises the Tauri fs plugin scope refusal', () => {
  const msg = 'forbidden path: /Users/x/dir, maybe it is not allowed on the scope for `allow-read-dir` permission in your capability file';
  assert.deepEqual(classifyFsError(msg), { code: 'SCOPE', errno: null });
});

test('classifyFsError prefers a structured raw_os_error over the message', () => {
  assert.deepEqual(classifyFsError({ raw_os_error: 1, message: 'anything' }), { code: 'EPERM', errno: 1 });
  assert.deepEqual(classifyFsError({ raw_os_error: 99, message: 'odd' }), { code: 'UNKNOWN', errno: 99 });
});

test('classifyFsError falls back to UNKNOWN', () => {
  assert.deepEqual(classifyFsError('something else'), { code: 'UNKNOWN', errno: null });
  assert.deepEqual(classifyFsError(undefined), { code: 'UNKNOWN', errno: null });
});

test('summarizeWatch counts kinds, distinct paths and the FSEvents rescan flag', () => {
  const events = [
    { type: { create: { kind: 'file' } }, paths: ['/v/a/1.txt'], attrs: {} },
    { type: { modify: { kind: 'data', mode: 'content' } }, paths: ['/v/a/1.txt'], attrs: {} },
    { type: 'other', paths: ['/v/a'], attrs: { flag: 'rescan' } },
    { type: { remove: { kind: 'file' } }, paths: ['/v/a/1.txt'], attrs: null },
    { type: 'any', paths: ['/v/a/2.txt'], attrs: undefined },
  ];
  assert.deepEqual(summarizeWatch(events), {
    total: 5,
    byKind: { access: 0, create: 1, modify: 1, remove: 1, any: 1, other: 1 },
    rescan: true,
    distinctPaths: 3,
    burstFiles: 0,
    sidecars: 0,
  });
});

test('summarizeWatch on nothing reports zero and no rescan', () => {
  assert.deepEqual(summarizeWatch([]), {
    total: 0,
    byKind: { access: 0, create: 0, modify: 0, remove: 0, any: 0, other: 0 },
    rescan: false,
    distinctPaths: 0,
    burstFiles: 0,
    sidecars: 0,
  });
});

test('summarizeWatch counts distinct burst data files and AppleDouble sidecars separately', () => {
  const ev = (p) => ({ type: { create: { kind: 'file' } }, paths: [p], attrs: {} });
  const events = [ev('/v/w/burst/1.txt'), ev('/v/w/burst/1.txt'), ev('/v/w/burst/2.txt'), ev('/v/w/burst/._1.txt'), ev('/v/w/._sub'), ev('/v/w/sub/f2.txt')];
  const s = summarizeWatch(events);
  assert.equal(s.distinctPaths, 5);
  assert.equal(s.burstFiles, 2);
  assert.equal(s.sidecars, 2);
});
