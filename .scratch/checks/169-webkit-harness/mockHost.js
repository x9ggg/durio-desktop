// Synthetic Tauri IPC, Event, and Window bridge for Ticket #169 WebKit Acceptance Harness.
// Strictly models @durio/protocol shapes without copying or stubbing any product UI markup.

const NOW = 1764720000000;
const PROJECT_1_ID = 'proj-durio-shell';
const PROJECT_2_ID = 'proj-mobile-sync';
const PROJECT_ARCH_ID = 'proj-legacy-proto';
const WS_1_ID = 'ws-core';
const WS_2_ID = 'ws-docs';
const WS_3_ID = 'ws-mobile';
const WS_ARCH_ID = 'ws-arch';

const WS_1 = {
  workspace: {
    id: WS_1_ID,
    projectId: PROJECT_1_ID,
    rootPath: '/Users/demo/work/durio-core',
    registeredAt: NOW - 86400_000 * 5,
  },
  directory: { state: 'available', empty: false },
};

const WS_2 = {
  workspace: {
    id: WS_2_ID,
    projectId: PROJECT_1_ID,
    rootPath: '/Users/demo/work/durio-docs',
    registeredAt: NOW - 86400_000 * 4,
  },
  directory: { state: 'available', empty: false },
};

const WS_3 = {
  workspace: {
    id: WS_3_ID,
    projectId: PROJECT_2_ID,
    rootPath: '/Users/demo/work/mobile-sync',
    registeredAt: NOW - 86400_000 * 3,
  },
  directory: { state: 'available', empty: false },
};

const WS_ARCH = {
  workspace: {
    id: WS_ARCH_ID,
    projectId: PROJECT_ARCH_ID,
    rootPath: '/Users/demo/work/legacy-proto',
    registeredAt: NOW - 86400_000 * 30,
  },
  directory: { state: 'available', empty: false },
};

const PROJECTS = [
  {
    project: {
      id: PROJECT_1_ID,
      name: 'Durio 工作台壳层',
      createdAt: NOW - 86400_000 * 10,
      pinnedAt: NOW - 86400_000 * 2,
      archivedAt: null,
      lastOpenedAt: NOW - 1000,
      activeWorkspaceId: WS_1_ID,
    },
    workspaces: [WS_1, WS_2],
    activeWorkspace: WS_1,
  },
  {
    project: {
      id: PROJECT_2_ID,
      name: '移动端协同工具',
      createdAt: NOW - 86400_000 * 8,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: NOW - 86400_000,
      activeWorkspaceId: WS_3_ID,
    },
    workspaces: [WS_3],
    activeWorkspace: WS_3,
  },
  {
    project: {
      id: PROJECT_ARCH_ID,
      name: '旧版原型归档仓库',
      createdAt: NOW - 86400_000 * 30,
      pinnedAt: null,
      archivedAt: NOW - 86400_000 * 7,
      lastOpenedAt: NOW - 86400_000 * 14,
      activeWorkspaceId: WS_ARCH_ID,
    },
    workspaces: [WS_ARCH],
    activeWorkspace: WS_ARCH,
  },
];

// Primary session has 6 rich turns so .du-chat-scroll genuinely overflows;
// last turn is active/running with a pending ApprovalCard AND a ProcessRecovery card
// so FloatingRunBar + Composer + ApprovalCard + RecoveryPanel all coexist on screen.
function buildPrimarySessionRuns() {
  const runs = [];
  const prompts = [
    '请梳理桌面工作台三行壳层与 macOS Overlay 顶栏的安全区规范，确认 900px 窄口不会遮挡按钮。',
    '请把左侧项目与会话融合树拆出独立滚动的会话子区，防止长会话列表把其余项目与底栏挤出视口。',
    '请检查右侧可折叠四标签面板在改动、验证、过程与用量之间切换时的宽度自适应与键盘导航。',
    '请核对终端抽屉在 80×24 与 120×32 两档固定网格下的滚动视口表现，并确保首次可见前不调用 term.open()。',
    '请验证 QuickOpen 全部 23 条命令从设置页与追踪页触发后的路由切换、焦点落点与 Esc 回焦链路。',
    '现在请运行越界脚本检查并处理遗留进程确认，同时保持对话流底部按钮不被悬浮 Composer 与 RunBar 遮挡。',
  ];
  const outputs = [
    '已核对 TitleBar 固定 52px 高度与红绿灯安全区，所有操作按钮保持单行且禁用拖拽属性。\n第二行通知槽独立于顶栏下方，DevelopmentBanner 与 StoreCorruptionBanner 不会挤压窗口按钮。',
    '已将当前项目下的会话列表放入 .du-tree-sessions-scroll（max-height: 280px; overflow-y: auto），\n确保底栏「设置 / 追踪 / 历史搜索」三个入口始终固定在左侧底部。',
    '右侧面板已按 role="tablist" 与 role="tab" 组织「改动 / 验证 / 过程 / 用量」四个真实标签页，\n展开内联 Diff 或过程详情时自动加宽至 440px，且与编辑器分栏保持互斥。',
    '终端抽屉高度上限为 min(280px, 45vh)，内部 .du-term-viewport 支持双向独立滚动，\n切换 80×24 与 120×32 时不撑宽外层窗口。',
    '全部 23 条 WORKBENCH_COMMAND_IDS 已接通单次 focusRequest 消费管道，\n从 settings 与 trace 页面触发后均能自动切换路由、展开对应面板并真实落焦。',
    '正在等待你批准越界命令执行权限，并核实下方遗留进程是否已退出。\n请直接点击本条消息下方的审批按钮与遗留进程解除占用操作，确认它们完整可见且可点击。',
  ];
  for (let i = 0; i < prompts.length; i += 1) {
    const isLast = i === prompts.length - 1;
    const seq = i + 1;
    runs.push({
      id: `run-s1-${seq}`,
      taskId: 'task-s1',
      sessionId: 'sess-1',
      turnId: `turn-s1-${seq}`,
      turnSeq: seq,
      projectId: PROJECT_1_ID,
      workspaceId: WS_1_ID,
      workspaceRoot: WS_1.workspace.rootPath,
      workspaceLabel: 'durio-core',
      workspaceRemoved: false,
      input: prompts[i],
      status: isLast ? { state: 'running' } : { state: 'completed' },
      output: outputs[i],
      traceGap: null,
      acceptedAt: NOW - (20 - i) * 60_000,
      endedAt: isLast ? null : NOW - (19 - i) * 60_000,
      modelRequestCount: isLast ? 2 : 1,
      stopRequest: null,
      unsettledProcesses: isLast ? 1 : 0,
      pause: null,
      reconciledAt: null,
      lastAttemptUnreachable: false,
      contentClearedAt: null,
    });
  }
  return runs;
}

