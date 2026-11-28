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
import type { SessionBatch } from './gitChangesView.ts';
import { gapText, turnText, type Tone } from './runView.ts';
import type { TurnDraft } from './turnContextView.ts';
import type { Notice } from './workspaceView.ts';

export const REVIEW_NOTE =
  '改动已在磁盘上。接受是对所展示版本的审阅决定：不写入任何文件，也不代表 Run 结束或验证通过。磁盘对象或版本变化后，需重新审阅。';

export type FileRow = {
  path: string;
  change: string;
  sources: string[];
  review: { tone: Tone; label: string };
  versions: [string, string][];
  accept: AcceptChanges | undefined;
};

export type BatchCard = {
  title: string;
  status: { tone: Tone; label: string };
  facts: [string, string][];
  files: FileRow[];
  acceptAll: AcceptChanges | undefined;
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

function fileRow(batchId: string, file: ReviewFile): FileRow {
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

/** 一个批次的审阅卡片；标题带上所属 Run 的轮次，同一会话不同 Run 的同号批次可以区分（票 109）。 */
export function batchCard(batch: SessionBatch): BatchCard {
  const result = batch.result
    ? `${batch.result.checkpointId} · 捕获于 ${new Date(batch.result.capturedAt).toISOString()}`
    : '尚未记录';
  return {
    title: `Change Batch #${batch.seq} · ${turnText(batch.turnSeq)}`,
    status: batchStatus(batch),
    facts: [
      ['Run', batch.runId],
      ['基线', batch.baselineId],
      ['批次结果', result],
    ],
    files: batch.files.map((f) => fileRow(batch.batchId, f)),
    acceptAll: acceptAll(batch),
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
