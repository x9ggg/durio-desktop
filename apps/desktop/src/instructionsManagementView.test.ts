// 票 155 Seam ③：项目页「说明文件与规则」管理分节纯视图测试。
import assert from 'node:assert/strict';
import test from 'node:test';
import type { WorkspaceInstructionsView } from '@durio/protocol';
import { isInstructionWatchEvent, projectWorkspaceInstructions } from './instructionsManagementView.ts';

function sampleWorkspaceView(overrides: Partial<WorkspaceInstructionsView> = {}): WorkspaceInstructionsView {
  return {
    workspaceId: 'ws-a',
    workspaceLabel: 'repo-a',
    workspaceRoot: '/repos/repo-a',
    directory: { state: 'available', empty: false },
    masterEnabled: true,
    globalInstructions: {
      enabled: true,
      hasContent: true,
      bytes: 40,
      estimatedTokens: 10,
      containsKnownSecret: false,
      secretWarning: null,
      statusNote: '已启用：严格先于工作目录根说明文件注入（独立 32 KiB 预算）',
    },
    rootFiles: [
      {
        relPath: 'AGENTS.md',
        loadOrder: 1,
        present: true,
        enabled: true,
        effectiveState: 'willLoad',
        reason: '首选根说明文件（优先于 CLAUDE.md）；超过 32768 字节上限，将截断注入',
        bytes: 40000,
        injectedBytes: 32768,
        truncated: true,
        estimatedTokens: 8192,
      },
      {
        relPath: 'CLAUDE.md',
        loadOrder: 2,
        present: true,
        enabled: true,
        effectiveState: 'notLoaded',
        reason: 'Workspace 根目录已有 AGENTS.md，按优先级不加载',
        bytes: 120,
        injectedBytes: null,
        truncated: false,
        estimatedTokens: null,
      },
    ],
    onDemandFiles: [
      { relPath: 'README.md', note: '项目根 README · 需要时读取', bytes: 512 },
      { relPath: 'packages/sub/AGENTS.md', note: '子目录说明文件 · 需要时读取', bytes: 200 },
    ],
    onDemandTruncated: false,
    scanWarnings: [],
    byteLimit: 32768,
    ruleFiles: [],
    ruleBudgetLimit: 32768,
    ruleCandidateLimit: 64,
    rulesTruncated: false,
    ...overrides,
  };
}

test('projectWorkspaceInstructions projects precedence, truncation, preview tokens, on-demand files, and rules slot', () => {
  const proj = projectWorkspaceInstructions(sampleWorkspaceView());

  assert.equal(proj.globalInstructions.badge, '将优先注入');
  assert.match(proj.globalInstructions.estimateText ?? '', /40 字节 · 约 ≈ 10 tokens（预览估算）/);

  assert.equal(proj.rootFiles.length, 2);
  const [agents, claude] = proj.rootFiles;
  assert.equal(agents?.loadOrderLabel, '优先级 #1');
  assert.equal(agents?.stateLabel, '将注入');
  assert.equal(agents?.canToggle, true);
  assert.match(agents?.truncatedBadge ?? '', /32 KiB/);
  assert.match(agents?.sizeSummary ?? '', /40,000 字节 → 预计注入 32,768 字节 · 约 ≈ 8,192 tokens（预览估算）/);

  assert.equal(claude?.loadOrderLabel, '优先级 #2');
  assert.equal(claude?.stateLabel, '未加载');
  assert.match(claude?.reason ?? '', /已有 AGENTS\.md/);

  assert.deepEqual(
    proj.onDemandFiles.map((f) => [f.relPath, f.note, f.sizeText]),
    [
      ['README.md', '项目根 README · 需要时读取', '512 字节'],
      ['packages/sub/AGENTS.md', '子目录说明文件 · 需要时读取', '200 字节'],
    ],
  );
  assert.match(proj.rulesSlot.title, /\.durio\/rules\/\*\.md/);
});