// Add 15 extra sessions so the sidebar session subtree (.du-tree-sessions-scroll) overflows well beyond 280px.
function buildExtraSessionRuns() {
  const titles = [
    '核对 Custard 与 Husk 双主题对比度与焦点环',
    '重构 Monaco 编辑器状态栏行尾切换与诊断计数',
    '检查历史搜索跨项目直达目标 Run 定位逻辑',
    '排查多工作目录文件树右键菜单与多选移动',
    '完善独立设置页七分组导航与键盘上下键切换',
    '验证核心库损坏横幅与启动三选一恢复壳层',
    '梳理用量面板缺失口径与价格簿估算说明',
    '排查编辑器折叠态下宿主写入门禁弹窗可达性',
    '审计 11 项静态源码守卫与递归 LITERAL 规则',
    '检查项目页验证命令入口与单 Verification 实例',
    '补齐 Git 分支切换器与 CommitBox 聚焦管道',
    '优化长日志场景下终端输出截断提示与清空',
    '验证窄窗口 900×640 文件树独立临时展开体验',
    '复核工作目录说明文件加载开关与术语边界',
    '整理 Wave 6 WebKit 与原生验收交付清单',
  ];
  return titles.map((title, idx) => {
    const n = idx + 2;
    return {
      id: `run-s${n}-1`,
      taskId: `task-s${n}`,
      sessionId: `sess-${n}`,
      turnId: `turn-s${n}-1`,
      turnSeq: 1,
      projectId: PROJECT_1_ID,
      workspaceId: idx % 3 === 0 ? WS_2_ID : WS_1_ID,
      workspaceRoot: idx % 3 === 0 ? WS_2.workspace.rootPath : WS_1.workspace.rootPath,
      workspaceLabel: idx % 3 === 0 ? 'durio-docs' : 'durio-core',
      workspaceRemoved: false,
      input: title,
      status: idx === 2 ? { state: 'failed', stage: 'tool', detail: '验证命令返回非零退出码' } : { state: 'completed' },
      output: `已完成：${title}`,
      traceGap: null,
      acceptedAt: NOW - (idx + 30) * 60_000,
      endedAt: NOW - (idx + 29) * 60_000,
      modelRequestCount: 1,
      stopRequest: null,
      unsettledProcesses: 0,
      pause: null,
      reconciledAt: null,
      lastAttemptUnreachable: false,
      contentClearedAt: null,
    };
  });
}

const PRIMARY_RUNS = buildPrimarySessionRuns();
const EXTRA_RUNS = buildExtraSessionRuns();
// Most recent first (as list_runs returns)
const ALL_PROJECT_1_RUNS = [...PRIMARY_RUNS.slice().reverse(), ...EXTRA_RUNS];
const LAST_RUN = PRIMARY_RUNS[PRIMARY_RUNS.length - 1];

