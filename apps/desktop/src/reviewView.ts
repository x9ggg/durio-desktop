// 按实际版本审阅与接受改动的展示（票 62）：宿主读回的批次、各改动此刻的磁盘版本与接受结果，转换成界面文本与
// 可以发给宿主的接受请求。接受针对的总是「磁盘现在」的版本，宿主接受前会再核对一次。
import type {
  AcceptChanges,
  AcceptOutcome,
  AcceptRefusal,
  BatchReview,
  ChangeKind,
  ChangeSource,
  DiffSide,
  DiskObject,
  FileDiff,
  ObjectVersion,
  ReviewFile,
  ReviewRenameSource,
  ReviewState,
  ShownFile,
  StaleFile,
} from '@durio/protocol';
import { restoreAll } from './restoreView.ts';
import type { SessionBatch } from './gitChangesView.ts';
import { gapText, turnText, type Tone } from './runView.ts';
import type { TurnDraft } from './turnContextView.ts';
import type { IconName, TagTone } from './ui/index.ts';
import type { Notice } from './workspaceView.ts';

export const REVIEW_NOTE =
  '改动已在磁盘上。接受是对所展示版本的审阅决定：不写入任何文件，也不代表 Run 结束或验证通过。磁盘对象或版本变化后，需重新审阅。';

/** 从 Workspace 绝对路径取展示名（末尾目录段）；用于终端分组、审阅来源与 Git 面板标题（票 147）。 */
export function workspaceLabelFromPath(rootPath: string | undefined): string | undefined {
  if (!rootPath) return undefined;
  const trimmed = rootPath.replace(/\/+$/, '');
  if (trimmed === '') return '/';
  const idx = trimmed.lastIndexOf('/');
  return idx >= 0 ? trimmed.slice(idx + 1) : trimmed;
}

/**
 * 审阅列表是否处于多 Workspace 语境（票 147）：
 * 只要项目包含多个 Workspace、当前会话批次跨多个 Workspace、包含非当前选定 Workspace 或已移除 Workspace，
 * 每个批次与每行文件都明确标出所属 Workspace 名称。
 */
export function isMultiWorkspaceReview(
  batches: BatchReview[],
  workspaceCount = 0,
  currentWorkspaceId?: string,
): boolean {
  if (workspaceCount > 1) return true;
  const ids = new Set(batches.map((b) => b.workspaceId));
  if (ids.size > 1) return true;
  return batches.some(
    (b) => b.workspaceRemoved || (currentWorkspaceId !== undefined && b.workspaceId !== currentWorkspaceId),
  );
}

export type FileRow = {
  path: string;
  change: string;
  sources: string[];
  review: { tone: Tone; label: string };
  versions: [string, string][];
  accept: AcceptChanges | undefined;
  /** 多 Workspace 或已移除 Workspace 语境下，每行文件标示来源 Workspace 名称（票 147）。 */
  workspaceLabel?: string;
  workspaceRemoved?: boolean;
};

export type BatchCard = {
  title: string;
  status: { tone: Tone; label: string };
  facts: [string, string][];
  files: FileRow[];
  acceptAll: AcceptChanges | undefined;
  /** 多 Workspace 或已移除 Workspace 语境下的来源标签（票 147）。 */
  workspaceBadge?: string;
  workspaceRemoved: boolean;
  /** 已移除 Workspace 或 Q3 重定位断链时的只读审阅说明（禁止回写恢复，票 147）。 */
  restoreDisabledReason?: string;
};

export function versionText(version: ObjectVersion): string {
  switch (version.kind) {
    case 'file':
      return `文件 · ${version.sha256.slice(0, 12)} · ${version.size}\u00a0字节`;
    case 'directory':
      return '目录';
    case 'symlink':
      return `链接 → ${version.target}`;
    case 'absent':
      return '不存在';
  }
}

export function diskText(disk: DiskObject): string {
  return disk.state === 'read' ? versionText(disk.version) : `读不到：${disk.detail}`;
}

function changeText(change: ChangeKind): string {
  switch (change.kind) {
    case 'created':
      return '新建';
    case 'modified':
      return '修改';
    case 'deleted':
      return '删除';
    case 'renamed':
      return `重命名（自 ${change.from}）`;
    case 'unconfirmed':
      return `结果未确认：${gapText(change.reason)}`;
  }
}

