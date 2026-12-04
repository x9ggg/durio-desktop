import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { RunSummary } from '@durio/protocol';
import { NO_PICK, pickBefore, togglePick } from '../runListView.ts';
import type { TurnDraft } from '../turnContextView.ts';
import {
  applyPickedInState,
  initialRunSelectionState,
  newSessionDraftStatus,
  recordAcceptedRunInState,
  resetTaskInState,
  resolveRunSelection,
  selectSessionInState,
  setTracePickInState,
  setWorkspaceChoiceInState,
  startNewSessionInState,
} from './runSelection.ts';
import { sessionKey } from './sessionTree.ts';

function makeRun(over: Partial<RunSummary> = {}): RunSummary {
  return {
    id: 'run-1',
    taskId: 'task-1',
    sessionId: 'sess-1',
    turnId: 'turn-1',
    turnSeq: 1,
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    workspaceRoot: '/work/alpha',
    workspaceLabel: 'alpha',
    workspaceRemoved: false,
    input: '需求一',
    status: { state: 'completed' },
    output: 'ok',
    traceGap: null,
    acceptedAt: 1_000,
    endedAt: 2_000,
    modelRequestCount: 1,
    pause: null,
    stopRequest: null,
    unsettledProcesses: 0,
    reconciledAt: null,
    lastAttemptUnreachable: false,
    contentClearedAt: null,
    followupCount: 0,
    pendingFollowupCount: 0,
    ...over,
  };
}

test('three selections (selectedSessionKey, selectedTaskId/targetWorkspace, tracePick) remain strictly independent', () => {
  const run1 = makeRun({ id: 'r1', sessionId: 's1', taskId: 't1', workspaceId: 'ws-a' });
  const run2 = makeRun({ id: 'r2', sessionId: 's2', taskId: 't2', workspaceId: 'ws-b' });
  const wsIds = new Set(['ws-a', 'ws-b']);

  let state = initialRunSelectionState();
  state = selectSessionInState(state, run1);
  state = setWorkspaceChoiceInState(state, 'targetWorkspace', 'proj-a', 'ws-b');
  state = setWorkspaceChoiceInState(state, 'traceWorkspaceFilter', 'proj-a', 'ws-a');
  state = setTracePickInState(state, 'p:proj-a\0w:ws-a', (p) => togglePick(p, 'r2'));

  const resolved1 = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-a',
    loadedRuns: [run1, run2],
  });
  assert.equal(resolved1.selectedSessionKey, sessionKey('proj-a', 's1'));
  assert.equal(resolved1.selectedTaskId, 't1');
  assert.equal(resolved1.targetWorkspaceId, 'ws-b');
  assert.equal(resolved1.traceWorkspaceFilter, 'ws-a');
  assert.deepEqual(resolved1.tracePick, { kind: 'runs', ids: ['r2'] });

  // Resetting task continuation detaches selectedTaskId without altering Trace batch pick.
  state = resetTaskInState(state);
  const resolved2 = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-a',
    loadedRuns: [run1, run2],
  });
  assert.equal(resolved2.selectedTaskId, null);
  assert.deepEqual(resolved2.tracePick, { kind: 'runs', ids: ['r2'] });

  // Updating Trace pick on a DIFFERENT scope resets from NO_PICK instead of inheriting previous scope's pick.
  state = setTracePickInState(state, 'p:proj-a\0w:ws-b', (p) => togglePick(p, 'r1'));
  const resolvedScopeSwitch = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [run1, run2],
  });
  assert.deepEqual(resolvedScopeSwitch.tracePick, { kind: 'runs', ids: ['r1'] });

  // Clearing traceWorkspaceFilter back to null and changing Trace pick does not disturb selectedSessionKey or targetWorkspace.
  state = setWorkspaceChoiceInState(state, 'traceWorkspaceFilter', 'proj-a', null);
  state = setTracePickInState(state, 'p:proj-a\0w:ws-b', pickBefore('2026-12-01'));
  const resolved3 = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [run1, run2],
  });
  assert.equal(resolved3.selectedSessionKey, sessionKey('proj-a', 's1'));
  assert.equal(resolved3.targetWorkspaceId, 'ws-b');
  assert.equal(resolved3.traceWorkspaceFilter, null);
  assert.deepEqual(resolved3.tracePick, { kind: 'before', date: '2026-12-01' });
});