function buildRunDetail(run) {
  const isLast = run.id === LAST_RUN.id;
  const toolCalls = Array.from({ length: isLast ? 6 : 2 }, (_, idx) => ({
    id: `tc-${run.id}-${idx + 1}`,
    seq: idx + 1,
    providerCallId: `pcall-${idx + 1}`,
    modelCallId: `mcall-${idx + 1}`,
    tool: 'shell',
    command: `pnpm --filter @durio/desktop test --step ${idx + 1}`,
    workspaceRoot: run.workspaceRoot,
    executor: 'executionSupervisor',
    supervisorPid: 54000 + idx,
    grant: null,
    access: [],
    proposedBy: `mreq-${run.id}-1`,
    resultRequestId: `mreq-${run.id}-1`,
    state: { state: 'exited', exitCode: 0, signal: null },
    stopRequested: false,
    hostStop: null,
    processLeader: 54100 + idx,
    collection: { state: 'collected', forced: false },
    ...(idx === 0
      ? {
          gitEffects: {
            state: 'unchanged',
            startedAt: run.acceptedAt + idx * 1000,
            endedAt: run.acceptedAt + idx * 1000 + 800,
          },
        }
      : {}),
    requestedAt: run.acceptedAt + idx * 1000,
    endedAt: run.acceptedAt + idx * 1000 + 800,
    outputBytes: 1024,
  }));

  const modelRequests = Array.from({ length: isLast ? 5 : 1 }, (_, idx) => ({
    id: `mreq-${run.id}-${idx + 1}`,
    seq: idx + 1,
    sourceToolCallIds: idx > 0 ? [toolCalls[0].id] : [],
    attempts: [
      {
        id: `att-${run.id}-${idx + 1}-1`,
        attemptNo: 1,
        method: 'POST',
        path: '/v1/responses',
        state: 'completed',
        recordedAt: run.acceptedAt + idx * 1200,
        sentAt: run.acceptedAt + idx * 1200 + 50,
        credentialVersion: 'v1',
        priceBookRevision: 1,
        httpStatus: 200,
        endedAt: run.acceptedAt + idx * 1200 + 900,
        usage: {
          finalReport: {
            raw: JSON.stringify({ input_tokens: 4200 + idx * 650, output_tokens: 980 + idx * 210 }),
            source: 'response.completed',
            inputTokens: 4200 + idx * 650,
            outputTokens: 980 + idx * 210,
            cachedInputTokens: 1200,
            reasoningTokens: 150,
            totalTokens: 5180 + idx * 860,
          },
          snapshot: null,
          late: null,
        },
        error: null,
        hasResponseRecord: true,
      },
    ],
  }));

  const approvals = isLast
    ? [
        {
          id: 'appr-1',
          runId: run.id,
          toolCallId: toolCalls[0].id,
          command: 'cat /Users/demo/shared-config/release-checklist.json',
          resources: [
            {
              requested: '/Users/demo/shared-config/release-checklist.json',
              resolved: '/Users/demo/shared-config/release-checklist.json',
              action: 'read',
            },
          ],
          purpose: '读取共享发布检查清单以核对版本号',
          ruleVersion: 2,
          requestedAt: NOW - 5000,
          expiresAt: NOW + 600_000,
          state: { state: 'pending' },
        },
      ]
    : [];

  const changeBatches = [
    {
      id: 'batch-1',
      seq: 1,
      workspaceId: WS_1_ID,
      state: 'released',
      openedAt: run.acceptedAt + 500,
      endedAt: run.acceptedAt + 2500,
      baseline: {
        checkpointId: 'base-1',
        rootPath: WS_1.workspace.rootPath,
        capturedAt: run.acceptedAt + 400,
        gitCapture: null,
        files: 42,
        directories: 8,
        symlinks: 0,
        bytes: 128_000,
        exclusions: [],
        gaps: [],
      },
      pinned: false,
      checkpointClearedAt: null,
    },
  ];

  return {
    run,
    binding: {
      serviceId: 1,
      agentProvider: 'pi',
      sdkPackage: '@mariozechner/pi-coding-agent',
      sdkVersion: '0.1.0',
      adapterVersion: '1',
      modelService: 'OpenDesign 合成服务',
      modelId: 'gpt-5.4-synthetic',
      protocol: 'responses',
      upstreamBaseUrl: 'https://api.example.invalid/v1',
      relayEndpoint: 'http://127.0.0.1:41999/relay',
      credentialSource: '登录钥匙串 opendesign（设置修订 3）',
      source: { kind: 'savedSettings', revision: 3 },
    },
    modelRequests,
    toolCalls,
    changeBatches,
    turn: {
      id: run.turnId,
      gateChoice: null,
      context: [
        {
          ordinal: 1,
          role: 'globalInstructions',
          path: null,
          lines: null,
          version: null,
          state: { state: 'sent', snapshot: 'snap-1', bytes: 512, truncated: false },
        },
        {
          ordinal: 2,
          role: 'instructionFile',
          workspaceId: WS_1_ID,
          workspaceLabel: 'durio-core',
          path: 'AGENTS.md',
          lines: null,
          version: { sha256: 'sha-agents', size: 1840 },
          state: { state: 'sent', snapshot: 'snap-2', bytes: 1840, truncated: false },
        },
        {
          ordinal: 3,
          role: 'attachment',
          workspaceId: WS_1_ID,
          workspaceLabel: 'durio-core',
          path: 'src/App.tsx',
          lines: { start: 1, end: 120 },
          version: { sha256: 'sha-app', size: 3420 },
          state: { state: 'sent', snapshot: 'snap-3', bytes: 3420, truncated: false },
        },
      ],
    },
    approvals,
    controls: isLast
      ? [
          {
            kind: 'pause',
            pauseId: 'pause-1',
            requestedAt: NOW - 15_000,
            outcome: { kind: 'applied' },
          },
          {
            kind: 'resume',
            pauseId: 'pause-1',
            requestedAt: NOW - 10_000,
            outcome: { kind: 'applied' },
          },
        ]
      : [],
  };
}

const TREE_FILES = [
  { name: 'src', path: 'src', kind: 'directory', ignored: false, object: 'obj-dir-src' },
  { name: 'docs', path: 'docs', kind: 'directory', ignored: false, object: 'obj-dir-docs' },
  { name: 'README.md', path: 'README.md', kind: 'file', ignored: false, object: 'obj-readme' },
  { name: 'package.json', path: 'package.json', kind: 'file', ignored: false, object: 'obj-pkg' },
  { name: 'tsconfig.json', path: 'tsconfig.json', kind: 'file', ignored: false, object: 'obj-ts' },
  { name: 'AGENTS.md', path: 'AGENTS.md', kind: 'file', ignored: false, object: 'obj-agents' },
];

const SRC_FILES = Array.from({ length: 18 }, (_, i) => {
  const names = [
    'App.tsx',
    'styles.css',
    'tokens.css',
    'FilesPanel.tsx',
    'EditorPanel.tsx',
    'ReviewPanel.tsx',
    'TerminalPanel.tsx',
    'VerificationPanel.tsx',
    'ProjectSidebar.tsx',
    'ProjectPage.tsx',
    'HistorySearchPanel.tsx',
    'SettingsView.tsx',
    'TraceView.tsx',
    'ChatStreamView.tsx',
    'ChatComposer.tsx',
    'FloatingRunBar.tsx',
    'RightPanel.tsx',
    'commandPipeline.ts',
  ];
  const name = names[i];
  return { name, path: `src/${name}`, kind: 'file', ignored: false, object: `obj-src-${i}` };
});

