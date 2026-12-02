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

test('useRunHost and RunsPanel wire shared persistent host, event subscriptions, and immediate accepted-run recording', () => {
  const hostSrc = readFileSync(new URL('./useRunHost.ts', import.meta.url), 'utf8');
  const runsPanelSrc = readFileSync(new URL('../RunsPanel.tsx', import.meta.url), 'utf8');

  for (const symbol of [
    'EVENT_RUN_CHANGED',
    'EVENT_RUN_OUTPUT',
    'EVENT_GATEWAY_STATUS',
    'createRunListController',
    'createRunDetailController',
    'projectSessionTree',
    'resolveRunSelection',
  ]) {
    assert.ok(hostSrc.includes(symbol), `useRunHost.ts must wire ${symbol}`);
  }
  assert.match(runsPanelSrc, /runHost\?: RunHost/);
  assert.match(runsPanelSrc, /recordAcceptedRun/);
  assert.match(runsPanelSrc, /newSessionDraftStatus/);
});