const SOURCE: Record<ChangeSource, string> = {
  includesYourEdits: '含你的修改',
  attributionUncertain: '归属不确定',
  outsideAgentReach: '不在 Agent 写入范围',
  restored: '已恢复',
};

function reviewText(review: ReviewState): { tone: Tone; label: string } {
  if (review.state === 'accepted') {
    const version = review.acceptance.version;
    const shown = version.kind === 'file' ? version.sha256.slice(0, 12) : versionText(version);
    return { tone: 'ok', label: `已接受 · ${shown}` };
  }
  if (review.superseded) return { tone: 'err', label: '待审阅 · 请重新确认当前磁盘版本' };
  return { tone: 'active', label: '待审阅' };
}

/** 可以接受时，使用卡片所展示的对象及版本。 */
function acceptable(file: ReviewFile): ShownFile | undefined {
  if (file.change.kind === 'unconfirmed' || file.current.state !== 'read') return undefined;
  return shownFile(file.path, file.current.version, file.currentObjectIdentity, file.renameSource);
}

function shownFile(
  path: string,
  version: ObjectVersion,
  objectIdentity: string | null,
  renameSource?: ReviewRenameSource,
): ShownFile | undefined {
  const shown = { path, version, objectIdentity };
  if (!renameSource) return shown;
  if (renameSource.current.state !== 'read') return undefined;
  return {
    ...shown,
    renameSource: {
      path: renameSource.path,
      version: renameSource.current.version,
      objectIdentity: renameSource.objectIdentity,
    },
  };
}

function renameSourceFact(source: ReviewRenameSource): [string, string] {
  return ['原路径 · 磁盘现在', `${source.path} · ${diskText(source.current)}`];
}

function fileRow(batchId: string, file: ReviewFile, workspace?: { label: string; removed: boolean }): FileRow {
  const shown = acceptable(file);
  const pending = file.review.state === 'pending';
  const versions: FileRow['versions'] = [
    ['基线', versionText(file.baseline)],
    ['批次结果', file.result ? versionText(file.result) : '未确认'],
    ['磁盘现在', diskText(file.current)],
  ];
  if (file.renameSource) versions.push(renameSourceFact(file.renameSource));
  return {
    path: file.path,
    change: changeText(file.change),
    sources: file.sources.map((s) => SOURCE[s]),
    review: reviewText(file.review),
    versions,
    accept: shown && pending ? { batchId, scope: 'file', files: [shown] } : undefined,
    ...(workspace && { workspaceLabel: workspace.label, workspaceRemoved: workspace.removed }),
  };
}

/** 整批接受：每个改动都可以接受、且至少一个待审阅时，带上全部展示的对象及版本。 */
function acceptAll(batch: BatchReview): AcceptChanges | undefined {
  const files = batch.files.map(acceptable).filter((file) => file !== undefined);
  const pending = batch.files.some((f) => f.review.state === 'pending');
  if (!pending || files.length !== batch.files.length) return undefined;
  return { batchId: batch.batchId, scope: 'batch', files };
}

function batchStatus(batch: BatchReview): { tone: Tone; label: string } {
  if (batch.checkpointClearedAt !== null) return { tone: 'err', label: '检查点已按保留规则清理：改动不能再审阅或恢复' };
  if (!batch.result && batch.state === 'open') {
    return { tone: 'active', label: '写入者仍持有写入归属：命令结束、写入者收束后才能审阅' };
  }
  if (!batch.result) return { tone: 'active', label: '写入者正在收束，或批次结果没能记下：没有可审阅的改动' };
  const total = batch.files.length;
  if (total === 0) return { tone: 'ok', label: '批次结果与基线相同：没有改动' };
  const pending = batch.files.filter((f) => f.review.state === 'pending').length;
  if (pending === 0) return { tone: 'ok', label: `${total} 项改动 · 全部已接受` };
  return { tone: 'active', label: `${total} 项改动 · ${pending} 项待审阅` };
}