const SAMPLE_TSX_CODE = `// Durio Desktop Workbench Shell — Synthetic File Buffer for WebKit Layout Acceptance
import { useState } from 'react';

export function WorkbenchShellDemo() {
  const [theme, setTheme] = useState<'light' | 'dark'>('light');
  const greeting = '淡黄 · Custard 与 夜 · Husk 双主题实时切换验收';
  return (
    <section data-theme={theme}>
      <h1>{greeting}</h1>
      <button type="button" onClick={() => setTheme(theme === 'light' ? 'dark' : 'light')}>
        切换外观主题
      </button>
    </section>
  );
}
`;

// Long wide terminal output (45 lines × 125+ cols) so both 80×24 and 120×32 grids scroll cleanly inside .du-term-viewport.
const TERMINAL_LINES = Array.from({ length: 45 }, (_, i) => {
  const n = String(i + 1).padStart(2, '0');
  return `[durio-term line ${n}] CHECK_COL_040----CHECK_COL_060----CHECK_COL_080----CHECK_COL_100----CHECK_COL_120_END\r\n`;
}).join('');

const TERMINALS = [
  {
    sessionId: 'term-sess-1',
    workspaceId: WS_1_ID,
    workspaceLabel: 'durio-core',
    workspaceRemoved: false,
    command: 'pnpm --filter @durio/desktop dev --host 127.0.0.1',
    pty: true,
    createdAt: NOW - 120_000,
    instance: {
      instanceId: 'term-inst-1',
      seq: 1,
      state: { state: 'running' },
      startedAt: NOW - 120_000,
      leader: 55101,
      stopRequestedAt: null,
      stopReason: null,
      endedAt: null,
      collection: null,
      access: [],
      restartPending: false,
      owner: { kind: 'user' },
    },
    service: {
      port: 1420,
      readyAddress: '127.0.0.1:1420',
      state: { state: 'ready', url: 'http://127.0.0.1:1420' },
    },
  },
  {
    sessionId: 'term-sess-2',
    workspaceId: WS_1_ID,
    workspaceLabel: 'durio-core',
    workspaceRemoved: false,
    command: 'cargo test -p durio-desktop --no-fail-fast',
    pty: true,
    createdAt: NOW - 300_000,
    instance: {
      instanceId: 'term-inst-2',
      seq: 1,
      state: { state: 'exited', exit: { kind: 'code', code: 0 } },
      startedAt: NOW - 300_000,
      leader: 55002,
      stopRequestedAt: null,
      stopReason: null,
      endedAt: NOW - 240_000,
      collection: { state: 'collected', forced: false },
      access: [],
      restartPending: false,
      owner: { kind: 'user' },
    },
    service: null,
  },
];

function buildReviewBatches() {
  const files = Array.from({ length: 8 }, (_, idx) => ({
    path: `src/component_${idx + 1}.tsx`,
    change: idx === 0 ? 'modified' : idx % 2 === 0 ? 'added' : 'modified',
    baseline: { kind: 'file', sha256: `base-${idx}`, size: 1200 + idx * 100 },
    result: { kind: 'file', sha256: `res-${idx}`, size: 1450 + idx * 120 },
    current: { state: 'read', version: { kind: 'file', sha256: `res-${idx}`, size: 1450 + idx * 120 } },
    currentObjectIdentity: `obj-${idx}`,
    sources: [],
    review: { state: 'pending', superseded: null },
  }));
  return [
    {
      batchId: 'batch-1',
      runId: LAST_RUN.id,
      workspaceId: WS_1_ID,
      workspaceLabel: 'durio-core',
      workspaceRemoved: false,
      relocationReadOnly: false,
      relocationReadOnlyReason: null,
      seq: 1,
      state: 'released',
      openedAt: NOW - 30_000,
      baselineId: 'base-1',
      rootPath: WS_1.workspace.rootPath,
      result: { checkpointId: 'ckpt-1', capturedAt: NOW - 20_000 },
      files,
      restores: [],
      checkpointClearedAt: null,
    },
  ];
}

function buildVerificationView() {
  const items = Array.from({ length: 10 }, (_, idx) => ({
    key: `script:check-${idx + 1}`,
    kind: idx % 2 === 0 ? 'typecheck' : 'test',
    command: `pnpm --filter @durio/desktop check:step-${idx + 1}`,
    necessity: idx < 6 ? 'required' : 'recommended',
    reason: `验证壳层模块 #${idx + 1} 的类型、布局与无障碍契约`,
    sources: [{ kind: 'packageScript', path: 'package.json', name: `check:step-${idx + 1}` }],
    adjustment: null,
  }));
  const judgments = items.map((item, idx) => ({
    itemKey: item.key,
    kind: item.kind,
    necessity: item.necessity,
    conclusion: idx === 1 ? 'failed' : idx < 7 ? 'passed' : 'unverified',
    basis: idx === 1 ? '最近一次运行发现 1 处断言失败' : idx < 7 ? '已有适用证据支持通过' : '尚未执行检查',
    evidence: idx < 7 ? `tc-${LAST_RUN.id}-1` : null,
    evidenceErased: false,
    stale: [],
    held: null,
  }));
  return {
    taskId: 'task-s1',
    runId: LAST_RUN.id,
    projectId: PROJECT_1_ID,
    workspaceId: WS_1_ID,
    workspaceLabel: 'durio-core',
    workspaceRemoved: false,
    plan: {
      planId: 'plan-1',
      taskId: 'task-s1',
      version: 2,
      origin: 'identified',
      createdAt: NOW - 60_000,
      items,
    },
    selection: items.map((item) => ({ itemKey: item.key, selected: true, reason: '默认选中' })),
    latest: [],
    problems: [
      {
        problem: { path: 'src/App.tsx', line: 42, column: 10, message: '示例诊断项：点击可在编辑器定位' },
        workspaceId: WS_1_ID,
        workspaceLabel: 'durio-core',
        workspaceRemoved: false,
        itemKey: 'script:check-2',
        kind: 'test',
        command: 'pnpm --filter @durio/desktop check:step-2',
        toolCallId: `tc-${LAST_RUN.id}-1`,
        tested: null,
        state: 'open',
      },
    ],
    report: {
      planVersion: 2,
      conclusion: 'failed',
      items: judgments,
      gaps: ['script:check-2'],
      unsaved: [],
      judgedAt: NOW - 10_000,
    },
    repair: {
      startedAt: NOW - 50_000,
      limit: { rounds: 3, minutes: 15 },
      used: { rounds: 1, minutes: 2 },
      stalled: 0,
      stop: null,
      grants: [],
    },
    acceptances: [],
  };
}