test('master toggle off disables per-file toggles while preserving global instructions active status', () => {
  const proj = projectWorkspaceInstructions(
    sampleWorkspaceView({
      masterEnabled: false,
      rootFiles: [
        {
          relPath: 'AGENTS.md',
          loadOrder: 1,
          present: true,
          enabled: true,
          effectiveState: 'notLoaded',
          reason: '已按 Workspace 关闭说明文件加载',
          bytes: 80,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
        {
          relPath: 'CLAUDE.md',
          loadOrder: 2,
          present: false,
          enabled: true,
          effectiveState: 'absent',
          reason: '工作目录根下未发现 CLAUDE.md',
          bytes: null,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
      ],
    }),
  );

  assert.equal(proj.masterEnabled, false);
  assert.match(proj.masterDetailText, /全局指令仍照常生效/);
  assert.equal(proj.rootFiles[0]?.canToggle, false);
  assert.equal(proj.globalInstructions.badge, '将优先注入');
});

test('disabling AGENTS.md with CLAUDE.md present shows both notLoaded without fallback and surfaces secret warning', () => {
  const proj = projectWorkspaceInstructions(
    sampleWorkspaceView({
      globalInstructions: {
        enabled: true,
        hasContent: true,
        bytes: 40,
        estimatedTokens: 0,
        containsKnownSecret: true,
        secretWarning: '已保存的全局指令命中当前已知的秘密：发送新 Turn 时将拒绝注入并记为缺失',
        statusNote: '已保存内容命中当前已知秘密，Turn 准备将拒绝注入并记为缺失，请先修改或清空',
      },
      rootFiles: [
        {
          relPath: 'AGENTS.md',
          loadOrder: 1,
          present: true,
          enabled: false,
          effectiveState: 'notLoaded',
          reason: '已按单文件开关停用',
          bytes: 80,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
        {
          relPath: 'CLAUDE.md',
          loadOrder: 2,
          present: true,
          enabled: true,
          effectiveState: 'notLoaded',
          reason: 'Workspace 根目录已有 AGENTS.md（已按单文件开关停用），按优先级不回退加载 CLAUDE.md',
          bytes: 60,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
      ],
    }),
  );

  assert.equal(proj.globalInstructions.badge, '命中秘密（已拦截）');
  assert.equal(proj.globalInstructions.tone, 'err');
  assert.equal(proj.globalInstructions.estimateText, undefined);
  assert.match(proj.globalInstructions.secretWarning ?? '', /拒绝注入/);

  assert.equal(proj.rootFiles[0]?.effectiveState, 'notLoaded');
  assert.equal(proj.rootFiles[0]?.enabled, false);
  assert.equal(proj.rootFiles[0]?.canToggle, true);
  assert.equal(proj.rootFiles[1]?.effectiveState, 'notLoaded');
  assert.equal(proj.rootFiles[1]?.enabled, true);
  assert.match(proj.rootFiles[1]?.reason ?? '', /不回退加载 CLAUDE\.md/);
});

test('isInstructionWatchEvent filters to target workspace instruction/README changes and resyncs', () => {
  assert.equal(isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-b', paths: ['AGENTS.md'] }, 'ws-a'), false);
  assert.equal(isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['src/app.ts'] }, 'ws-a'), false);
  assert.equal(isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['AGENTS.md'] }, 'ws-a'), true);
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['packages/sub/CLAUDE.md'] }, 'ws-a'),
    true,
  );
  assert.equal(isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['readme.md'] }, 'ws-a'), true);
  assert.equal(
    isInstructionWatchEvent({ kind: 'resync', workspaceId: 'ws-a', cause: { kind: 'rootChanged' } }, 'ws-a'),
    true,
  );
  // 票 156：真实绝对 OS 监听路径（剥离 workspaceRoot 后匹配顶层 `.durio`、`.durio/rules` 与 `.durio/rules/*.md`）。
  const root = '/repos/repo-a';
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio'] }, 'ws-a', root),
    true,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio/rules'] },
      'ws-a',
      root,
    ),
    true,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio/rules/api.md'] },
      'ws-a',
      root,
    ),
    true,
  );
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/AGENTS.md'] }, 'ws-a', root),
    true,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio/rules/sub/nested.md'] },
      'ws-a',
      root,
    ),
    false,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/sub/.durio/rules/api.md'] },
      'ws-a',
      root,
    ),
    false,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio/rules/notes.txt'] },
      'ws-a',
      root,
    ),
    false,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a/.durio/rules/.md'] },
      'ws-a',
      root,
    ),
    false,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/other/.durio/rules/api.md'] },
      'ws-a',
      root,
    ),
    false,
  );
  assert.equal(
    isInstructionWatchEvent(
      { kind: 'changed', workspaceId: 'ws-a', paths: ['/repos/repo-a-extra/.durio/rules/api.md'] },
      'ws-a',
      root,
    ),
    false,
  );
  // 相对路径回退同样支持顶层 `.durio/rules/*.md`，拒绝嵌套与非 `.md`。
  assert.equal(isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['.durio'] }, 'ws-a'), true);
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['.durio/rules'] }, 'ws-a'),
    true,
  );
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['.durio/rules/api.md'] }, 'ws-a'),
    true,
  );
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['.durio/rules/sub/nested.md'] }, 'ws-a'),
    false,
  );
  assert.equal(
    isInstructionWatchEvent({ kind: 'changed', workspaceId: 'ws-a', paths: ['.durio/rules/notes.txt'] }, 'ws-a'),
    false,
  );
});

