import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { FileContent, OpenedFile, ProjectView } from '@durio/protocol';
import type { Language, Marker, Tab } from '../editorView.ts';
import {
  MONACO_SEVERITY_ERROR,
  MONACO_SEVERITY_WARNING,
  buildEditorStatusBar,
  createMonacoLayoutGate,
  editorSaveButtonState,
  formatCursorPosition,
  isPositiveRect,
  layoutMonacoInContainer,
  parseBreadcrumb,
  resolveTabEditability,
  syncMonacoTheme,
  toggleLineEnding,
  type MonacoEditorRegistry,
  type MonacoLayoutableEditor,
} from './editorLifecycle.ts';

const LANGUAGES: Language[] = [
  { id: 'typescript', extensions: ['.ts', '.tsx'], aliases: ['TypeScript'] },
  { id: 'markdown', extensions: ['.md'], aliases: ['Markdown'] },
];

function makeTab(
  overrides: Partial<Tab> = {},
  contentOverrides?: Partial<Extract<FileContent, { kind: 'text' }>>,
): Tab {
  const content: FileContent = {
    kind: 'text',
    text: 'const x = 1;\n',
    encoding: 'utf8',
    eol: 'lf',
    mixedEol: false,
    readOnly: null,
    ...contentOverrides,
  };
  const file: OpenedFile = {
    path: '/repo/src/App.tsx',
    target: '/repo/src/App.tsx',
    inWorkspace: 'src/App.tsx',
    version: { sha256: 'abcdef1234567890', size: 13 },
    content,
  };
  return {
    key: '/repo/src/App.tsx',
    workspaceId: 'ws-1',
    file,
    generation: 1,
    base: file.version,
    saved: { revision: 1, eol: 'lf' },
    current: { revision: 1, eol: 'lf' },
    saving: false,
    savedHere: false,
    ...overrides,
  };
}

function makeProject(): ProjectView {
  const ws = {
    workspace: { id: 'ws-1', projectId: 'p-1', rootPath: '/Users/dev/durio-app', registeredAt: 1 },
    directory: { state: 'available' as const, empty: false },
  };
  return {
    project: {
      id: 'p-1',
      name: 'Durio',
      createdAt: 1,
      pinnedAt: null,
      archivedAt: null,
      lastOpenedAt: 2,
      activeWorkspaceId: 'ws-1',
    },
    workspaces: [ws],
    activeWorkspace: ws,
  };
}

test('createMonacoLayoutGate blocks layout when hidden or zero-sized, triggers once on hidden->visible restore and resize', () => {
  assert.equal(isPositiveRect({ width: 0, height: 400 }), false);
  assert.equal(isPositiveRect({ width: 600, height: 0 }), false);
  assert.equal(isPositiveRect({ width: -10, height: 400 }), false);
  assert.equal(isPositiveRect({ width: Number.NaN, height: 400 }), false);
  assert.equal(isPositiveRect({ width: 1, height: 1 }), true);
  assert.equal(isPositiveRect({ width: 640, height: 480 }), true);

  let layoutCount = 0;
  const gate = createMonacoLayoutGate(() => {
    layoutCount += 1;
  });

  // Hidden or zero dimensions must never invoke layout().
  assert.equal(gate.observe(false, { width: 640, height: 480 }), false);
  assert.equal(gate.observe(true, { width: 0, height: 480 }), false);
  assert.equal(gate.observe(true, { width: 640, height: 0 }), false);
  assert.equal(layoutCount, 0);

  // First visible non-zero rect triggers layout() once.
  assert.equal(gate.observe(true, { width: 640, height: 480 }), true);
  assert.equal(layoutCount, 1);

  // Repeated identical visible observation is a no-op.
  assert.equal(gate.observe(true, { width: 640, height: 480 }), false);
  assert.equal(layoutCount, 1);

  // Resizing width alone or height alone while visible each triggers layout() once.
  assert.equal(gate.observe(true, { width: 800, height: 480 }), true);
  assert.equal(layoutCount, 2);
  assert.equal(gate.observe(true, { width: 800, height: 520 }), true);
  assert.equal(layoutCount, 3);

  // Hide while resizing window, then become visible again (even at the same 800x520 size): must recover layout once.
  assert.equal(gate.observe(false, { width: 0, height: 0 }), false);
  assert.equal(layoutCount, 3);
  assert.equal(gate.observe(true, { width: 800, height: 520 }), true);
  assert.equal(layoutCount, 4);

  // Reset forces next visible non-zero observation to lay out again.
  gate.reset();
  assert.equal(gate.observe(true, { width: 800, height: 520 }), true);
  assert.equal(layoutCount, 5);
});

