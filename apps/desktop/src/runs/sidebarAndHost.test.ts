import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { DEFAULT_SIDEBAR_VERSION, SIDEBAR_FOOTER_ENTRIES } from './sidebarFooter.ts';

test('sidebar footer exposes strictly 3 real entries (设置 / 追踪 / 历史搜索) with zero placeholder items', () => {
  assert.deepEqual(
    SIDEBAR_FOOTER_ENTRIES.map((e) => [e.route, e.label, e.ariaLabel]),
    [
      ['settings', '设置', '设置'],
      ['trace', '追踪', '追踪'],
      ['history', '历史搜索', '历史搜索'],
    ],
  );
  const allText = SIDEBAR_FOOTER_ENTRIES.map((e) => `${e.label} ${e.ariaLabel}`).join(' ');
  for (const forbidden of ['记忆', '技能', 'MCP', '全局任务', '子智能体', '评测']) {
    assert.ok(!allText.includes(forbidden), `footer must not include placeholder entry: ${forbidden}`);
  }
  assert.match(DEFAULT_SIDEBAR_VERSION, /^v\d+\.\d+\.\d+/);
});

test('ProjectSidebar has zero N+1 run_detail/task_runs calls and wires unified tree, + 新会话, 加载更早记录, and 3-entry footer', () => {
  const sidebar = readFileSync(new URL('../ProjectSidebar.tsx', import.meta.url), 'utf8');
  assert.doesNotMatch(sidebar, /['"]run_detail['"]/, 'ProjectSidebar must never invoke run_detail per row');
  assert.doesNotMatch(sidebar, /['"]task_runs['"]/, 'ProjectSidebar must never invoke task_runs per row');
  assert.match(sidebar, /ProjectSessionSubtree/);
  assert.match(sidebar, /\+ 新会话/);
  assert.match(sidebar, /加载更早记录/);
  assert.match(sidebar, /du-tree-sessions-scroll/);
  assert.match(sidebar, /ProjectSidebarFooter/);
  assert.match(sidebar, /SIDEBAR_FOOTER_ENTRIES/);
  assert.match(sidebar, /aria-current=\{active \? 'page' : undefined\}/);
});

test('useRunHost, ChatStreamView, ChatComposer, and TraceView wire shared persistent host, plain-text replies, and zero placeholders', () => {
  const hostSrc = readFileSync(new URL('./useRunHost.ts', import.meta.url), 'utf8');
  const chatStreamSrc = readFileSync(new URL('../chat/ChatStreamView.tsx', import.meta.url), 'utf8');
  const chatComposerSrc = readFileSync(new URL('../chat/ChatComposer.tsx', import.meta.url), 'utf8');
  const floatingRunBarSrc = readFileSync(new URL('../chat/FloatingRunBar.tsx', import.meta.url), 'utf8');
  const traceViewSrc = readFileSync(new URL('../trace/TraceView.tsx', import.meta.url), 'utf8');
  const appSrc = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');

  for (const symbol of [
    'EVENT_RUN_CHANGED',
    'EVENT_RUN_OUTPUT',
    'EVENT_GATEWAY_STATUS',
    'createRunListController',
    'createRunDetailController',
    'createHistoryHitResolver',
    'projectSessionTree',
    'resolveRunSelection',
    'handleCleaned',
    'openHistoryHit',
  ]) {
    assert.ok(hostSrc.includes(symbol), `useRunHost.ts must wire ${symbol}`);
  }
  assert.match(chatStreamSrc, /runHost: RunHost/);
  assert.match(chatStreamSrc, /recordAcceptedRun/);
  assert.match(chatStreamSrc, /newSessionDraftStatus/);
  assert.match(chatStreamSrc, /du-msg-ai whitespace-pre-wrap/);
  assert.doesNotMatch(
    chatStreamSrc,
    /dangerouslySetInnerHTML/,
    'Agent replies must stay strict plain text without Markdown/HTML injection',
  );
  assert.match(chatComposerSrc, /onOpenModelSettings/);
  assert.doesNotMatch(floatingRunBarSrc, /du-runbar-q/, 'FloatingRunBar must not render fake multi-turn queue');
  assert.match(traceViewSrc, /runHost: RunHost/);
  assert.match(appSrc, /<ChatStreamView\b/);
  assert.match(appSrc, /<TraceView\b/);
  assert.match(appSrc, /openHistoryHit/);
});

test('ChatStreamView, FloatingRunBar, and ChatTurnControls enforce dock lifecycle, direct trace jump, keyed stop guard, and single-source StatusDot labels', () => {
  const chatStreamSrc = readFileSync(new URL('../chat/ChatStreamView.tsx', import.meta.url), 'utf8');
  const floatingRunBarSrc = readFileSync(new URL('../chat/FloatingRunBar.tsx', import.meta.url), 'utf8');
  const turnControlsSrc = readFileSync(new URL('../chat/ChatTurnControls.tsx', import.meta.url), 'utf8');
  const appSrc = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');

  // STD-2: useDockHeight must live inside ActiveChatStream so ResizeObserver binds on Welcome -> Active transition.
  const activeStreamBody = /function ActiveChatStream\([\s\S]*?\n}\n/.exec(chatStreamSrc)?.[0] ?? '';
  const chatViewBody = /export function ChatStreamView\([\s\S]*?\n}(?:\n|$)/.exec(chatStreamSrc)?.[0] ?? '';
  assert.ok(activeStreamBody.length > 0 && chatViewBody.length > 0, 'both stream functions must be present');
  assert.match(activeStreamBody, /useDockHeight\(/, 'ActiveChatStream must bind useDockHeight when .du-dock mounts');
  assert.doesNotMatch(chatViewBody, /useDockHeight\(/, 'outer ChatStreamView must not bind useDockHeight before mount');

  // SPEC-1 / STD-3: per-turn trace button passes turn.run directly to handleOpenTrace without stale activeDetail closure.
  assert.match(chatStreamSrc, /onOpenTrace:\s*\(run:\s*RunSummary\)\s*=>\s*void/);
  assert.match(chatStreamSrc, /onClick=\{\(\)\s*=>\s*onOpenTrace\(turn\.run\)\}/);
  assert.doesNotMatch(
    appSrc,
    /onOpenTrace=\{\(\)\s*=>\s*handleOpenTrace\(runHost\.activeDetail\?\.run/,
    'App.tsx must not read stale activeDetail?.run when opening trace from a chat turn',
  );
  const chatStreamJsx = /<ChatStreamView\b[\s\S]*?\/>/m.exec(appSrc)?.[0] ?? '';
  assert.match(chatStreamJsx, /onOpenTrace=\{handleOpenTrace\}/);

  // STD-4: FloatingRunBar must key StopButton by run.id and StopButton must guard async setReply against unmount/switch.
  assert.match(
    floatingRunBarSrc,
    /<StopButton\s+key=\{model\.run\.id\}\s+runId=\{model\.run\.id\}\s+canStop=\{model\.canStop\}\s*\/>/,
  );
  const stopButtonBody = /export function StopButton\([\s\S]*?^}/m.exec(turnControlsSrc)?.[0] ?? '';
  assert.doesNotMatch(stopButtonBody, /\.then\(setReply\)/, 'StopButton must guard setReply with active/mounted ref');
  assert.match(stopButtonBody, /useEffect\(/, 'StopButton must track mounted/run lifecycle in useEffect');

  // SPEC-3: StatusDot adjacent to domain labels must pass domain label with showLabel={false}.
  assert.match(
    floatingRunBarSrc,
    /<StatusDot\s+state=\{model\.dotState\}\s+label=\{model\.label\}\s+showLabel=\{false\}\s*\/>/,
  );
  assert.match(chatStreamSrc, /<StatusDot\s+state=\{dotState\}\s+label=\{strip\.heading\}\s+showLabel=\{false\}\s*\/>/);
  assert.match(
    chatStreamSrc,
    /<StatusDot\s+state=\{session\.status\.dotState\}\s+label=\{session\.status\.label\}\s+showLabel=\{false\}\s*\/>/,
  );
});

test('useRunHost, TraceView, and App.tsx enforce history-jump ref safety, listen rejection guards, TraceRunRow keyboard focus, and erased-task preservation', () => {
  const hostSrc = readFileSync(new URL('./useRunHost.ts', import.meta.url), 'utf8');
  const traceViewSrc = readFileSync(new URL('../trace/TraceView.tsx', import.meta.url), 'utf8');
  const appSrc = readFileSync(new URL('../App.tsx', import.meta.url), 'utf8');

  // openHistoryHit activeProjectRef window guard: use createActiveProjectTracker instead of unconditional ref overwrite.
  const historyJumpBody = /function useHistoryHitJump\([\s\S]*?\n}\n/.exec(hostSrc)?.[0] ?? '';
  assert.ok(historyJumpBody.length > 0, 'useHistoryHitJump must be present');
  assert.match(
    historyJumpBody,
    /createActiveProjectTracker/,
    'useHistoryHitJump must guard project ref via createActiveProjectTracker',
  );
  assert.doesNotMatch(
    historyJumpBody,
    /activeProjectRef\.current\s*=\s*projectId/,
    'useHistoryHitJump must not overwrite switched project ref on intermediate renders',
  );

  // listen(...) cleanup and startup rejection guards in useHostEvents.
  const hostEventsBody = /function useHostEvents\([\s\S]*?\n}\n/.exec(hostSrc)?.[0] ?? '';
  assert.ok(hostEventsBody.length > 0, 'useHostEvents must be present');
  assert.doesNotMatch(
    hostEventsBody,
    /s\.then\(\(unlisten\)\s*=>\s*unlisten\(\)\)/,
    'listen cleanup must attach a rejection handler to avoid unhandled rejections',
  );

  // TraceRunRow keyboard focusability: native <button type="button" onClick={props.onSelect}> without unreachable <li onKeyDown>.
  const traceRowBody = /function TraceRunRow\([\s\S]*?\n}\n/.exec(traceViewSrc)?.[0] ?? '';
  assert.ok(traceRowBody.length > 0, 'TraceRunRow must be present');
  assert.match(
    traceRowBody,
    /<button[\s\S]*?type="button"[\s\S]*?onClick=\{props\.onSelect\}/,
    'TraceRunRow must select via a natively focusable button',
  );
  assert.doesNotMatch(traceRowBody, /onKeyDown=/, 'TraceRunRow must not rely on unreachable <li onKeyDown>');

  // App.tsx preserves selectedTask override on cross-project erased-run history hit.
  assert.match(
    appSrc,
    /reconcileSelectedTask/,
    'App.tsx must use reconcileSelectedTask to preserve erased-run history hit task',
  );
});
