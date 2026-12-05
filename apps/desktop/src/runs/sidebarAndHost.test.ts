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

test('sidebar footer compact width budget fits all 3 buttons and version inside 280px sidebar with zero overflow', () => {
  const runsCss = readFileSync(new URL('./runs.css', import.meta.url), 'utf8');
  const footBlock = /\.du-tree-foot\s*\{([^}]*)\}/.exec(runsCss)?.[1] ?? '';
  const footBtnBlock = /\.du-tree-foot\s+\.du-btn-sm\s*\{([^}]*)\}/.exec(runsCss)?.[1] ?? '';
  const verBlock = /\.du-tree-ver\s*\{([^}]*)\}/.exec(runsCss)?.[1] ?? '';

  assert.ok(footBlock.length > 0, '.du-tree-foot rule must exist in runs.css');
  assert.ok(footBtnBlock.length > 0, '.du-tree-foot .du-btn-sm compact override must exist in runs.css');
  assert.match(footBlock, /min-width:\s*0\b/, '.du-tree-foot must set min-width: 0');
  assert.match(footBlock, /box-sizing:\s*border-box\b/, '.du-tree-foot must use border-box');

  const footGap = Number(/gap:\s*(\d+)px/.exec(footBlock)?.[1] ?? Number.NaN);
  const footPadH = Number(/padding:\s*(?:\d+px\s+)?(\d+)px/.exec(footBlock)?.[1] ?? Number.NaN);
  const btnPadH = Number(/padding:\s*0\s+(\d+)px/.exec(footBtnBlock)?.[1] ?? Number.NaN);
  const btnGap = Number(/gap:\s*(\d+)px/.exec(footBtnBlock)?.[1] ?? Number.NaN);
  const btnFont = Number(/font-size:\s*(\d+)px/.exec(footBtnBlock)?.[1] ?? Number.NaN);
  const verPadH = Number(/padding:\s*0\s+(\d+)px/.exec(verBlock)?.[1] ?? Number.NaN);

  assert.ok(Number.isFinite(footGap) && footGap <= 3, `expected compact footer gap <= 3px, got ${footGap}`);
  assert.ok(
    Number.isFinite(footPadH) && footPadH <= 6,
    `expected compact footer horizontal padding <= 6px, got ${footPadH}`,
  );
  assert.ok(Number.isFinite(btnPadH) && btnPadH <= 7, `expected compact footer button padding <= 7px, got ${btnPadH}`);
  assert.ok(Number.isFinite(btnGap) && btnGap <= 4, `expected compact footer button gap <= 4px, got ${btnGap}`);
  assert.ok(
    Number.isFinite(btnFont) && btnFont <= 12,
    `expected compact footer button font-size <= 12px, got ${btnFont}`,
  );
  assert.ok(
    Number.isFinite(verPadH) && verPadH <= 4,
    `expected compact version horizontal padding <= 4px, got ${verPadH}`,
  );

  // Worst-case horizontal budget for 3 buttons (设置 + 追踪 + 历史搜索 = 8 CJK chars, 3×14px icons, 3×2px borders) + v0.1.0 (~42px) inside 279px inner sidebar.
  const estimatedWidth =
    2 * footPadH + 3 * (2 * btnPadH + 2 + 14 + btnGap) + 8 * btnFont + (2 * verPadH + 42) + 3 * footGap;
  assert.ok(
    estimatedWidth <= 270,
    `sidebar footer horizontal budget (${estimatedWidth}px) must stay well within 279px inner sidebar width`,
  );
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