function buildGitTreeStatus() {
  return {
    state: 'ready',
    repository: {
      root: WS_1.workspace.rootPath,
      rootAboveWorkspace: false,
      writesUnavailable: null,
      commitUnavailable: null,
      linkedWorktree: false,
      head: { kind: 'branch', name: 'int/desktop-ui-shell-161' },
      branchCommit: 'd1dfba99fcf46d91b33ca90e6103ee5d7011707a',
      upstream: { name: 'origin/main', ahead: 2, behind: 0 },
      operation: null,
      indexLocked: false,
    },
    entries: [
      { path: 'src/App.tsx', status: 'modified' },
      { path: 'src/styles.css', status: 'modified' },
      { path: 'src/RightPanel.tsx', status: 'added' },
    ],
    changes: {
      staged: [
        { path: 'src/App.tsx', status: 'modified', partiallyStaged: false },
        { path: 'src/styles.css', status: 'modified', partiallyStaged: false },
      ],
      unstaged: Array.from({ length: 6 }, (_, i) => ({
        path: `src/panel_${i + 1}.tsx`,
        status: 'modified',
        partiallyStaged: false,
      })),
      untracked: [{ path: 'src/new_helper.ts', status: 'untracked', partiallyStaged: false }],
      conflicts: [],
    },
    nested: [],
  };
}