/** 一个批次的审阅卡片；标题带上所属 Run 的轮次，多 Workspace 与已移除／Q3 只读批次显式标明来源与限制（票 109／147）。 */
export function batchCard(batch: SessionBatch, options?: { multiWorkspace?: boolean }): BatchCard {
  const result = batch.result
    ? `${batch.result.checkpointId} · 捕获于 ${new Date(batch.result.capturedAt).toISOString()}`
    : '尚未记录';
  const title =
    batch.turnSeq !== undefined
      ? `Change Batch #${batch.seq} · ${turnText(batch.turnSeq)}`
      : `Change Batch #${batch.seq}`;
  const label = batch.workspaceLabel || workspaceLabelFromPath(batch.rootPath) || batch.workspaceId;
  const showWorkspace = Boolean(options?.multiWorkspace || batch.workspaceRemoved);
  const workspaceBadge = batch.workspaceRemoved ? `${label} · Workspace 已移除` : showWorkspace ? label : undefined;
  const restoreDisabledReason = batch.workspaceRemoved
    ? '所属 Workspace 已移除，只能只读查看，不能回写恢复。'
    : batch.relocationReadOnly
      ? (batch.relocationReadOnlyReason ?? '目录重定位后对象身份已断开，此批次仅支持只读审阅，不能回写恢复。')
      : undefined;
  const facts: [string, string][] = [
    ['Run', batch.runId],
    ['基线', batch.baselineId],
    ['批次结果', result],
  ];
  if (showWorkspace) {
    facts.push(['Workspace', batch.workspaceRemoved ? `${label}（Workspace 已移除）` : label]);
  }
  if (batch.relocationReadOnly && restoreDisabledReason) {
    facts.push(['只读审阅', restoreDisabledReason]);
  }
  const fileWorkspace = showWorkspace ? { label, removed: batch.workspaceRemoved } : undefined;
  return {
    title,
    status: batchStatus(batch),
    facts,
    files: batch.files.map((f) => fileRow(batch.batchId, f, fileWorkspace)),
    acceptAll: acceptAll(batch),
    ...(workspaceBadge && { workspaceBadge }),
    workspaceRemoved: batch.workspaceRemoved,
    ...(restoreDisabledReason && { restoreDisabledReason }),
  };
}

function refusalText(reason: AcceptRefusal): string {
  switch (reason.kind) {
    case 'unknownBatch':
      return '批次不存在或不可审阅';
    case 'notSettled':
      return '写入者尚未收束，还没有可接受的已落盘版本';
    case 'notInBatch':
      return `${reason.path} 不是本批次的改动`;
    case 'unconfirmed':
      return `${reason.path} 的结果版本未确认，不能接受`;
    case 'invalidRequest':
      return '接受请求无效';
  }
}

function staleText(file: StaleFile): string {
  return file.shown ? `${file.path}（现在：${diskText(file.now)}）` : `${file.path}（不在所接受的视图中）`;
}

/** 接受请求的结果。 */
export function acceptNotice(outcome: AcceptOutcome): { tone: Tone; text: string } {
  switch (outcome.outcome) {
    case 'accepted':
      return {
        tone: 'ok',
        text: '已接受所展示的版本。这只是审阅决定：没有写入任何文件，不代表 Run 已结束或验证已通过。',
      };
    case 'stale':
      return {
        tone: 'err',
        text: `展示的磁盘对象或版本已过时，没有记录接受：${outcome.files.map(staleText).join('；')}。已刷新，请重新审阅。`,
      };
    case 'refused':
      return { tone: 'err', text: refusalText(outcome.reason) };
  }
}

export type DiffPane = {
  title: string;
  compared: string;
  /** 两侧都是文本时的 Inline Diff 内容；否则只比较版本。 */
  text: { original: string; modified: string } | undefined;
  notes: string[];
  accept: AcceptChanges | undefined;
};

const NOT_TEXT = {
  binary: '（不是文本，按完整文件审阅）',
  tooLarge: '（超过 Inline Diff 上限，只比较版本）',
  notAFile: '',
};

function sideNote(label: string, side: DiffSide): string {
  if (side.kind === 'unreadable') return `${label} · 读不到：${side.detail}`;
  const reason = side.kind === 'notText' ? NOT_TEXT[side.reason] : '';
  return `${label} · ${versionText(side.version)}${reason}`;
}

export function comparedContents(baseline: DiffSide, current: DiffSide, labels: [string, string]) {
  const text =
    baseline.kind === 'text' && current.kind === 'text'
      ? { original: baseline.text, modified: current.text }
      : undefined;
  const notes = [sideNote(labels[0], baseline), sideNote(labels[1], current)];
  return { text, notes };
}

