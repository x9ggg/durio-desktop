import type { FileContent, LineEnding, ProjectView, TextEncoding } from '@durio/protocol';
import {
  editorMode,
  isDirty,
  languageFor,
  readOnlyText,
  syncView,
  type Language,
  type Marker,
  type SyncState,
  type Tab,
} from '../editorView.ts';
import {
  createMonacoThemeController,
  type EffectiveTheme,
  type MonacoThemeController,
  type MonacoThemeName,
  type MonacoThemeTarget,
} from '../theme/index.ts';
import { workspaceDisplayName } from '../workspaceManagementView.ts';

export type ContainerRect = {
  readonly width: number;
  readonly height: number;
};

export type LayoutTarget = {
  layout: () => void;
};

export type MonacoContainerNode<N = unknown> = {
  contains: (node: N) => boolean;
};

export type MonacoLayoutableEditor<N = unknown> = LayoutTarget & {
  getContainerDomNode: () => N;
};

export type MonacoEditorRegistry<N = unknown> = {
  getEditors: () => readonly MonacoLayoutableEditor<N>[];
  getDiffEditors: () => readonly MonacoLayoutableEditor<N>[];
};

export type MonacoLayoutGate = {
  observe: (visible: boolean, rect: ContainerRect) => boolean;
  reset: () => void;
};

export type CursorPosition = {
  readonly line: number;
  readonly column: number;
};

export type EditorEolStatus = {
  readonly current: 'LF' | 'CRLF';
  readonly next: LineEnding;
  readonly mixed: boolean;
  readonly editable: boolean;
  readonly label: string;
  readonly toggleAriaLabel: string;
};

export type EditorDiagnosticsStatus = {
  readonly total: number;
  readonly errors: number;
  readonly warnings: number;
  readonly label: string;
  readonly ariaLabel: string;
  readonly tone: 'muted' | 'active' | 'err';
};

export type EditorSyncStatus = {
  readonly text: string;
  readonly shortLabel: string;
  readonly tone: 'ok' | 'active' | 'err';
  readonly readOnly: true;
};

export type EditorStatusBarView = {
  readonly cursor?: { readonly line: number; readonly column: number; readonly text: string };
  readonly encoding?: string;
  readonly eol?: EditorEolStatus;
  readonly language?: { readonly id: string; readonly name: string; readonly capability: string };
  readonly diagnostics: EditorDiagnosticsStatus;
  readonly sync: EditorSyncStatus;
  readonly readOnlyLabel?: string;
  readonly diskOnlyWarning?: string;
};

export type EditorBreadcrumbPart = {
  readonly path: string;
  readonly label: string;
};

export type EditorBreadcrumb = {
  readonly workspaceLabel?: string;
  readonly segments: readonly string[];
  readonly parts: readonly EditorBreadcrumbPart[];
  readonly outside: boolean;
  readonly via: string;
};

const ENCODING_LABELS: Record<TextEncoding, string> = {
  utf8: 'UTF-8',
  utf8Bom: 'UTF-8 BOM',
  utf16LeBom: 'UTF-16 LE BOM',
  utf16BeBom: 'UTF-16 BE BOM',
};

const SYNC_SHORT_LABELS: Record<SyncState['kind'], string> = {
  idle: '未监听',
  watching: '监听中',
  resyncing: '重新同步中',
  partial: '部分监听',
  unavailable: '监听不可用',
};

const themeControllers = new WeakMap<MonacoThemeTarget, MonacoThemeController>();

/** 判断容器尺寸是否具备有限的正宽度与正高度（零尺寸或隐藏容器返回 false）。 */
export function isPositiveRect(rect: ContainerRect): boolean {
  return Number.isFinite(rect.width) && Number.isFinite(rect.height) && rect.width > 0 && rect.height > 0;
}

/**
 * Monaco 编辑器隐藏恢复与尺寸变化门控：
 * - 容器隐藏或任一维 <= 0 时标记为隐藏，绝不调用 `layout()`；
 * - 从隐藏/未测量恢复到可见且非零尺寸时主动触发一次 `layout()`（即使尺寸与隐藏前相同）；
 * - 持续可见且尺寸不变时不重复调用，尺寸变化时再触发一次。
 */
export function createMonacoLayoutGate(onLayout: () => void): MonacoLayoutGate {
  let lastRect: ContainerRect | undefined;

  return {
    observe(visible: boolean, rect: ContainerRect): boolean {
      if (!visible || !isPositiveRect(rect)) {
        lastRect = undefined;
        return false;
      }
      if (lastRect && lastRect.width === rect.width && lastRect.height === rect.height) {
        return false;
      }
      lastRect = { width: rect.width, height: rect.height };
      onLayout();
      return true;
    },
    reset(): void {
      lastRect = undefined;
    },
  };
}

function layoutMatching<N>(container: MonacoContainerNode<N>, editors: readonly MonacoLayoutableEditor<N>[]): number {
  let count = 0;
  for (const instance of editors) {
    const domNode = instance.getContainerDomNode();
    if ((domNode as unknown) === container || container.contains(domNode)) {
      instance.layout();
      count += 1;
    }
  }
  return count;
}

/** 对挂载在目标容器内的全部普通与 Diff Monaco 实例各触发一次 `layout()`。 */
export function layoutMonacoInContainer<N>(
  container: MonacoContainerNode<N>,
  registry: MonacoEditorRegistry<N>,
): number {
  return layoutMatching(container, registry.getEditors()) + layoutMatching(container, registry.getDiffEditors());
}