export function installMockTauriHost() {
  let currentProjectId = PROJECT_1_ID;
  let currentEol = 'lf';
  let callbackId = 0;
  let dynamicTerminalSeq = TERMINALS.length;
  const callbacks = new Map();
  const listeners = new Map();
  const hostCalls = [];
  const terminals = TERMINALS.map((t) => ({
    ...t,
    instance: { ...t.instance },
    service: t.service ? { ...t.service } : null,
  }));
  const terminalChunks = new Map();

  function encodeBase64Utf8(text) {
    const bytes = new TextEncoder().encode(text);
    let binary = '';
    for (let i = 0; i < bytes.length; i += 1) binary += String.fromCharCode(bytes[i]);
    return btoa(binary);
  }

  window.__HOST_CALLS__ = hostCalls;
  window.__UNHANDLED_COMMANDS__ = [];
  window.__EMIT_TAURI_EVENT__ = (eventName, payload) => {
    const ids = listeners.get(eventName) ?? [];
    for (const id of ids) {
      const cb = callbacks.get(id);
      if (cb) cb({ event: eventName, payload });
    }
  };
  window.__PUSH_TERMINAL_OUTPUT__ = (instanceId, text, stream = 'terminal') => {
    let chunks = terminalChunks.get(instanceId);
    if (!chunks) {
      chunks = [];
      terminalChunks.set(instanceId, chunks);
    }
    const chunk = {
      instanceId,
      index: chunks.length,
      stream,
      data: encodeBase64Utf8(text),
    };
    chunks.push(chunk);
    window.__EMIT_TAURI_EVENT__('terminal-output', chunk);
    return chunk;
  };

  function getProject(id) {
    return PROJECTS.find((p) => p.project.id === id) ?? PROJECTS[0];
  }

  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(eventName, eventId) {
      listeners.get(eventName)?.delete(eventId);
    },
  };

  window.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: 'main' },
      currentWebview: { windowLabel: 'main', label: 'main' },
    },
    transformCallback(cb, once = false) {
      const id = ++callbackId;
      callbacks.set(id, (payload) => {
        if (once) callbacks.delete(id);
        cb(payload);
      });
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    convertFileSrc(filePath) {
      return filePath;
    },
    async invoke(cmd, args = {}) {
      hostCalls.push({ cmd, args });
      switch (cmd) {
        case 'plugin:event|listen': {
          const eventName = args.event;
          const handlerId = args.handler;
          if (!listeners.has(eventName)) listeners.set(eventName, new Set());
          listeners.get(eventName).add(handlerId);
          return handlerId;
        }
        case 'plugin:event|unlisten': {
          const eventName = args.event;
          const id = args.eventId;
          listeners.get(eventName)?.delete(id);
          return null;
        }
        case 'plugin:window|set_title':
        case 'plugin:window|set_theme':
        case 'plugin:resources|close':
          return null;

        case 'startup_report':
          return {
            state: 'finished',
            report: {
              dataArea: '/Users/demo/Library/Application Support/durio',
              previousExit: { kind: 'clean' },
              store: { state: 'ready', integrity: 'passed', schema: { kind: 'current', version: 58 } },
              snapshotRestore: false,
              fullBackupRestore: false,
              freshStoreReset: false,
              ledgerReplay: null,
              isolation: { state: 'passed' },
              gateway: { state: 'connected', attempts: 1, protocolVersion: 14, nodeVersion: 'v24.19.2' },
              toolchain: {
                state: 'checked',
                view: {
                  tools: [],
                  commandLineTools: { state: 'present', root: '/Library/Developer/CommandLineTools' },
                  execution: null,
                },
              },
            },
          };

        case 'store_corruption_status':
          return null;

        case 'gateway_status':
          return {
            revision: 1,
            status: {
              state: 'connected',
              gatewayInstanceId: 'gw-synth-1',
              pid: 4201,
              protocolVersion: 14,
              nodeVersion: 'v24.19.2',
              capabilities: { agentProviders: ['pi'] },
            },
          };

        case 'list_projects':
          return args.includeArchived ? PROJECTS : PROJECTS.filter((p) => p.project.archivedAt === null);

        case 'current_project':
          return getProject(currentProjectId);

        case 'open_requested_workspace':
          return null;

        case 'switch_project':
          currentProjectId = args.projectId;
          return getProject(currentProjectId);

        case 'select_workspace': {
          const proj = getProject(currentProjectId);
          const ws = proj.workspaces.find((w) => w.workspace.id === args.workspaceId);
          if (ws) {
            proj.project.activeWorkspaceId = ws.workspace.id;
            proj.activeWorkspace = ws;
          }
          return proj;
        }

        case 'open_workspace':
          return { outcome: 'cancelled' };

        case 'list_project_workspaces': {
          const proj = getProject(args.projectId ?? currentProjectId);
          return proj.workspaces.map((w) => ({
            workspace: w.workspace,
            directory: w.directory,
            active: proj.project.activeWorkspaceId === w.workspace.id,
            instructionsDisabled: false,
            relocation: null,
          }));
        }

        case 'list_runs': {
          if (args.projectId === PROJECT_ARCH_ID) {
            return { runs: [], next: null };
          }
          const runs =
            args.workspaceId != null
              ? ALL_PROJECT_1_RUNS.filter((r) => r.workspaceId === args.workspaceId)
              : ALL_PROJECT_1_RUNS;
          return { runs, next: null };
        }

        case 'task_runs': {
          const matching = ALL_PROJECT_1_RUNS.filter((r) => r.taskId === args.taskId).reverse();
          return matching;
        }

        case 'run_detail': {
          const run = ALL_PROJECT_1_RUNS.find((r) => r.id === args.runId) ?? LAST_RUN;
          return buildRunDetail(run);
        }

        case 'run_readiness':
          return {
            blocked: null,
            isolation: { state: 'passed' },
            modelService: {
              label: 'OpenDesign 合成服务',
              modelId: 'gpt-5.4-synthetic',
              protocol: 'responses',
              baseUrl: 'https://api.example.invalid/v1',
              credentialSource: '登录钥匙串 opendesign',
            },
          };

        case 'price_book':
          return {
            rules: [
              {
                serviceId: 1,
                modelService: 'OpenDesign 合成服务',
                modelId: 'gpt-5.4-synthetic',
                protocol: 'responses',
                version: 1,
                currency: 'USD',
                inputPerMtok: '2.5',
                cachedInputPerMtok: '0.625',
                outputPerMtok: '10.0',
                effectiveAt: NOW - 86400_000 * 30,
                note: '合成验收参考单价',
                savedAt: NOW - 86400_000 * 30,
                priceBookRevision: 1,
              },
            ],
            rates: [
              {
                fromCurrency: 'USD',
                toCurrency: 'CNY',
                version: 1,
                rate: '7.2',
                effectiveAt: NOW - 86400_000,
                note: '合成验收参考汇率',
                savedAt: NOW - 86400_000,
                priceBookRevision: 1,
              },
            ],
          };

        case 'process_recoveries':
          if (args.runId !== LAST_RUN.id) return [];
          return [
            {
              id: 'proc-rec-1',
              runId: LAST_RUN.id,
              target: { kind: 'toolCall', toolCallId: `tc-${LAST_RUN.id}-1` },
              command: 'pnpm --filter @durio/desktop test --watch=false',
              workspaceRoot: WS_1.workspace.rootPath,
              processLeader: 58321,
              processStarted: NOW - 45_000,
              collection: { state: 'pending', running: [58321], detail: '进程组 58321 仍有活跃成员' },
              recordedAt: NOW - 30_000,
              canConfirm: true,
              release: null,
            },
          ];

        case 'workspace_rules':
          return {
            version: 2,
            rules: Array.from({ length: 6 }, (_, idx) => ({
              id: idx + 1,
              path: `/Users/demo/shared-config/rule-${idx + 1}.json`,
              action: 'read',
              purpose: `读取第 ${idx + 1} 项共享构建配置`,
              approvalId: `appr-hist-${idx + 1}`,
              savedAt: NOW - (idx + 1) * 3600_000,
              problem: null,
              disabled: null,
            })),
          };

        case 'review_batches':
        case 'review_batches_for_session':
          return buildReviewBatches();

        case 'verification_view':
          return buildVerificationView();

        case 'task_results':
          return {
            workspaceId: WS_1_ID,
            projectId: PROJECT_1_ID,
            tasks: [
              {
                taskId: 'task-s1',
                createdAt: NOW - 20 * 60_000,
                runCount: 6,
                outcome: 'failed',
                planVersion: 2,
                endedWithGaps: false,
                workspaceLabels: ['durio-core'],
              },
            ],
            judgedAt: NOW - 10_000,
          };

        case 'list_directory': {
          const rel = args.path ?? '';
          if (rel === 'src') {
            return { outcome: 'listed', path: 'src', entries: SRC_FILES, total: SRC_FILES.length, unnamed: 0 };
          }
          return { outcome: 'listed', path: rel, entries: TREE_FILES, total: TREE_FILES.length, unnamed: 0 };
        }

        case 'list_files':
          return {
            outcome: 'listed',
            files: SRC_FILES.map((f) => ({ workspaceId: WS_1_ID, workspaceLabel: 'durio-core', path: f.path })),
            truncated: false,
            unreadable: [],
            skippedWorkspaces: [],
          };

        case 'project_tabs':
          return {
            projectId: PROJECT_1_ID,
            tabs: [{ key: `${WS_1.workspace.rootPath}/src/App.tsx`, path: 'src/App.tsx', workspaceId: WS_1_ID }],
            activeKey: `${WS_1.workspace.rootPath}/src/App.tsx`,
            updatedAt: NOW - 20_000,
          };

        case 'save_project_tabs':
          return {
            projectId: args.projectId ?? PROJECT_1_ID,
            tabs: args.tabs ?? [],
            activeKey: args.activeKey ?? null,
            updatedAt: Date.now(),
          };

        case 'open_file': {
          const filePath = args.path ?? 'src/App.tsx';
          const abs = filePath.startsWith('/') ? filePath : `${WS_1.workspace.rootPath}/${filePath}`;
          return {
            outcome: 'opened',
            file: {
              workspaceId: WS_1_ID,
              path: abs,
              target: abs,
              inWorkspace: filePath.startsWith('/') ? filePath.replace(`${WS_1.workspace.rootPath}/`, '') : filePath,
              version: { sha256: 'sha-app-tsx-1', size: SAMPLE_TSX_CODE.length },
              content: {
                kind: 'text',
                text: SAMPLE_TSX_CODE,
                encoding: 'utf8',
                eol: currentEol,
                mixedEol: false,
                readOnly: null,
              },
            },
          };
        }

        case 'save_file':
          if (args.eol) currentEol = args.eol;
          return { outcome: 'saved', version: { sha256: 'sha-app-tsx-2', size: (args.text ?? '').length } };

        case 'recover_drafts':
        case 'check_files':
        case 'recent_replace_operations':
        case 'list_clone_operations':
        case 'task_history_gaps':
          return [];

        case 'busy_files':
          return { paths: [], workspaceId: args.workspaceId ?? WS_1_ID };

        case 'watch_project':
          return {
            projectId: currentProjectId,
            workspaces: [
              { workspaceId: WS_1_ID, state: { state: 'watching' } },
              { workspaceId: WS_2_ID, state: { state: 'watching' } },
            ],
          };

        case 'git_tree_status':
          return buildGitTreeStatus();

        case 'git_branches':
          return {
            head: { kind: 'branch', name: 'int/desktop-ui-shell-161' },
            branches: [
              { name: 'int/desktop-ui-shell-161', kind: 'local', current: true, occupiedAt: null, unavailable: '已是当前分支' },
              { name: 'main', kind: 'local', current: false, occupiedAt: null, unavailable: null },
              { name: 'ticket/168-right-panel-tabs-and-commands', kind: 'local', current: false, occupiedAt: null, unavailable: null },
            ],
            unavailable: null,
          };

        case 'git_in_progress':
          return { operation: null, mergeMessage: null, continueUnavailable: null, abortUnavailable: null };

        case 'git_history':
          return {
            kind: 'page',
            page: {
              commits: [
                {
                  sha: 'd1dfba99fcf46d91b33ca90e6103ee5d7011707a',
                  title: 'feat(desktop): wire right panel tabs and 23 workbench commands',
                  author: 'durio-agent',
                  time: NOW - 1800_000,
                  merge: false,
                },
              ],
              next: null,
            },
          };

        case 'git_operation_log':
          return { entries: [], marks: [] };

        case 'list_terminals':
        case 'list_active_terminals':
          return terminals;

        case 'start_terminal': {
          const req = args.request ?? {};
          dynamicTerminalSeq += 1;
          const wsId = req.workspaceId ?? WS_1_ID;
          const wsLabel =
            wsId === WS_2_ID ? 'durio-docs' : wsId === WS_3_ID ? 'mobile-sync' : wsId === WS_ARCH_ID ? 'legacy-proto' : 'durio-core';
          const sessionId = `term-sess-${dynamicTerminalSeq}`;
          const instanceId = `term-inst-${dynamicTerminalSeq}`;
          const now = Date.now();
          const created = {
            sessionId,
            workspaceId: wsId,
            workspaceLabel: wsLabel,
            workspaceRemoved: false,
            command: req.command ?? '',
            pty: req.mode?.kind !== 'pipes',
            createdAt: now,
            instance: {
              instanceId,
              seq: 1,
              state: { state: 'running' },
              startedAt: now,
              leader: 55200 + dynamicTerminalSeq,
              stopRequestedAt: null,
              stopReason: null,
              endedAt: null,
              collection: null,
              access: [],
              restartPending: false,
              owner: { kind: 'user' },
            },
            service: null,
          };
          terminalChunks.set(instanceId, []);
          terminals.unshift(created);
          return created;
        }

        case 'terminal_output': {
          const instanceId = args.instanceId ?? 'term-inst-1';
          if (terminalChunks.has(instanceId)) {
            return {
              instanceId,
              chunks: [...terminalChunks.get(instanceId)],
              droppedBytes: 0,
            };
          }
          return {
            instanceId,
            chunks: [
              {
                instanceId,
                index: 0,
                stream: 'terminal',
                data: btoa(TERMINAL_LINES),
              },
            ],
            droppedBytes: 0,
          };
        }

        case 'terminal_input':
          return { kind: 'accepted' };

        case 'resize_terminal':
          return { kind: 'accepted' };

        case 'model_settings':
          return {
            saved: {
              revision: 3,
              savedAt: NOW - 7200_000,
              settings: {
                label: 'OpenDesign 合成服务',
                baseUrl: 'https://api.example.invalid/v1',
                modelId: 'gpt-5.4-synthetic',
                credentialName: 'opendesign',
              },
              serviceId: 1,
              state: 'enabled',
            },
            credential: { state: 'available' },
            active: {
              kind: 'ready',
              source: { kind: 'savedSettings', revision: 3 },
              service: {
                label: 'OpenDesign 合成服务',
                modelId: 'gpt-5.4-synthetic',
                protocol: 'responses',
                baseUrl: 'https://api.example.invalid/v1',
                credentialSource: '登录钥匙串 opendesign',
              },
            },
            keychainService: 'dev.durio.desktop',
          };

        case 'global_instructions':
          return {
            content: '请严格遵循中文工程术语表，并在改动前给出验证计划。',
            enabled: true,
            updatedAt: NOW - 3600_000,
            bytes: 78,
            maxBytes: 32768,
            estimatedTokens: 26,
            containsKnownSecret: false,
            secretWarning: null,
          };

        case 'toolchain_status':
          return {
            tools: [
              {
                registered: {
                  kind: 'node',
                  command: '/usr/local/bin/node',
                  realPath: '/usr/local/bin/node',
                  identity: 'vol1:1001',
                  source: 'path',
                  resources: [],
                },
                registeredAt: NOW - 86400_000,
                check: { state: 'matches' },
              },
            ],
            commandLineTools: { state: 'present', root: '/Library/Developer/CommandLineTools' },
            execution: { verifiedAt: NOW - 3600_000, summary: '已登记工具与磁盘一致' },
          };

        case 'storage_usage':
          return {
            project: {
              projectId: PROJECT_1_ID,
              projectName: 'Durio 工作台壳层',
              coreDbEstimatedBytes: 240_000,
              rowCounts: { runs: 21, toolCalls: 48, modelRequests: 25, changeBatches: 4 },
              exclusiveBlobBytes: 120_000,
              exclusiveBlobCount: 12,
              sharedBlobBytes: 40_000,
              sharedBlobCount: 4,
              providersBytes: 80_000,
              indexBytes: 32_000,
              copiesBytes: 0,
            },
            global: {
              dataArea: '/Users/demo/Library/Application Support/durio',
              coreDbBytes: 512_000,
              blobsBytes: 256_000,
              providersBytes: 128_000,
              backupsBytes: 0,
              backupsCount: 0,
              replacedBytes: 0,
              replacedCount: 0,
              totalBytes: 896_000,
            },
            warnings: [],
          };

        case 'workspace_instructions':
          return {
            workspaceId: args.workspaceId ?? WS_1_ID,
            workspaceLabel: 'durio-core',
            workspaceRoot: WS_1.workspace.rootPath,
            directory: { state: 'available', empty: false },
            masterEnabled: true,
            globalInstructions: { enabled: true, bytes: 78, estimatedTokens: 26, containsKnownSecret: false },
            rootFiles: [
              {
                relPath: 'AGENTS.md',
                loadOrder: 1,
                present: true,
                enabled: true,
                effectiveState: 'willLoad',
                reason: '优先加载根目录 AGENTS.md',
                bytes: 1840,
                injectedBytes: 1840,
                truncated: false,
                estimatedTokens: 460,
                warning: null,
              },
            ],
            onDemandFiles: [],
            onDemandTruncated: false,
            scanWarnings: [],
            byteLimit: 32768,
            ruleFiles: [],
            ruleBudgetLimit: 32768,
            ruleCandidateLimit: 64,
            rulesTruncated: false,
          };

        case 'identify_project':
          return {
            projectId: PROJECT_1_ID,
            projectName: 'Durio 工作台壳层',
            identifiedAt: NOW - 60_000,
            workspaces: [
              {
                workspaceId: WS_1_ID,
                rootPath: WS_1.workspace.rootPath,
                label: 'durio-core',
                identifiedAt: NOW - 60_000,
                status: {
                  state: 'identified',
                  ecosystem: 'tsJs',
                  packageName: { value: '@durio/desktop', sourceFile: 'package.json', identifiedAt: NOW - 60_000 },
                  scripts: [],
                  frameworks: [{ value: 'React 19', sourceFile: 'package.json', identifiedAt: NOW - 60_000 }],
                  packageManager: {
                    state: 'identified',
                    value: 'pnpm',
                    sourceFile: 'pnpm-lock.yaml',
                    declared: 'pnpm@12',
                    lockfiles: ['pnpm-lock.yaml'],
                    identifiedAt: NOW - 60_000,
                  },
                  jsConfigs: [],
                  runtimeConstraints: [],
                  gitRemotes: [],
                  languages: {
                    scannedFiles: 120,
                    recognizedFiles: 112,
                    languages: [{ language: 'TypeScript', files: 92, permille: 821 }],
                    truncated: null,
                    maxFiles: 5000,
                    maxDurationMs: 2000,
                    unreadableEntries: 0,
                    sourceFile: '.',
                    identifiedAt: NOW - 60_000,
                  },
                  issues: [],
                },
              },
            ],
          };

        case 'search_history':
          return {
            query: args.query ?? '',
            mode: 'all',
            hits: [],
            truncated: false,
          };

        case 'quit_view':
          return { revision: 1, id: null, phase: 'idle', resources: [], problems: [] };

        case 'clone_git_readiness':
          return { state: 'ready', gitPath: '/usr/bin/git' };

        case 'earliest_restorable':
          return null;

        case 'count_selected_runs':
          return 0;

        case 'put_draft':
          return Date.now();

        case 'drop_draft':
        case 'await_editor_writes':
        case 'answer_buffer_gate':
        case 'answer_buffer_probe':
        case 'show_file':
        case 'open_repository_root':
          return null;

        default:
          window.__UNHANDLED_COMMANDS__.push({ cmd, args });
          throw new Error(`Unexpected synthetic Tauri invoke: ${cmd}`);
      }
    },
  };
}
