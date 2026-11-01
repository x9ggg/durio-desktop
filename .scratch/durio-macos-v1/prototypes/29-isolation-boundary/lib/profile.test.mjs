import { test } from 'node:test';
import assert from 'node:assert/strict';
import { renderProfile, ancestorsOf } from './profile.mjs';

const grant = {
  runId: 'r1', realHome: '/Users/u',
  workspaces: ['/Users/u/proj/ws-linked'], gitResources: ['/Users/u/proj/ws-main/.git', '/Users/u/proj/objstore/objects'],
  execArea: { home: '/Users/u/Library/Caches/d/exec/home', tmp: '/Users/u/Library/Caches/d/exec/tmp/r1', cache: '/Users/u/Library/Caches/d/exec/cache' },
  toolchains: ['/opt/homebrew', '/Library/Developer/CommandLineTools'], egressPort: 40001, relayPort: 40002, listenPorts: [5173],
};

test('ancestorsOf walks to root', () => {
  assert.deepEqual(ancestorsOf('/a/b/c'), ['/a/b', '/a', '/']);
});

test('profile denies by default and grants only the listed roots and ports', () => {
  const p = renderProfile(grant);
  assert.match(p, /^\(version 1\)\n\(deny default\)/);
  assert.ok(p.includes('(allow file-read* file-write* (subpath "/Users/u/proj/ws-linked") (subpath "/Users/u/proj/ws-main/.git") (subpath "/Users/u/proj/objstore/objects")'));
  assert.ok(p.includes('(allow file-read-metadata (require-not (subpath "/Users/u")))'));
  assert.ok(p.includes('(literal "/Users/u/proj")'));
  assert.ok(!p.includes('(subpath "/Users/u/proj/ws-main")'), 'main worktree files must not be granted');
  assert.ok(p.includes('(allow network-outbound (remote ip "localhost:40001") (remote ip "localhost:40002") (remote ip "localhost:5173"))'));
  assert.ok(p.includes('(allow network-bind (local ip "localhost:5173") (local ip "*:5173"))'));
  assert.ok(!/\(allow network-outbound\)|\(allow network\*\)|\(allow file-read\*\)\n/.test(p), 'no blanket network or read');
  assert.ok(p.includes('(require-not (subpath "/Library/Keychains"))'));
  assert.ok(!p.includes('kern.procargs2'));
});

test('quotes are escaped in paths', () => {
  const p = renderProfile({ ...grant, workspaces: ['/Users/u/we"ird'] });
  assert.ok(p.includes('(subpath "/Users/u/we\\"ird")'));
});