test('layoutMonacoInContainer invokes layout() for both normal and diff Monaco instances inside the target container only', () => {
  const insideNormalNode = { id: 'normal-in' };
  const outsideNormalNode = { id: 'normal-out' };
  const insideDiffNode = { id: 'diff-in' };
  const outsideDiffNode = { id: 'diff-out' };
  const calls: string[] = [];

  const mk = (id: string, node: unknown): MonacoLayoutableEditor => ({
    getContainerDomNode: () => node,
    layout: () => calls.push(id),
  });

  const registry: MonacoEditorRegistry = {
    getEditors: () => [mk('normal-in', insideNormalNode), mk('normal-out', outsideNormalNode)],
    getDiffEditors: () => [mk('diff-in', insideDiffNode), mk('diff-out', outsideDiffNode)],
  };

  const container = {
    contains: (node: unknown) => node === insideNormalNode || node === insideDiffNode,
  };

  const count = layoutMonacoInContainer(container, registry);
  assert.equal(count, 2);
  assert.deepEqual(calls, ['normal-in', 'diff-in']);
});

test('syncMonacoTheme defines durio-light and durio-dark at most once per target and hot-swaps in place', () => {
  const defined: string[] = [];
  const applied: string[] = [];
  const target = {
    defineTheme: (name: string) => defined.push(name),
    setTheme: (name: string) => applied.push(name),
  };

  assert.equal(syncMonacoTheme(target, 'light'), 'durio-light');
  assert.equal(syncMonacoTheme(target, 'dark'), 'durio-dark');
  assert.equal(syncMonacoTheme(target, 'light'), 'durio-light');
  assert.equal(syncMonacoTheme(target, 'dark'), 'durio-dark');

  assert.deepEqual(defined, ['durio-light', 'durio-dark']);
  assert.deepEqual(applied, ['durio-light', 'durio-dark', 'durio-light', 'durio-dark']);
});