test('+ 新会话 enters blank composer state, clears activeDetailRunId (preventing turnContextView old run leak), and preserves draft/attachments visibly', () => {
  const run1 = makeRun({ id: 'r-old', sessionId: 's-old', taskId: 't-old' });
  const draft: TurnDraft = {
    input: '保留的未发送草稿',
    attachments: [{ kind: 'file', path: 'src/app.ts' }],
  };

  let state = selectSessionInState(initialRunSelectionState(), run1);
  state = startNewSessionInState(state, 'proj-a');

  const resolved = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: new Set(['ws-a']),
    traceScopeId: 'p:proj-a',
    loadedRuns: [run1],
  });

  assert.equal(resolved.isNewSession, true);
  assert.equal(resolved.selectedSessionKey, null);
  assert.equal(resolved.selectedTaskId, null, 'resetTaskSelection sets task to null');
  assert.equal(
    resolved.activeDetailRunId,
    undefined,
    'must isolate old run detail so turnContextView.resetTaskSelection keeping picked.run cannot leak old detail into blank composer',
  );

  // Pending draft and attachments remain untouched and explicitly summarized.
  const draftStatus = newSessionDraftStatus(draft);
  assert.equal(draftStatus.hasDraft, true);
  assert.equal(draftStatus.attachmentCount, 1);
  assert.match(draftStatus.summary, /保留/);
  assert.match(draftStatus.summary, /1 个附件/);
  assert.equal(draft.input, '保留的未发送草稿');
  assert.equal(draft.attachments.length, 1);

  // Once host accepts the new run, newSession exits and the accepted session is immediately selected before list reload.
  const accepted = makeRun({ id: 'r-new', sessionId: 's-new', taskId: 't-new', acceptedAt: 5_000, input: draft.input });
  state = recordAcceptedRunInState(state, accepted);
  const afterAccept = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: new Set(['ws-a']),
    traceScopeId: 'p:proj-a',
    loadedRuns: [run1],
  });
  assert.equal(afterAccept.isNewSession, false);
  assert.equal(afterAccept.selectedSessionKey, sessionKey('proj-a', 's-new'));
  assert.equal(afterAccept.selectedTaskId, 't-new');
  assert.equal(afterAccept.activeDetailRunId, 'r-new');
  assert.equal(afterAccept.pendingAccepted?.id, 'r-new');
});

test('switching from project A to project B isolates browse selection, newSession mode, task, target workspace, trace pick, and pendingAccepted on the same frame', () => {
  const runA = makeRun({ id: 'r-a', projectId: 'proj-a', sessionId: 's-a', taskId: 't-a', workspaceId: 'ws-a' });
  let state = selectSessionInState(initialRunSelectionState(), runA);
  state = recordAcceptedRunInState(state, runA);
  state = setWorkspaceChoiceInState(state, 'targetWorkspace', 'proj-a', 'ws-a');
  state = setWorkspaceChoiceInState(state, 'traceWorkspaceFilter', 'proj-a', 'ws-a');
  state = setTracePickInState(state, 'p:proj-a\0w:ws-a', (p) => togglePick(p, 'r-a'));

  const resolvedInB = resolveRunSelection(state, {
    projectId: 'proj-b',
    workspaceId: 'ws-b',
    projectWorkspaceIds: new Set(['ws-b']),
    traceScopeId: 'p:proj-b',
    loadedRuns: [],
  });
  assert.equal(resolvedInB.selectedSessionKey, null);
  assert.equal(resolvedInB.isNewSession, false);
  assert.equal(resolvedInB.activeDetailRunId, undefined);
  assert.equal(resolvedInB.selectedTaskId, null);
  assert.equal(resolvedInB.targetWorkspaceId, undefined);
  assert.equal(resolvedInB.traceWorkspaceFilter, null);
  assert.deepEqual(resolvedInB.tracePick, NO_PICK);
  assert.equal(resolvedInB.pendingAccepted, null);
});

