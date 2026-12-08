import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import {
  DEFAULT_SIDEBAR_VERSION,
  SIDEBAR_FOOTER_ENTRIES,
  formatSessionRowMeta,
  hasSidebarPendingAttention,
  projectCollapsedIndicator,
  sessionRowDotState,
} from './sidebarFooter.ts';
import type { SessionStatusBadge } from './sessionTree.ts';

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
  const tauriConf = JSON.parse(readFileSync(new URL('../../src-tauri/tauri.conf.json', import.meta.url), 'utf8')) as {
    version: string;
  };
  assert.equal(
    DEFAULT_SIDEBAR_VERSION,
    `v${tauriConf.version}`,
    'sidebar version must match apps/desktop/src-tauri/tauri.conf.json single source of truth',
  );
  const footerSrc = readFileSync(new URL('./sidebarFooter.ts', import.meta.url), 'utf8');
  assert.match(footerSrc, /tauri\.conf\.json/, 'sidebarFooter.ts must import tauri.conf.json directly');
  assert.doesNotMatch(footerSrc, /['"]v0\.1\.0['"]/, 'sidebarFooter.ts must not hardcode app version');
});

test('ProjectSidebar has zero N+1 run_detail/task_runs calls and wires unified SessionNav tree, ActionMenu, TextField, and 3-entry compact footer', () => {
  const sidebar = readFileSync(new URL('../ProjectSidebar.tsx', import.meta.url), 'utf8');
  const runsCss = readFileSync(new URL('./runs.css', import.meta.url), 'utf8');
  assert.doesNotMatch(sidebar, /['"]run_detail['"]/, 'ProjectSidebar must never invoke run_detail per row');
  assert.doesNotMatch(sidebar, /['"]task_runs['"]/, 'ProjectSidebar must never invoke task_runs per row');
  assert.match(sidebar, /ProjectSessionSubtree/);
  assert.match(sidebar, /\+ 新会话/);
  assert.match(sidebar, /加载更早记录/);
  assert.match(sidebar, /du-tree-sessions-scroll/);
  assert.match(sidebar, /du-nav-row du-nav-proj/);
  assert.match(sidebar, /du-nav-row du-nav-in/);
  assert.match(sidebar, /<ActionMenu\b/);
  assert.match(sidebar, /<TextField\b/);
  assert.match(sidebar, /icon="more"/);
  assert.match(sidebar, /du-side-foot/);
  assert.match(sidebar, /du-badge/);
  assert.match(sidebar, /hasSidebarPendingAttention/);
  assert.match(sidebar, /ProjectSidebarFooter/);
  assert.match(sidebar, /SIDEBAR_FOOTER_ENTRIES/);
  assert.match(sidebar, /aria-current=\{active \? 'page' : undefined\}/);
  assert.doesNotMatch(runsCss, /\.du-nav-proj-more[^}]*display:\s*none/, 'more button must stay keyboard-focusable');
  assert.doesNotMatch(runsCss, /^\.du-side-foot\s*\{/m, 'runs.css must not duplicate styles.css .du-side-foot');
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
  assert.match(chatStreamSrc, /du-msg-ai/);
  assert.match(chatStreamSrc, /<RichText\b/);
  assert.doesNotMatch(
    chatStreamSrc,
    /dangerouslySetInnerHTML/,
    'Agent replies must use controlled offline RichText without raw HTML injection',
  );
  assert.match(chatComposerSrc, /onOpenModelSettings/);
  assert.match(floatingRunBarSrc, /du-runbar-pop/);
  assert.match(floatingRunBarSrc, /queuedRuns=\{model\.queuedRuns\}/);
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

  // SPEC-1 / STD-3: per-turn tool trace link passes turn.run directly to handleOpenTrace without stale activeDetail closure.
  assert.match(chatStreamSrc, /onOpenTrace:\s*\(run:\s*RunSummary\)\s*=>\s*void/);
  assert.match(chatStreamSrc, /onOpenTrace\(run\)/);
  assert.doesNotMatch(
    appSrc,
    /onOpenTrace=\{\(\)\s*=>\s*handleOpenTrace\(runHost\.activeDetail\?\.run/,
    'App.tsx must not read stale activeDetail?.run when opening trace from a chat turn',
  );
  const chatStreamJsx = /<ChatStreamView\b[\s\S]*?\/>/m.exec(appSrc)?.[0] ?? '';
  assert.match(chatStreamJsx, /onOpenTrace=\{handleOpenTrace\}/);

  // STD-4: FloatingRunBar must key StopButton distinctly by run.id (never colliding with sibling RunControls) and StopButton must guard async setReply against unmount/switch.
  assert.match(
    floatingRunBarSrc,
    /<StopButton\s+key=\{`stop:\$\{model\.run\.id\}`\}\s+runId=\{model\.run\.id\}\s+canStop=\{model\.canStop\}\s*\/>/,
  );
  assert.doesNotMatch(
    floatingRunBarSrc,
    /<StopButton\s+key=\{model\.run\.id\}/,
    'StopButton must not share raw run.id sibling key with RunControls in FloatingRunBar',
  );
  const stopButtonBody = /export function StopButton\([\s\S]*?^}/m.exec(turnControlsSrc)?.[0] ?? '';
  assert.doesNotMatch(stopButtonBody, /\.then\(setReply\)/, 'StopButton must guard setReply with active/mounted ref');
  assert.match(stopButtonBody, /useEffect\(/, 'StopButton must track mounted/run lifecycle in useEffect');

  // SPEC-3: StatusDot adjacent to domain labels must pass domain label with showLabel={false}.
  assert.match(
    floatingRunBarSrc,
    /<StatusDot\s+state=\{model\.dotState\}\s+label=\{model\.label\}\s+showLabel=\{false\}\s*\/>/,
  );
  assert.match(
    chatStreamSrc,
    /<StatusDot\s+state=\{TONE_TO_DOT\[strip\.tone\]\}\s+label=\{strip\.heading\}\s+showLabel=\{false\}\s*\/>/,
  );
  assert.doesNotMatch(
    chatStreamSrc,
    /strip\.tone === 'err'/,
    'VerificationSummaryStrip must reuse shared TONE_TO_DOT instead of hand-mapping tones',
  );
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

test('sidebar footer compact width budget fits 3 IconButtons, attention badge, and version inside 280px sidebar with zero overflow', () => {
  const stylesCss = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');
  const footBlock = /\.du-side-foot\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  const ibBlock = /\.du-ib\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  const verBlock = /\.du-side-ver\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  const badgeDotBlock = /\.du-badge\s*>\s*\.du-ring-dot\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';

  assert.ok(footBlock.length > 0, '.du-side-foot rule must exist in styles.css');
  assert.ok(ibBlock.length > 0, '.du-ib rule must exist in styles.css');
  assert.ok(verBlock.length > 0, '.du-side-ver rule must exist in styles.css');
  assert.ok(badgeDotBlock.length > 0, '.du-badge > .du-ring-dot rule must exist in styles.css');

  const footGap = Number(/gap:\s*(\d+)px/.exec(footBlock)?.[1] ?? Number.NaN);
  const ibWidth = Number(/width:\s*(\d+)px/.exec(ibBlock)?.[1] ?? Number.NaN);
  assert.ok(Number.isFinite(footGap) && footGap <= 4, `expected compact footer gap <= 4px, got ${footGap}`);
  assert.ok(Number.isFinite(ibWidth) && ibWidth <= 32, `expected IconButton width <= 32px, got ${ibWidth}`);

  // 3 IconButtons (3×32px) + 2 gaps + horizontal padding (8px+12px) + v0.1.0 (~46px) must stay well within 279px inner sidebar.
  const estimatedWidth = 20 + 3 * ibWidth + 2 * footGap + 46;
  assert.ok(
    estimatedWidth <= 200,
    `sidebar footer horizontal budget (${estimatedWidth}px) must stay well within 279px inner sidebar width`,
  );
});

test('票 180: sidebar attention badge, collapsed project indicator, session row dot state, and metadata formatting', () => {
  const makeStatus = (partial: Partial<SessionStatusBadge>): SessionStatusBadge => ({
    kind: 'completed',
    dotState: 'ok',
    hasPendingApproval: false,
    hasUnsettledStop: false,
    pauseState: null,
    label: '已完成',
    secondaryLabels: [],
    ...partial,
  });

  const completed = { status: makeStatus({}) };
  const running = { status: makeStatus({ kind: 'running', dotState: 'running', label: '运行中' }) };
  const pausing = {
    status: makeStatus({ kind: 'pausing', dotState: 'running', pauseState: 'pausing', label: '正在暂停' }),
  };
  const approval = {
    status: makeStatus({ kind: 'pendingApproval', dotState: 'waiting', hasPendingApproval: true, label: '待审批' }),
  };
  const unsettled = {
    status: makeStatus({ kind: 'stopPending', dotState: 'waiting', hasUnsettledStop: true, label: '停止未决' }),
  };

  assert.equal(hasSidebarPendingAttention([]), false);
  assert.equal(hasSidebarPendingAttention([completed, running]), false);
  assert.equal(hasSidebarPendingAttention([completed, approval]), true);
  assert.equal(hasSidebarPendingAttention([running, unsettled]), true);

  assert.equal(projectCollapsedIndicator([]), null);
  assert.equal(projectCollapsedIndicator([completed]), null);
  assert.deepEqual(projectCollapsedIndicator([completed, running]), { state: 'running', label: '运行中' });
  assert.deepEqual(projectCollapsedIndicator([pausing]), { state: 'running', label: '运行中' });
  assert.deepEqual(projectCollapsedIndicator([running, approval]), { state: 'waiting', label: '有待处理事项' });
  assert.deepEqual(projectCollapsedIndicator([running, unsettled]), { state: 'waiting', label: '有待处理事项' });

  assert.equal(sessionRowDotState({ kind: 'pendingApproval' }), 'waiting');
  assert.equal(sessionRowDotState({ kind: 'stopPending' }), 'waiting');
  assert.equal(sessionRowDotState({ kind: 'running' }), 'running');
  assert.equal(sessionRowDotState({ kind: 'pausing' }), 'running');
  assert.equal(sessionRowDotState({ kind: 'failed' }), 'failed');
  assert.equal(sessionRowDotState({ kind: 'aborted' }), 'failed');
  assert.equal(sessionRowDotState({ kind: 'paused' }), 'idle');
  assert.equal(sessionRowDotState({ kind: 'completed' }), null);

  const meta = formatSessionRowMeta({
    title: '内容已清理',
    loadedRunCount: 4,
    status: makeStatus({
      kind: 'pendingApproval',
      dotState: 'waiting',
      hasPendingApproval: true,
      label: '待审批',
      secondaryLabels: ['已暂停'],
    }),
    hasStartTurn: false,
    titleHint: '未读至起始轮（显示已读最早输入）',
    pendingListSync: true,
    hasRemovedWorkspace: true,
  });
  assert.equal(
    meta.tooltip,
    '内容已清理 — 待审批 · 已暂停 · 未读至起始轮（显示已读最早输入） · 刚受理 · Workspace 已移除 · 4 条',
  );
  assert.equal(
    meta.ariaLabel,
    '内容已清理，待审批，已暂停，未读至起始轮（显示已读最早输入），刚受理，Workspace 已移除，4 条',
  );

  const simpleMeta = formatSessionRowMeta({
    title: '普通会话',
    loadedRunCount: 1,
    status: makeStatus({}),
    hasStartTurn: true,
    pendingListSync: false,
    hasRemovedWorkspace: false,
  });
  assert.equal(simpleMeta.tooltip, '普通会话 — 已完成 · 1 条');
  assert.equal(simpleMeta.ariaLabel, '普通会话，已完成，1 条');

  const fallbackHintMeta = formatSessionRowMeta({
    title: '早期会话',
    loadedRunCount: 2,
    status: makeStatus({}),
    hasStartTurn: false,
    titleHint: undefined,
    pendingListSync: false,
    hasRemovedWorkspace: false,
  });
  assert.equal(fallbackHintMeta.tooltip, '早期会话 — 已完成 · 未读至起始轮 · 2 条');
});

test('FloatingRunBar and ChatComposer wrap actions cleanly inside narrow 252px cards without right-edge overflow', () => {
  const stylesCss = readFileSync(new URL('../styles.css', import.meta.url), 'utf8');
  const runBarSrc = readFileSync(new URL('../chat/FloatingRunBar.tsx', import.meta.url), 'utf8');
  const turnControlsSrc = readFileSync(new URL('../chat/ChatTurnControls.tsx', import.meta.url), 'utf8');

  const runbarRowBlock = /\.du-runbar-row\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  const runbarActionsBlock = /\.du-runbar-actions\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';
  const composerBarBlock = /\.du-composer-bar\s*\{([^}]*)\}/.exec(stylesCss)?.[1] ?? '';

  assert.match(runbarRowBlock, /flex-wrap:\s*wrap\b/, '.du-runbar-row must wrap on narrow center widths');
  assert.match(runbarRowBlock, /min-width:\s*0\b/, '.du-runbar-row must set min-width: 0');
  assert.match(runbarActionsBlock, /flex-wrap:\s*wrap\b/, '.du-runbar-actions must wrap action buttons');
  assert.match(runbarActionsBlock, /max-width:\s*100%;/, '.du-runbar-actions must stay within card width');
  assert.match(runbarActionsBlock, /min-width:\s*0\b/, '.du-runbar-actions must set min-width: 0');
  assert.match(composerBarBlock, /flex-wrap:\s*wrap\b/, '.du-composer-bar must wrap');
  assert.match(composerBarBlock, /min-width:\s*0\b/, '.du-composer-bar must set min-width: 0');

  assert.match(runBarSrc, /className="du-runbar-actions"/, 'FloatingRunBar must use wrapping .du-runbar-actions');
  assert.doesNotMatch(
    runBarSrc,
    /className="flex shrink-0 items-center/,
    'FloatingRunBar must not pin actions in a non-wrapping shrink-0 row',
  );
  const compactControlsBody = /function CompactRunControls\([\s\S]*?\n}\n/.exec(turnControlsSrc)?.[0] ?? '';
  assert.match(compactControlsBody, /flex-wrap/, 'CompactRunControls must allow wrapping inside narrow FloatingRunBar');
});

test('VerificationView has a single live source in VerificationPanel and flows into ChatStreamView via optional prop', () => {
  const hostSrc = readFileSync(new URL('./useRunHost.ts', import.meta.url), 'utf8');
  const verificationSrc = readFileSync(new URL('../VerificationPanel.tsx', import.meta.url), 'utf8');
  const chatStreamSrc = readFileSync(new URL('../chat/ChatStreamView.tsx', import.meta.url), 'utf8');

  assert.doesNotMatch(
    hostSrc,
    /useTaskVerificationSummary/,
    'useRunHost must not keep duplicate useTaskVerificationSummary hook',
  );
  assert.doesNotMatch(hostSrc, /['"]verification_view['"]/, 'useRunHost must not invoke verification_view directly');
  assert.doesNotMatch(hostSrc, /\bverificationView\s*:/, 'RunHost must not expose duplicate verificationView field');
  assert.match(
    verificationSrc,
    /onViewChange\?:\s*\(view:\s*VerificationView \| null\)\s*=>\s*void/,
    'VerificationPanel must expose optional onViewChange callback prop',
  );
  assert.match(
    verificationSrc,
    /onViewChangeRef\.current\?\.\(null\)/,
    'VerificationPanel must publish null upward on unmount',
  );
  assert.match(
    chatStreamSrc,
    /verificationView\?:\s*VerificationView \| null/,
    'ChatStreamViewProps must accept optional verificationView prop',
  );
  assert.match(
    chatStreamSrc,
    /projectVerificationStrip\(verificationView \?\? null,\s*runHost\.selectedTaskId\)/,
    'ChatStreamView must project verification strip from verificationView prop',
  );
});

test('ApprovalCard delegates ended-state display strictly to describeApproval and TraceView renders filter-reconciled detail', () => {
  const turnControlsSrc = readFileSync(new URL('../chat/ChatTurnControls.tsx', import.meta.url), 'utf8');
  const traceViewSrc = readFileSync(new URL('../trace/TraceView.tsx', import.meta.url), 'utf8');

  assert.doesNotMatch(
    turnControlsSrc,
    /此审批已失效/,
    'ApprovalCard must not append a duplicate ended-state paragraph that conflates expired/stale/revoked',
  );
  assert.doesNotMatch(
    turnControlsSrc,
    /approval\.state\.state/,
    'ApprovalCard JSX must not re-judge approval.state.state; describeApproval is the single source of truth',
  );

  const hostSrc = readFileSync(new URL('./useRunHost.ts', import.meta.url), 'utf8');
  assert.match(
    hostSrc,
    /reconcileTraceDetail\(/,
    'useReconciledTraceDetail must be the single site reconciling trace detail with active filter',
  );
  assert.doesNotMatch(
    traceViewSrc,
    /reconcileTraceDetail\(/,
    'TraceView must consume already-reconciled runHost.traceActiveDetail without re-running reconcileTraceDetail',
  );
  assert.match(
    traceViewSrc,
    /detail=\{runHost\.traceActiveDetail\}/,
    'TraceView must pass reconciled runHost.traceActiveDetail to TraceDetailPane',
  );
  assert.match(
    traceViewSrc,
    /runHost\.traceActiveDetailRunId/,
    'TraceRunList must highlight the filter-reconciled traceActiveDetailRunId',
  );
  assert.doesNotMatch(
    traceViewSrc,
    /detail=\{runHost\.activeDetail\}/,
    'TraceView must not pass unfiltered runHost.activeDetail directly to TraceDetailPane',
  );

  const chatModelSrc = readFileSync(new URL('../chat/chatStreamModel.ts', import.meta.url), 'utf8');
  assert.match(
    chatModelSrc,
    /import\s*\{[^}]*\bworkspaceDirName\b[^}]*\}\s*from\s*'\.\.\/projectView\.ts'/,
    'chatStreamModel must import workspaceDirName directly from projectView',
  );
  assert.doesNotMatch(
    chatModelSrc,
    /workspaceRoot\.split\('\/'\)/,
    'chatStreamModel must not duplicate inline workspaceDirName path splitting',
  );
});

test('票 180 Fix Round 1: sidebar ActionMenu lifecycle, warning icon a11y/color, CSS cascade, and RenameForm IME/focus', () => {
  const sidebar = readFileSync(new URL('../ProjectSidebar.tsx', import.meta.url), 'utf8');
  const runsCss = readFileSync(new URL('./runs.css', import.meta.url), 'utf8');

  // 1. ActionMenu toggle, busy/renaming lifecycle, stable closeMenu, and ARIA attributes on ⋯ button.
  assert.match(sidebar, /nextProjectMenuState\(/);
  assert.match(sidebar, /reconcileProjectMenuState\(/);
  assert.match(sidebar, /useCallback\(/);
  assert.match(sidebar, /aria-haspopup="menu"/);
  assert.match(sidebar, /aria-expanded=\{visibleMenu !== null\}/);
  assert.match(sidebar, /disabled:\s*busy/);

  // 2. Warning icon a11y wrapper & unlayered error color (never pass aria-label directly to <Icon>).
  assert.doesNotMatch(sidebar, /<Icon\b[^>]*aria-label=/, '<Icon> drops aria-label; wrap with role="img" span');
  const warnSpans = sidebar.match(/<span className="du-nav-proj-warn" role="img" aria-label=\{row\.badge\.label\}/g);
  assert.equal(warnSpans?.length, 2, 'both active and archived project rows must use accessible .du-nav-proj-warn');
  assert.match(runsCss, /\.du-nav-proj\s+\.du-nav-proj-warn\s+\.du-icon\s*\{[^}]*color:\s*var\(--ac-err\)/);

  // 3. CSS cascade: .du-nav-more-btn keeps 12px/16px + focus-visible; archived rows use unlayered .du-nav-archived-row;
  //    disabled ⋯ stays hidden (opacity: 0; pointer-events: none) when not hovered/focused.
  const moreBtnBlock = /\.du-nav-more-btn\s*\{([^}]*)\}/.exec(runsCss)?.[1] ?? '';
  assert.doesNotMatch(moreBtnBlock, /\bfont:\s*inherit\b/, '.du-nav-more-btn must not reset font-size/line-height');
  assert.match(moreBtnBlock, /\bfont-family:\s*inherit\b/);
  assert.match(runsCss, /\.du-nav-more-btn:focus-visible\s*\{/);
  assert.match(
    runsCss,
    /\.du-nav-row\.du-nav-archived-row\s*\{[^}]*font-size:\s*12px;[^}]*line-height:\s*16px;[^}]*color:\s*var\(--fg-muted\);/,
  );
  assert.doesNotMatch(sidebar, /className="du-nav-row text-xs/);
  assert.match(runsCss, /\.du-nav-proj-more:disabled\s*\{[^}]*opacity:\s*0;[^}]*pointer-events:\s*none;/);
  assert.match(runsCss, /\.du-nav-proj-wrap:hover\s+\.du-nav-proj-more:disabled[\s\S]*?opacity:\s*0\.45;/);

  // 4. RenameForm skips IME composing on Escape and returns focus to rowBtnRef on exit.
  assert.match(sidebar, /e\.key === 'Escape' && !e\.nativeEvent\.isComposing/);
  assert.match(sidebar, /rowBtnRef\.current\?\.focus\(\)/);

  // 5. No redundant Boolean(runHost) cast.
  assert.doesNotMatch(sidebar, /Boolean\(runHost\)/);
});