/** 每个 Monaco target 复用单一主题控制器，确保 `durio-light`/`durio-dark` 各只定义一次并原位热切换。 */
export function syncMonacoTheme(target: MonacoThemeTarget, effective: EffectiveTheme): MonacoThemeName {
  let controller = themeControllers.get(target);
  if (!controller) {
    controller = createMonacoThemeController(target);
    themeControllers.set(target, controller);
  }
  return controller.apply(effective);
}

export function formatCursorPosition(cursor: CursorPosition | undefined): string | undefined {
  if (!cursor || cursor.line < 1 || cursor.column < 1) return undefined;
  return `行 ${cursor.line}, 列 ${cursor.column}`;
}

function buildDiagnosticsStatus(markers: readonly Marker[]): EditorDiagnosticsStatus {
  let errors = 0;
  let warnings = 0;
  for (const marker of markers) {
    if (marker.severity === 8) errors += 1;
    else if (marker.severity === 4) warnings += 1;
  }
  const total = markers.length;
  const parts: string[] = [];
  if (errors > 0) parts.push(`错误 ${errors}`);
  if (warnings > 0) parts.push(`警告 ${warnings}`);
  const label = parts.length > 0 ? parts.join(' · ') : `诊断 ${total}`;
  const tone = errors > 0 ? 'err' : warnings > 0 ? 'active' : 'muted';
  return {
    total,
    errors,
    warnings,
    label,
    ariaLabel: `编辑器本地诊断：${label}，点击展开或收起诊断列表`,
    tone,
  };
}

function buildSyncStatus(sync: SyncState | undefined): EditorSyncStatus {
  const projected = syncView(sync);
  return {
    text: projected.text,
    shortLabel: sync ? SYNC_SHORT_LABELS[sync.kind] : SYNC_SHORT_LABELS.idle,
    tone: projected.tone,
    readOnly: true,
  };
}

function buildEncodingLabel(content: Extract<FileContent, { kind: 'text' }>): string {
  if (content.encoding) return ENCODING_LABELS[content.encoding];
  return content.readOnly?.kind === 'binary' ? '二进制（只读）' : '无法可靠解码';
}

function buildEolStatus(tab: Tab, content: Extract<FileContent, { kind: 'text' }>): EditorEolStatus {
  const raw = tab.current?.eol ?? content.eol;
  const current = raw === 'crlf' ? 'CRLF' : 'LF';
  const next: LineEnding = raw === 'crlf' ? 'lf' : 'crlf';
  const editable = content.readOnly === null;
  const label = content.mixedEol ? `${current}（混用）` : current;
  return {
    current,
    next,
    mixed: content.mixedEol,
    editable,
    label,
    toggleAriaLabel: editable
      ? `行尾序列 ${current}，点击切换为 ${next.toUpperCase()}`
      : `行尾序列 ${current}（只读文件不可切换）`,
  };
}

function buildCursorStatus(cursor: CursorPosition | undefined) {
  const text = formatCursorPosition(cursor);
  if (!cursor || !text) return undefined;
  return { line: cursor.line, column: cursor.column, text };
}

/** 编辑器底部状态栏纯投影：光标、编码、可切换行尾、语言能力、本地诊断计数与只读监听状态。 */
export function buildEditorStatusBar(
  tab: Tab | undefined,
  languages: Language[],
  markers: readonly Marker[],
  sync: SyncState | undefined,
  cursor?: CursorPosition,
): EditorStatusBarView {
  const diagnostics = buildDiagnosticsStatus(markers);
  const syncStatus = buildSyncStatus(sync);
  if (tab?.file.content.kind !== 'text') {
    return { diagnostics, sync: syncStatus };
  }
  const { content } = tab.file;
  const lang = languageFor(tab.key, languages);
  const mode = editorMode(content, lang.id);
  const cursorStatus = buildCursorStatus(cursor);
  return {
    ...(cursorStatus ? { cursor: cursorStatus } : {}),
    encoding: buildEncodingLabel(content),
    eol: buildEolStatus(tab, content),
    language: {
      id: mode.language,
      name: mode.language === lang.id ? lang.name : '纯文本',
      capability: mode.capability,
    },
    diagnostics,
    sync: syncStatus,
    ...(content.readOnly ? { readOnlyLabel: `只读：${readOnlyText(content.readOnly)}` } : {}),
    ...(tab.diskOnly && isDirty(tab) ? { diskOnlyWarning: '已发送的任务只用了磁盘版本，未包含你的修改' } : {}),
  };
}

/** 面包屑投影：解析所属 Workspace 名称与路径段，保留链接打开提示与工作目录外标示。 */
export function parseBreadcrumb(tab: Tab, project?: ProjectView | null): EditorBreadcrumb {
  const { file } = tab;
  const outside = file.inWorkspace === null;
  const workspace =
    !outside && tab.workspaceId
      ? project?.workspaces.find((w) => w.workspace.id === tab.workspaceId)?.workspace
      : undefined;
  const workspaceLabel = workspace ? workspaceDisplayName(workspace.rootPath) : undefined;
  const rawPath = file.inWorkspace ?? file.target;
  const segments = rawPath.split(/[/\\]/).filter(Boolean);
  let prefix = '';
  const parts: EditorBreadcrumbPart[] = segments.map((label) => {
    prefix = prefix ? `${prefix}/${label}` : label;
    return { path: prefix, label };
  });
  const via = file.path === file.target ? '' : `（经链接 ${file.path} 打开）`;
  return { workspaceLabel, segments, parts, outside, via };
}