test('票 156: projectWorkspaceInstructions projects rule files, patterns, toggles, truncation, invalid/missing reasons, and tokens', () => {
  const proj = projectWorkspaceInstructions(
    sampleWorkspaceView({
      rulesTruncated: true,
      ruleFiles: [
        {
          relPath: '.durio/rules/01-api.md',
          patterns: ['src/api/**/*.ts', 'src/rpc/*.ts', 'src/api/**/*.ts'],
          enabled: true,
          toggleable: true,
          effectiveState: 'active',
          reason: '命中匹配路径时单次注入；单条正文超过 32768 字节上限，将按 UTF-8 字符边界截断',
          bytes: 40000,
          injectedBytes: 32768,
          truncated: true,
          estimatedTokens: 8192,
        },
        {
          relPath: '.durio/rules/02-disabled.md',
          patterns: ['src/ui/**/*.tsx'],
          enabled: false,
          toggleable: true,
          effectiveState: 'disabled',
          reason: '已按单文件开关停用',
          bytes: 120,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
        {
          relPath: '.durio/rules/03-broken.md',
          patterns: [],
          enabled: true,
          toggleable: false,
          effectiveState: 'invalid',
          reason: '缺少有效的 YAML frontmatter',
          bytes: 64,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
        {
          relPath: '.durio/rules/04-escape.md',
          patterns: [],
          enabled: true,
          toggleable: false,
          effectiveState: 'missing',
          reason: '符号链接指向当前 Workspace 之外',
          bytes: null,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
      ],
    }),
  );

  assert.equal(proj.rulesSlot.truncated, true);
  assert.equal(proj.rulesSlot.candidateLimit, 64);
  assert.match(proj.rulesSlot.budgetSummary, /32 KiB.*64 份/);
  assert.equal(proj.rulesSlot.files.length, 4);

  const [active, disabled, invalid, missing] = proj.rulesSlot.files;
  assert.deepEqual(active?.patterns, ['src/api/**/*.ts', 'src/rpc/*.ts']);
  assert.equal(active?.stateLabel, '按需生效');
  assert.equal(active?.tone, 'ok');
  assert.equal(active?.toggleable, true);
  assert.equal(active?.canToggle, true);
  assert.match(active?.truncatedBadge ?? '', /32 KiB 规则预算上限/);
  assert.match(active?.sizeSummary ?? '', /40,000 字节 → 命中时预计注入 32,768 字节 · 约 ≈ 8,192 tokens（预览估算）/);

  assert.equal(disabled?.stateLabel, '已停用');
  assert.equal(disabled?.tone, 'active');
  assert.equal(disabled?.enabled, false);
  assert.equal(disabled?.toggleable, true);
  assert.equal(disabled?.canToggle, true);
  assert.deepEqual(disabled?.patterns, ['src/ui/**/*.tsx']);
  assert.match(disabled?.sizeSummary ?? '', /120 字节（当前不注入）/);

  assert.equal(invalid?.stateLabel, '无效规则');
  assert.equal(invalid?.tone, 'err');
  assert.equal(invalid?.toggleable, false);
  assert.equal(invalid?.canToggle, false);

  assert.equal(missing?.stateLabel, '安全／读取拦截');
  assert.equal(missing?.tone, 'err');
  assert.equal(missing?.toggleable, false);
  assert.equal(missing?.canToggle, false);
  assert.equal(missing?.sizeSummary, undefined);

  // 总开关关闭时，原本可切换的规则全部变为不可切换，但保留原单文件开关勾选态与模式展示。
  const masterOff = projectWorkspaceInstructions(
    sampleWorkspaceView({
      masterEnabled: false,
      ruleFiles: [
        {
          relPath: '.durio/rules/01-api.md',
          patterns: ['src/api/**/*.ts'],
          enabled: true,
          toggleable: true,
          effectiveState: 'disabled',
          reason: '已按 Workspace 关闭说明文件加载',
          bytes: 100,
          injectedBytes: null,
          truncated: false,
          estimatedTokens: null,
        },
      ],
    }),
  );
  assert.equal(masterOff.rulesSlot.files[0]?.canToggle, false);
  assert.equal(masterOff.rulesSlot.files[0]?.enabled, true);
  assert.match(masterOff.rulesSlot.description, /总开关已关闭/);
});