/** 一个改动的 Inline Diff：批次基线对磁盘现在；hunk 只用于导航，接受针对整个文件此刻的版本。 */
export function diffPane(diff: FileDiff, baselineId: string): DiffPane {
  const { baseline, current, renameSource } = diff;
  const { text, notes } = comparedContents(baseline, current, ['基线', '磁盘现在']);
  if (renameSource) notes.push(renameSourceFact(renameSource).join(' · '));
  const shown =
    current.kind === 'unreadable'
      ? undefined
      : shownFile(diff.path, current.version, diff.currentObjectIdentity, renameSource);
  return {
    title: diff.path,
    compared: `批次基线（检查点 ${baselineId}）→ 磁盘现在`,
    text,
    notes,
    accept: shown && { batchId: diff.batchId, scope: 'file', files: [shown] },
  };
}

/** 没有可审阅批次时的说明；有批次时为空（不占位）。 */
export function emptyLine(batches: BatchReview[]): string {
  return batches.length === 0 ? '当前 Workspace 还没有可审阅的 Change Batch。' : '';
}

/** 「让 durio 解决」把草稿填入当前会话输入框后，改动面板显示的提示。 */
export const PREFILLED: Notice = { tone: 'ok', text: '已填入当前会话的输入框，可编辑后发送，或清空草稿取消。' };

/** 草稿变化后改动面板仍应显示的提示：预填的草稿已发送或清空，就不再提示「已填入」。 */
export function noticeAfterDraftChange(notice: Notice | undefined, draft: TurnDraft): Notice | undefined {
  const empty = draft.input === '' && draft.attachments.length === 0;
  return notice === PREFILLED && empty ? undefined : notice;
}

// —— 票 184：设计系统单行文件列表与检查点时间轴纯投影 ——

export type CompactFileTag = {
  readonly label: string;
  readonly tone: TagTone;
};

export type CompactBatchHeader = {
  readonly title: string;
  readonly countLabel: string;
  readonly tone: Tone;
  readonly workspaceLabel?: string;
  readonly workspaceRemoved: boolean;
};

export type CheckpointTimelineEntry = {
  readonly id: string;
  readonly kind: 'current' | 'checkpoint';
  readonly label: string;
  readonly meta: string;
  readonly active: boolean;
  readonly batchId?: string;
  readonly pinned: boolean;
  readonly canPin: boolean;
  readonly canRestore: boolean;
};

/** 拆分文件路径为目录前缀（含尾部 `/`）与文件名，供 `.du-change-dir` + `.du-change-name` 渲染。 */
export function splitFilePath(filePath: string): { dir: string; name: string } {
  const idx = filePath.lastIndexOf('/');
  if (idx < 0) return { dir: '', name: filePath };
  return { dir: filePath.slice(0, idx + 1), name: filePath.slice(idx + 1) };
}

/** 改动类型映射到已登记的设计系统图标名。 */
export function changeRowIcon(change: ChangeKind): IconName {
  if (change.kind === 'created') return 'file';
  if (change.kind === 'deleted') return 'trash';
  return 'pencil';
}

/** 批次紧凑组头：省略 runId/baselineId/ckpt 等调试字段，仅保留批次序、轮次、来源工作目录与审阅计数。 */
export function compactBatchHeader(batch: SessionBatch, multiWorkspace: boolean): CompactBatchHeader {
  const status = batchStatus(batch);
  const title = batch.turnSeq !== undefined ? `第 ${batch.seq} 批 · 第 ${batch.turnSeq} 轮` : `第 ${batch.seq} 批`;
  const showWorkspace = multiWorkspace || batch.workspaceRemoved;
  const label = batch.workspaceLabel || workspaceLabelFromPath(batch.rootPath) || batch.workspaceId;
  return {
    title,
    countLabel: status.label,
    tone: status.tone,
    ...(showWorkspace ? { workspaceLabel: label } : {}),
    workspaceRemoved: batch.workspaceRemoved,
  };
}

const COMPACT_SOURCE: Record<ChangeSource, string> = {
  includesYourEdits: '含你的修改',
  attributionUncertain: '归属不确定',
  outsideAgentReach: '范围外',
  restored: '已恢复',
};

function compactReviewTag(review: ReviewState): CompactFileTag {
  if (review.state === 'accepted') {
    const version = review.acceptance.version;
    const label = version.kind === 'file' ? `已接受 v${version.sha256.slice(0, 6)}` : '已接受';
    return { label, tone: 'default' };
  }
  return { label: review.superseded ? '待审阅 · 已变更' : '待审阅', tone: 'brand' };
}

