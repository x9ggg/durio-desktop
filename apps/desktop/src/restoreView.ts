// 拒绝改动＝按检查点恢复的展示（票 63）：给宿主的恢复请求，以及宿主逐项核对后的真实结局。默认任一项冲突即整批
// 暂缓；只恢复无冲突项要用户明确选择，冲突项可以打开 Diff 手动合并（durio 不写入它们）。部分恢复不显示为整批成功。
import type {
  BatchReview,
  RestoreChanges,
  RestoreConflict,
  RestoreItem,
  RestoreOutcome,
  RestoreRecord,
  RestoreRefusal,
  RestoreState,
} from '@durio/protocol';
import { diskText } from './reviewView.ts';
import { gapText, type Tone } from './runView.ts';

export type RestoreNotice = {
  /** 恢复针对的批次（被拒时为所请求的批次）；没有结果时为 undefined。 */
  batchId: string | undefined;
  tone: Tone;
  text: string;
  /** 每一项的实际结局。 */
  items: string[];
  /** 整批暂缓时可以明确选择的「只恢复无冲突项」。 */
  cleanOnly: RestoreChanges | undefined;
  /** 冲突项：可以打开 Diff 手动合并。 */
  merge: string[];
  /** 宿主拒绝了请求，没有开始恢复。 */
  refused: boolean;
};

/** 还没有恢复结果可显示。 */
export const NO_RESTORE: RestoreNotice = {
  batchId: undefined,
  tone: 'ok',
  text: '',
  items: [],
  cleanOnly: undefined,
  merge: [],
  refused: false,
};

/** 在 Agent 写入范围内、可以恢复的改动；范围之外的只是批次期间观察到的改动。 */
const restorable = (batch: BatchReview) => batch.files.filter((f) => !f.sources.includes('outsideAgentReach'));

/** 拒绝一个文件：写入者收束后才有可以恢复的结果；检查点已清理、Workspace 已移除或 Q3 重定位断链的批次不允许回写恢复（票 127／147）。 */
export function restoreFile(batch: BatchReview, path: string): RestoreChanges | undefined {
  if (
    batch.workspaceRemoved ||
    batch.relocationReadOnly ||
    !batch.result ||
    batch.checkpointClearedAt !== null ||
    !restorable(batch).some((f) => f.path === path)
  )
    return undefined;
  return { batchId: batch.batchId, scope: 'file', paths: [path], onConflict: 'holdBatch' };
}

/** 整批拒绝：批次有结果、有可以恢复的改动，且未因移除或 Q3 重定位断链禁用回写恢复。 */
export function restoreAll(batch: BatchReview): RestoreChanges | undefined {
  if (
    batch.workspaceRemoved ||
    batch.relocationReadOnly ||
    !batch.result ||
    batch.checkpointClearedAt !== null ||
    restorable(batch).length === 0
  )
    return undefined;
  return { batchId: batch.batchId, scope: 'batch', paths: [], onConflict: 'holdBatch' };
}

function conflictText(conflict: RestoreConflict): string {
  switch (conflict.kind) {
    case 'changedSince':
      return `批次结果之后又有改动（现在：${diskText(conflict.now)}）`;
    case 'occupied':
      return `${conflict.path} 已被后来的对象占用（现在：${diskText(conflict.now)}）`;
    case 'materialMissing':
      return `恢复材料缺失：${conflict.detail}`;
    case 'unconfirmed':
      return `结果未确认：${gapText(conflict.reason)}`;
    case 'replaced':
      return '该路径上的对象在批次之后被替换过，不是批次写出的那个对象';
    case 'parentMissing':
      return `上级目录 ${conflict.path} 不存在`;
    case 'notWritable':
      return `目录 ${conflict.path} 不可写`;
    case 'directoryNotEmpty':
      return '新建的目录里还有不在本次恢复中的内容';
    case 'mixedSource':
      return '批次期间也有你的保存或文件操作（或其结果未知），来源混合';
  }
}

function itemText({ path, outcome }: RestoreItem): string {
  if (!outcome) return `${path} · 未记下结局（效果未知）`;
  switch (outcome.outcome) {
    case 'restored':
      return outcome.replaced
        ? `${path} · 已恢复（该路径上的对象在批次之后被替换过，内容仍是批次结果）`
        : `${path} · 已恢复`;
    case 'untouched':
      return `${path} · 未动：${outcome.detail}`;
    case 'failed':
      return `${path} · 失败：${outcome.detail}`;
    case 'conflict':
      return `${path} · 冲突：${conflictText(outcome.conflict)}`;
    case 'unknown':
      return `${path} · 未知：${outcome.detail}`;
    case 'outsideAgentReach':
      return `${path} · 保留：不在 Agent 写入范围（批次期间观察到的改动，未恢复）`;
  }
}

const restored = (record: RestoreRecord) => record.items.filter((i) => i.outcome?.outcome === 'restored').length;
/** 整批恢复保留不动的范围外改动：列出，但不在恢复之列。 */
const kept = (record: RestoreRecord) => record.items.filter((i) => i.outcome?.outcome === 'outsideAgentReach').length;