test('buildEditorStatusBar projects cursor, encoding, clickable LF/CRLF toggle, language, diagnostics, and read-only watch status', () => {
  assert.equal(formatCursorPosition(undefined), undefined);
  assert.equal(formatCursorPosition({ line: 12, column: 4 }), '行 12, 列 4');

  const markers: Marker[] = [
    {
      severity: MONACO_SEVERITY_ERROR,
      message: 'err1',
      startLineNumber: 2,
      startColumn: 1,
      source: 'ts',
      code: '2322',
    },
    {
      severity: MONACO_SEVERITY_ERROR,
      message: 'err2',
      startLineNumber: 5,
      startColumn: 3,
      source: 'ts',
      code: '2345',
    },
    {
      severity: MONACO_SEVERITY_WARNING,
      message: 'warn1',
      startLineNumber: 8,
      startColumn: 1,
      source: 'ts',
      code: '6133',
    },
  ];

  const editableBar = buildEditorStatusBar(
    makeTab({}, { eol: 'lf', mixedEol: true }),
    LANGUAGES,
    markers,
    { kind: 'watching' },
    { line: 12, column: 4 },
  );

  assert.deepEqual(editableBar.cursor, { line: 12, column: 4, text: '行 12, 列 4' });
  assert.equal(editableBar.encoding, 'UTF-8');
  assert.equal(editableBar.eol?.current, 'LF');
  assert.equal(editableBar.eol?.next, 'crlf');
  assert.equal(editableBar.eol?.mixed, true);
  assert.equal(editableBar.eol?.editable, true);
  assert.equal(editableBar.eol?.label, 'LF（混用）');
  assert.match(editableBar.eol?.toggleAriaLabel ?? '', /CRLF/);
  assert.equal(editableBar.language?.name, 'TypeScript');
  assert.equal(editableBar.language?.capability, '编辑器本地补全与诊断');
  assert.equal(editableBar.diagnostics.total, 3);
  assert.equal(editableBar.diagnostics.errors, 2);
  assert.equal(editableBar.diagnostics.warnings, 1);
  assert.equal(editableBar.diagnostics.tone, 'err');
  assert.equal(editableBar.diagnostics.label, '错误 2 · 警告 1');
  assert.equal(editableBar.sync.readOnly, true);
  assert.equal(editableBar.sync.tone, 'ok');
  assert.equal(editableBar.sync.text, '外部修改监听中');
  assert.equal(editableBar.sync.shortLabel, '监听中');

  // Read-only tab with CRLF and warning-only diagnostics
  const readOnlyTab = makeTab(
    { current: { revision: 1, eol: 'crlf' } },
    { encoding: 'utf8Bom', eol: 'crlf', readOnly: { kind: 'outsideWorkspace' } },
  );
  const roBar = buildEditorStatusBar(
    readOnlyTab,
    LANGUAGES,
    [markers[2]!],
    { kind: 'unavailable', detail: 'no fd' },
    undefined,
  );
  assert.equal(roBar.encoding, 'UTF-8 BOM');
  assert.equal(roBar.eol?.current, 'CRLF');
  assert.equal(roBar.eol?.next, 'lf');
  assert.equal(roBar.eol?.editable, false);
  assert.equal(roBar.diagnostics.tone, 'active');
  assert.equal(roBar.diagnostics.label, '警告 1');
  assert.equal(roBar.readOnlyLabel, '只读：不在工作目录内');
  assert.equal(roBar.sync.readOnly, true);
  assert.equal(roBar.sync.tone, 'err');
  assert.equal(roBar.sync.shortLabel, '监听不可用');

  // No active tab & partial/resyncing sync states
  const emptyBar = buildEditorStatusBar(undefined, LANGUAGES, [], { kind: 'resyncing' });
  assert.equal(emptyBar.eol, undefined);
  assert.equal(emptyBar.encoding, undefined);
  assert.equal(emptyBar.diagnostics.total, 0);
  assert.equal(emptyBar.diagnostics.tone, 'muted');
  assert.equal(emptyBar.diagnostics.label, '诊断 0');
  assert.equal(emptyBar.sync.tone, 'active');
  assert.equal(emptyBar.sync.shortLabel, '重新同步中');

  const partialBar = buildEditorStatusBar(undefined, LANGUAGES, [], {
    kind: 'partial',
    watching: 1,
    unavailable: 1,
    detail: 'dir missing',
  });
  assert.equal(partialBar.sync.tone, 'active');
  assert.equal(partialBar.sync.shortLabel, '部分监听');

  // Null encoding (binary & undecodable), single-error boundary, clean diskOnly vs dirty diskOnly, idle sync, cursor boundaries
  assert.equal(formatCursorPosition({ line: 0, column: 1 }), undefined);
  assert.equal(formatCursorPosition({ line: 1, column: 0 }), undefined);
  assert.equal(formatCursorPosition({ line: 1, column: 1 }), '行 1, 列 1');

  const singleErrorBar = buildEditorStatusBar(
    makeTab({ current: undefined }),
    LANGUAGES,
    [markers[0]!],
    { kind: 'watching' },
    { line: 1, column: 1 },
  );
  assert.equal(singleErrorBar.diagnostics.tone, 'err');
  assert.equal(singleErrorBar.diagnostics.label, '错误 1');
  assert.equal(singleErrorBar.eol?.current, 'LF');
  assert.equal(singleErrorBar.cursor?.text, '行 1, 列 1');

  const binaryTextBar = buildEditorStatusBar(
    makeTab({}, { encoding: null, readOnly: { kind: 'binary' } }),
    LANGUAGES,
    [],
    undefined,
  );
  assert.equal(binaryTextBar.encoding, '二进制（只读）');
  assert.equal(binaryTextBar.language?.name, '纯文本');
  assert.equal(binaryTextBar.sync.shortLabel, '未监听');

  const undecodableBar = buildEditorStatusBar(
    makeTab({}, { encoding: null, readOnly: { kind: 'undecodable' } }),
    LANGUAGES,
    [],
    undefined,
  );
  assert.equal(undecodableBar.encoding, '无法可靠解码');

  const cleanDiskOnlyBar = buildEditorStatusBar(
    makeTab({
      saved: { revision: 1, eol: 'lf' },
      current: { revision: 1, eol: 'lf' },
      diskOnly: true,
    }),
    LANGUAGES,
    [],
    { kind: 'watching' },
  );
  assert.equal(cleanDiskOnlyBar.diskOnlyWarning, undefined);

  const dirtyNotDiskOnlyBar = buildEditorStatusBar(
    makeTab({
      saved: { revision: 1, eol: 'lf' },
      current: { revision: 2, eol: 'lf' },
      diskOnly: false,
    }),
    LANGUAGES,
    [],
    { kind: 'watching' },
  );
  assert.equal(dirtyNotDiskOnlyBar.diskOnlyWarning, undefined);

  const diskOnlyDirtyBar = buildEditorStatusBar(
    makeTab({
      saved: { revision: 1, eol: 'lf' },
      current: { revision: 2, eol: 'lf' },
      diskOnly: true,
    }),
    LANGUAGES,
    [],
    { kind: 'watching' },
  );
  assert.match(diskOnlyDirtyBar.diskOnlyWarning ?? '', /磁盘版本/);
});