test('applyPickedInState infers session from loaded runs, supports workspace-only scope, deduplicates loaded pendingAccepted, and summarizes draft states', () => {
  const run1 = makeRun({
    id: 'r-jump',
    projectId: 'proj-a',
    sessionId: 's-jump',
    taskId: 't-jump',
    workspaceId: 'ws-a',
  });
  let state = startNewSessionInState(initialRunSelectionState(), 'proj-a');
  state = applyPickedInState(state, { workspaceId: 'ws-a', projectId: 'proj-a', task: 't-jump', run: 'r-jump' });

  const inferred = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: new Set(['ws-a']),
    traceScopeId: 'p:proj-a',
    loadedRuns: [run1],
  });
  assert.equal(inferred.isNewSession, false);
  assert.equal(inferred.selectedSessionKey, sessionKey('proj-a', 's-jump'));
  assert.equal(inferred.selectedSessionId, 's-jump');
  assert.equal(inferred.activeDetailRunId, 'r-jump');

  // Workspace-only fallback (projectId === undefined) and unmatched runId in idle browse.
  const wsOnly = resolveRunSelection(state, {
    projectId: undefined,
    workspaceId: 'ws-a',
    traceScopeId: 'w:ws-a',
    loadedRuns: [run1],
  });
  assert.equal(wsOnly.activeDetailRunId, 'r-jump');
  assert.equal(wsOnly.selectedTaskId, 't-jump');
  assert.equal(wsOnly.selectedSessionId, 's-jump');

  const unmatched = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: new Set(['ws-a']),
    traceScopeId: 'p:proj-a',
    loadedRuns: [],
  });
  assert.equal(unmatched.selectedSessionKey, null);
  assert.equal(unmatched.selectedSessionId, null);
  assert.equal(unmatched.activeDetailRunId, 'r-jump');

  // Clearing targetWorkspace to undefined works cleanly.
  const clearedTarget = setWorkspaceChoiceInState(state, 'targetWorkspace', 'proj-a', undefined);
  assert.equal(clearedTarget.targetWorkspace.workspaceId, undefined);

  // Pending accepted clears once list_runs includes it; startNewSession with undefined projectId returns idle.
  const withPending = recordAcceptedRunInState(initialRunSelectionState(), run1);
  const afterSynced = resolveRunSelection(withPending, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: new Set(['ws-a']),
    traceScopeId: 'p:proj-a',
    loadedRuns: [run1],
  });
  assert.equal(afterSynced.pendingAccepted, null);
  assert.equal(startNewSessionInState(withPending, undefined).browse.mode, 'idle');

  // Draft status permutations: empty, 1-char text-only, attachments-only.
  const emptyStatus = newSessionDraftStatus({ input: '   ', attachments: [] });
  assert.equal(emptyStatus.hasDraft, false);
  assert.equal(emptyStatus.attachmentCount, 0);
  assert.match(emptyStatus.summary, /空白新会话/);

  const textOnly = newSessionDraftStatus({ input: 'a', attachments: [] });
  assert.equal(textOnly.hasDraft, true);
  assert.equal(textOnly.attachmentCount, 0);
  assert.match(textOnly.summary, /待发草稿/);
  assert.ok(!textOnly.summary.includes('附件'), 'text-only draft must not claim attachments');

  const attachOnly = newSessionDraftStatus({ input: '', attachments: [{ kind: 'file', path: 'a.ts' }] });
  assert.equal(attachOnly.hasDraft, true);
  assert.equal(attachOnly.attachmentCount, 1);
  assert.match(attachOnly.summary, /1 个附件/);
  assert.ok(!attachOnly.summary.includes('待发草稿'), 'attachments-only draft must not claim text draft');
});