function changeCompactTag(change: ChangeKind): CompactFileTag | null {
  if (change.kind === 'deleted') return { label: '已移除', tone: 'outline' };
  if (change.kind === 'renamed') return { label: `重命名自 ${change.from}`, tone: 'outline' };
  if (change.kind === 'unconfirmed') return { label: `结果未确认：${gapText(change.reason)}`, tone: 'outline' };
  return null;
}

/** 单行文件条目的紧凑审阅态、不可接受原因与来源 Tag 列表。 */
export function compactFileTags(file: ReviewFile): readonly CompactFileTag[] {
  const tags: CompactFileTag[] = [compactReviewTag(file.review)];
  const changeTag = changeCompactTag(file.change);
  if (changeTag) tags.push(changeTag);
  if (file.current.state === 'unreadable') {
    tags.push({ label: `读不到：${file.current.detail}`, tone: 'outline' });
  }
  if (file.renameSource?.current.state === 'unreadable') {
    tags.push({ label: `原路径读不到：${file.renameSource.current.detail}`, tone: 'outline' });
  }
  for (const source of file.sources) {
    tags.push({ label: COMPACT_SOURCE[source], tone: 'outline' });
  }
  return tags;
}

/** 文件「接受」按钮被禁用时的具体说明，供无障碍与悬浮提示展示。 */
export function acceptDisabledReason(file: ReviewFile): string | undefined {
  if (file.review.state === 'accepted') return '当前版本已接受';
  if (file.change.kind === 'unconfirmed') return `结果未确认（${gapText(file.change.reason)}），不能接受`;
  if (file.current.state === 'unreadable') return `当前磁盘文件读不到（${file.current.detail}），不能接受`;
  if (file.renameSource?.current.state === 'unreadable') {
    return `重命名原路径读不到（${file.renameSource.current.detail}），不能接受`;
  }
  return undefined;
}

/** 合并宿主透传的批次固定态与本地乐观覆盖。 */
export function mergePinnedState(
  contextPinned: Readonly<Record<string, boolean>>,
  overrides: Readonly<Record<string, boolean>>,
): Readonly<Record<string, boolean>> {
  return { ...contextPinned, ...overrides };
}

/** 宿主透传固定态与本地覆盖同步或发生外部变化时清理对应覆盖，避免遮蔽 Trace 页的取消固定。 */
export function prunePinnedOverrides(
  overrides: Readonly<Record<string, boolean>>,
  prevContext: Readonly<Record<string, boolean>>,
  nextContext: Readonly<Record<string, boolean>>,
): Readonly<Record<string, boolean>> {
  let changed = false;
  const next: Record<string, boolean> = {};
  for (const [batchId, value] of Object.entries(overrides)) {
    const synced = nextContext[batchId] === value;
    const contextChanged = prevContext[batchId] !== nextContext[batchId];
    if (synced || contextChanged) {
      changed = true;
    } else {
      next[batchId] = value;
    }
  }
  return changed ? next : overrides;
}

function formatCheckpointMeta(batch: SessionBatch, pinned: boolean): string {
  const parts: string[] = [batch.result ? new Date(batch.result.capturedAt).toISOString().slice(11, 19) : '尚未记录'];
  if (pinned) parts.push('已固定');
  if (batch.checkpointClearedAt !== null) parts.push('已清理');
  return parts.join(' · ');
}

/** 将可见批次投影为 CheckpointList 时间轴节点（首节点固定为「现在」）。 */
export function projectCheckpointTimeline(
  batches: readonly SessionBatch[],
  pinnedMap: Readonly<Record<string, boolean>>,
): readonly CheckpointTimelineEntry[] {
  const head: CheckpointTimelineEntry = {
    id: 'current',
    kind: 'current',
    label: '现在',
    meta: '当前工作区状态',
    active: false,
    pinned: false,
    canPin: false,
    canRestore: false,
  };
  const nodes = batches.map<CheckpointTimelineEntry>((batch) => {
    const pinned = Boolean(pinnedMap[batch.batchId]);
    const canPin =
      batch.checkpointClearedAt === null &&
      !batch.workspaceRemoved &&
      !batch.relocationReadOnly &&
      batch.result !== null;
    return {
      id: batch.batchId,
      kind: 'checkpoint',
      label: `第 ${batch.seq} 批 · ${batch.files.length} 个文件`,
      meta: formatCheckpointMeta(batch, pinned),
      active: pinned,
      batchId: batch.batchId,
      pinned,
      canPin,
      canRestore: Boolean(restoreAll(batch)),
    };
  });
  return [head, ...nodes];
}