const STATE: Record<RestoreState, string> = {
  held: '整批暂缓（有冲突，未写入）',
  restored: '已全部恢复',
  partial: '部分恢复',
  nothingRestored: '没有任何一项恢复',
  interrupted: '中断（没有记下结束，未记下结局的项效果未知）',
};

/** 恢复的整体状态；中断后已了结的（评审修复 D-1）写明了结时间与要重新审阅。 */
function stateText(record: RestoreRecord): string {
  if (record.state === 'interrupted' && record.settledAt !== null)
    return `恢复中断，未记下结局的项效果未知，请重新审阅 · 了结于 ${new Date(record.settledAt).toISOString()}`;
  return STATE[record.state];
}

function recordText(record: RestoreRecord): { tone: Tone; text: string } {
  const counted = `${restored(record)} / ${record.items.length - kept(record)} 项已恢复`;
  const outside = kept(record) ? `另有 ${kept(record)} 项不在 Agent 写入范围内，保留原样。` : '';
  switch (record.state) {
    case 'restored':
      return {
        tone: 'ok',
        text: `已恢复全部 ${restored(record)} 项为写入前基线的版本；恢复前的版本保留在批次结果检查点中。恢复产生的是新版本：需要重新审阅，旧接受与验证结论不作用于它。${outside}`,
      };
    case 'held':
      return {
        tone: 'err',
        text: '有冲突，整批暂缓：没有写入任何文件。可以只恢复无冲突项，或打开冲突文件的 Diff 手动合并。',
      };
    case 'partial':
      return { tone: 'err', text: `部分恢复（${counted}），不是整批恢复：其余各项见下。` };
    case 'nothingRestored':
      return { tone: 'err', text: `没有任何一项恢复（${counted}）。` };
    case 'interrupted':
      return { tone: 'err', text: `恢复中断：${STATE.interrupted}。请重新审阅后再决定。` };
  }
}

function refusalText(reason: RestoreRefusal): string {
  switch (reason.kind) {
    case 'unknownBatch':
      return '批次不存在或不可审阅，没有开始恢复';
    case 'notSettled':
      return '写入者尚未收束，没有开始恢复';
    case 'writerActive':
      return '另一个写入者正持有这个 Workspace 的写入归属，没有开始恢复；稍后再试';
    case 'stopPending':
      return `Run ${reason.runId} 的命令进程收束尚未确认（停止未决），没有开始恢复`;
    case 'notInBatch':
      return `${reason.path} 不是本批次的改动`;
    case 'invalidRequest':
      return '恢复请求无效';
    case 'checkpointCleared':
      return '检查点已按保留规则清理，没有恢复依据，没有开始恢复';
    case 'workspaceRemoved':
      return '所属 Workspace 已移除，只能只读查看，没有开始恢复';
    case 'relocationIdentityBroken':
      return reason.reason;
  }
}

/** 批次卡片上显示的恢复结果：只显示在它所属的批次上。 */
export function restoreNoticeOn(notice: RestoreNotice, batch: BatchReview): RestoreNotice {
  return notice.batchId === batch.batchId ? notice : NO_RESTORE;
}

/** 列表顶部显示的恢复结果：只有所请求的批次已不在列表里的拒绝，没有卡片可挂。 */
export function restoreNoticeUnplaced(notice: RestoreNotice, batches: BatchReview[]): RestoreNotice {
  return notice.refused && !batches.some((batch) => batch.batchId === notice.batchId) ? notice : NO_RESTORE;
}

/** 恢复请求的结果。 */
export function restoreNotice(outcome: RestoreOutcome, requested: RestoreChanges): RestoreNotice {
  if (outcome.outcome === 'refused') {
    return {
      batchId: requested.batchId,
      tone: 'err',
      text: refusalText(outcome.reason),
      items: [],
      cleanOnly: undefined,
      merge: [],
      refused: true,
    };
  }
  const record = outcome.restore;
  const conflicts = record.items.filter((i) => i.outcome?.outcome === 'conflict').map((i) => i.path);
  const clean = record.state === 'held' && conflicts.length < record.items.length - kept(record);
  return {
    batchId: record.batchId,
    ...recordText(record),
    items: record.items.map(itemText),
    cleanOnly: clean
      ? {
          batchId: record.batchId,
          scope: record.scope,
          paths: record.scope === 'file' ? record.items.map((i) => i.path) : [],
          onConflict: 'cleanOnly',
        }
      : undefined,
    merge: conflicts,
    refused: false,
  };
}

/** 批次卡片上的恢复历史：每次恢复的请求时间与真实结果。 */
export function restoreHistory(batch: BatchReview): [string, string][] {
  return batch.restores.map((record) => [
    `恢复 · ${new Date(record.requestedAt).toISOString()}`,
    `${stateText(record)} · ${restored(record)} / ${record.items.length - kept(record)} 项已恢复` +
      (kept(record) ? ` · 保留 ${kept(record)} 项（不在 Agent 写入范围）` : ''),
  ]);
}
