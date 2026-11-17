import type { GitConflict, GitConflictKind, GitOperation } from '@durio/protocol';
import type { GitChangeRow } from './gitChangesView.ts';

export const OPERATION: Record<GitOperation, string> = {
  merge: '合并',
  rebase: '变基',
  cherryPick: 'Cherry-pick',
  revert: 'Revert',
};

const CONFLICT: Record<GitConflictKind, string> = {
  bothModified: '双方修改',
  bothAdded: '双方新增',
  deletedByUs: '当前侧删除，传入侧修改',
  deletedByThem: '当前侧修改，传入侧删除',
  bothDeleted: '双方删除',
  addedByUs: '当前侧新增',
  addedByThem: '传入侧新增',
};

export function gitConflictSummary(operation: GitOperation | null, count: number): string {
  const conflicts = `${count} 个文件有合并冲突`;
  if (operation) return `${OPERATION[operation]}进行中 · ${conflicts}`;
  return count > 0 ? conflicts : '';
}

/** 宿主说面板写操作此刻不可用（`writesUnavailable`）时不提供「标记为已解决」。 */
export function conflictRow(
  conflict: GitConflict,
  pending: Set<string>,
  writesUnavailable: string | null,
): GitChangeRow {
  const badges = conflict.binary ? ['二进制'] : [];
  if (conflict.binary || !['bothModified', 'bothAdded'].includes(conflict.kind)) badges.push('需在终端或由 Agent 处理');
  const reviewing = pending.has(conflict.path);
  if (reviewing) badges.push('待审阅');
  const hint = reviewing ? '仍待审阅：可以标记为已解决，标记不会接受这些改动。' : '';
  const resolve = { action: { kind: 'markResolved' as const, path: conflict.path }, hint };
  const row = { path: conflict.path, status: CONFLICT[conflict.kind], badges };
  return writesUnavailable === null ? { ...row, resolve } : row;
}