test('parseBreadcrumb extracts workspace basename and relative segments cleanly', () => {
  const inside = parseBreadcrumb(makeTab(), makeProject());
  assert.equal(inside.workspaceLabel, 'durio-app');
  assert.deepEqual(inside.segments, ['src', 'App.tsx']);
  assert.equal(inside.outside, false);
  assert.equal(inside.via, '');

  const noProject = parseBreadcrumb(makeTab(), undefined);
  assert.equal(noProject.workspaceLabel, undefined);
  assert.deepEqual(noProject.segments, ['src', 'App.tsx']);

  const unknownWs = parseBreadcrumb(makeTab({ workspaceId: 'ws-missing' }), makeProject());
  assert.equal(unknownWs.workspaceLabel, undefined);

  const outsideTab = makeTab({
    file: {
      path: '/tmp/link.ts',
      target: '/var/tmp/real.ts',
      inWorkspace: null,
      version: { sha256: '11223344', size: 10 },
      content: {
        kind: 'text',
        text: '',
        encoding: 'utf8',
        eol: 'lf',
        mixedEol: false,
        readOnly: { kind: 'outsideWorkspace' },
      },
    },
  });
  const outside = parseBreadcrumb(outsideTab, makeProject());
  assert.equal(outside.workspaceLabel, undefined);
  assert.deepEqual(outside.segments, ['var', 'tmp', 'real.ts']);
  assert.equal(outside.outside, true);
  assert.match(outside.via, /\/tmp\/link\.ts/);
});

test('resolveTabEditability, toggleLineEnding, and named Monaco severity constants serve as single source of truth', () => {
  assert.equal(MONACO_SEVERITY_ERROR, 8);
  assert.equal(MONACO_SEVERITY_WARNING, 4);
  assert.equal(toggleLineEnding('lf'), 'crlf');
  assert.equal(toggleLineEnding('crlf'), 'lf');

  // Editable text tab where current buffer EOL overrides initial disk EOL.
  assert.deepEqual(resolveTabEditability(makeTab({ current: { revision: 2, eol: 'crlf' } }, { eol: 'lf' })), {
    editable: true,
    eol: 'crlf',
    nextEol: 'lf',
  });

  // Editable text tab without current buffer falls back to opened content EOL.
  assert.deepEqual(resolveTabEditability(makeTab({ current: undefined }, { eol: 'crlf' })), {
    editable: true,
    eol: 'crlf',
    nextEol: 'lf',
  });

  // Read-only text tab is non-editable while preserving EOL metadata.
  assert.deepEqual(
    resolveTabEditability(makeTab({ current: undefined }, { eol: 'lf', readOnly: { kind: 'outsideWorkspace' } })),
    { editable: false, eol: 'lf', nextEol: 'crlf' },
  );

  // Non-text binary tab is non-editable with safe LF default.
  const binaryTab: Tab = {
    ...makeTab({ current: undefined }),
    file: {
      path: '/repo/logo.png',
      target: '/repo/logo.png',
      inWorkspace: 'logo.png',
      version: { sha256: 'bin', size: 12 },
      content: { kind: 'binary' },
    },
  };
  assert.deepEqual(resolveTabEditability(binaryTab), { editable: false, eol: 'lf', nextEol: 'crlf' });

  // Non-error/non-warning severities (e.g. Info = 2) are included in total without triggering err/active tones.
  const infoOnlyBar = buildEditorStatusBar(
    makeTab(),
    LANGUAGES,
    [{ severity: 2, message: 'info', startLineNumber: 1, startColumn: 1, source: 'ts', code: '80001' }],
    { kind: 'watching' },
  );
  assert.equal(infoOnlyBar.diagnostics.total, 1);
  assert.equal(infoOnlyBar.diagnostics.errors, 0);
  assert.equal(infoOnlyBar.diagnostics.warnings, 0);
  assert.equal(infoOnlyBar.diagnostics.tone, 'muted');
  assert.equal(infoOnlyBar.diagnostics.label, '诊断 1');
});

test('票 182: editorSaveButtonState highlights Save as primary only when dirty and keeps clean tabs subtle/disabled', () => {
  // Non-editable (read-only or binary) hides save button
  assert.deepEqual(editorSaveButtonState(makeTab(), false), {
    shown: false,
    variant: 'ghost',
    disabled: true,
    label: '保存（⌘S）',
  });

  // Clean editable tab renders ghost + disabled
  assert.deepEqual(editorSaveButtonState(makeTab(), true), {
    shown: true,
    variant: 'ghost',
    disabled: true,
    label: '保存（⌘S）',
  });

  // Dirty editable tab renders primary + enabled
  const dirtyTab = makeTab({ saved: { revision: 1, eol: 'lf' }, current: { revision: 2, eol: 'lf' } });
  assert.deepEqual(editorSaveButtonState(dirtyTab, true), {
    shown: true,
    variant: 'primary',
    disabled: false,
    label: '保存（⌘S）',
  });

  // Dirty saving tab stays primary but disabled with saving label
  const savingTab = makeTab({
    saved: { revision: 1, eol: 'lf' },
    current: { revision: 2, eol: 'lf' },
    saving: true,
  });
  assert.deepEqual(editorSaveButtonState(savingTab, true), {
    shown: true,
    variant: 'primary',
    disabled: true,
    label: '保存中…',
  });
});
