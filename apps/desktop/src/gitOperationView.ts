// 进行中的 Git 操作的收尾（票 99）：继续、中止与标记为已解决的呈现。可用性来自宿主的同一处判定，这里只给文案与动作。
import type { GitInProgress, GitPanelAction, OpenFile } from '@durio/protocol';
import { conflictView } from './conflictView.ts';
import { OPERATION } from './gitConflictView.ts';

/** 执行前需要用户再确认一次的动作。 */
export type GitConfirm = { action: GitPanelAction; text: string; label: string };

export function gitOperationView(progress: GitInProgress | undefined, working: boolean) {
  const operation = progress?.operation;
  if (!progress || !operation)
    return {
      hidden: true,
      title: '',
      continueAction: undefined,
      continueReason: '',
      abortReason: '',
      abortConfirm: undefined,
    };
  const name = OPERATION[operation];
  const abortConfirm: GitConfirm = {
    action: { kind: 'abort' },
    text: `中止${name}：工作区与 index 将回到 ${name} 开始前，期间的冲突解决结果会丢失。中止前不会自动建立检查点。`,
    label: `中止${name}`,
  };
  const blocked = (reason: string | null) => working || reason !== null;
  return {
    hidden: false,
    title: `${name}进行中`,
    continueAction: blocked(progress.continueUnavailable) ? undefined : ({ kind: 'continue' } as const),
    continueReason: progress.continueUnavailable ?? '',
    abortReason: progress.abortUnavailable ?? '',
    abortConfirm: blocked(progress.abortUnavailable) ? undefined : abortConfirm,
  };
}

/** 标记为已解决前核对磁盘内容：仍含冲突标记时要求确认。文件已删除或不是文本时为 null。 */
export function markerConfirm(path: string, text: string | null): GitConfirm | undefined {
  if (text === null || !conflictView(text).hasMarkers) return undefined;
  return {
    action: { kind: 'markResolved', path },
    text: `「${path}」仍含冲突标记；标记为已解决会把带标记的内容暂存。`,
    label: '仍然标记为已解决',
  };
}

export function openedText(file: OpenFile): string | null {
  return file.outcome === 'opened' && file.file.content.kind === 'text' ? file.file.content.text : null;
}