test('Spec #165: switching traceWorkspaceFilter reconciles traceActiveDetailRunId without leaking excluded workspace Run or disturbing Chat selection', () => {
  const runA = makeRun({ id: 'r-a1', sessionId: 's-a', taskId: 't-a', workspaceId: 'ws-a' });
  const runB1 = makeRun({ id: 'r-b1', sessionId: 's-b', taskId: 't-b', workspaceId: 'ws-b', acceptedAt: 2_000 });
  const runB2 = makeRun({ id: 'r-b2', sessionId: 's-b', taskId: 't-b', workspaceId: 'ws-b', acceptedAt: 1_500 });
  const pinnedB = makeRun({
    id: 'r-b-old',
    sessionId: 's-b-old',
    taskId: 't-b-old',
    workspaceId: 'ws-b',
    acceptedAt: 500,
  });
  const wsIds = new Set(['ws-a', 'ws-b', 'ws-c']);

  // Select runA (ws-a) under all workspaces: Chat and Trace agree on r-a1.
  let state = selectSessionInState(initialRunSelectionState(), runA);
  const allScope = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [runB1, runB2, runA],
  });
  assert.equal(allScope.activeDetailRunId, 'r-a1');
  assert.equal(allScope.traceActiveDetailRunId, 'r-a1');

  // Switch traceWorkspaceFilter to ws-b: Chat remains on r-a1/s-a/t-a, Trace falls back to first visible ws-b run (r-b1).
  state = setWorkspaceChoiceInState(state, 'traceWorkspaceFilter', 'proj-a', 'ws-b');
  const filteredB = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [runB1, runB2],
  });
  assert.equal(filteredB.selectedSessionKey, sessionKey('proj-a', 's-a'), 'Chat session must stay unaffected');
  assert.equal(filteredB.selectedTaskId, 't-a', 'Chat task must stay unaffected');
  assert.equal(filteredB.activeDetailRunId, 'r-a1', 'Chat activeDetailRunId must stay unaffected');
  assert.equal(
    filteredB.traceActiveDetailRunId,
    'r-b1',
    'Trace must fall back to the first visible Run in filtered traceRuns instead of showing excluded ws-a Run',
  );

  // While ws-b traceRuns is still empty (loading or empty workspace ws-c), Trace clears instead of keeping r-a1.
  const loadingOrEmpty = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [],
  });
  assert.equal(loadingOrEmpty.activeDetailRunId, 'r-a1');
  assert.equal(loadingOrEmpty.traceActiveDetailRunId, undefined);

  // Stale traceRuns containing only ws-a runs must never be chosen as fallback for ws-b filter.
  const staleTraceRuns = resolveRunSelection(state, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [runA],
    traceRuns: [runA],
  });
  assert.equal(staleTraceRuns.traceActiveDetailRunId, undefined);

  // Off-page pinned Run whose workspace MATCHES traceWorkspaceFilter stays selected in Trace.
  const pinnedInBState = {
    ...selectSessionInState(state, pinnedB),
    pinnedRun: pinnedB,
  };
  const pinnedMatch = resolveRunSelection(pinnedInBState, {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [runB1, runB2],
  });
  assert.equal(pinnedMatch.traceActiveDetailRunId, 'r-b-old');

  // Switching traceWorkspaceFilter back to 全部工作目录 restores r-a1 in Trace immediately.
  const backToAll = resolveRunSelection(setWorkspaceChoiceInState(state, 'traceWorkspaceFilter', 'proj-a', null), {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [runB1, runB2, runA],
  });
  assert.equal(backToAll.traceActiveDetailRunId, 'r-a1');

  // In + 新会话 blank mode, Trace keeps undefined rather than leaking a stale detail.
  const newSessFiltered = resolveRunSelection(startNewSessionInState(state, 'proj-a'), {
    projectId: 'proj-a',
    workspaceId: 'ws-a',
    projectWorkspaceIds: wsIds,
    traceScopeId: 'p:proj-a\0w:ws-b',
    loadedRuns: [runB1, runB2, runA],
    traceRuns: [runB1, runB2],
  });
  assert.equal(newSessFiltered.activeDetailRunId, undefined);
  assert.equal(newSessFiltered.traceActiveDetailRunId, undefined);
});
