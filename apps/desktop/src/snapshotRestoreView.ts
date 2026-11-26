import type { SnapshotRestoreOptions } from '@durio/protocol';

export type SnapshotChoiceView = { name: string; label: string; selectable: boolean; reason?: string };

export type SnapshotChoicesView = { choices: SnapshotChoiceView[]; empty?: string };

export type SnapshotRestoreConfirm = { title: string; lines: string[] };

/** 快照恢复的可选列表（票 115）：保存时间与 schema 版本；宿主判定不能恢复的快照不可选并写明原因。 */
export function viewSnapshotChoices(options: SnapshotRestoreOptions): SnapshotChoicesView {
  const choices = options.snapshots.map((snapshot) => {
    const reason = snapshot.refusal ?? undefined;
    const version = snapshot.schema.kind === 'version' ? `v${snapshot.schema.version}` : '版本未知';
    return {
      name: snapshot.name,
      label: `${formatSavedAt(snapshot.savedAt)} · ${version}`,
      selectable: reason === undefined,
      ...(reason === undefined ? {} : { reason }),
    };
  });
  return choices.length
    ? { choices }
    : { choices, empty: `${options.dataArea}/backups/ 里没有迁移前快照，无法做快照恢复` };
}

/** 确认框文案；不可选的快照没有确认框。 */
export function confirmSnapshotRestore(
  options: SnapshotRestoreOptions,
  name: string,
): SnapshotRestoreConfirm | undefined {
  const snapshot = options.snapshots.find((s) => s.name === name);
  if (!snapshot || snapshot.schema.kind !== 'version' || snapshot.refusal !== null) return undefined;
  const savedAt = formatSavedAt(snapshot.savedAt);
  return {
    title: '用迁移前快照替换当前核心库？',
    lines: [
      `所选快照保存于 ${savedAt}（v${snapshot.schema.version}）。这之后的记录不在恢复后的库里。`,
      `当前核心库连同 WAL 与共享内存文件会移到 ${options.dataArea}/replaced/ 下以恢复时刻命名的目录保留，不删除；快照文件与 Blob 库不动。`,
      `恢复后 durio 重新启动；快照版本低于本构建时照常迁移，迁移前先另存一份迁移前快照。`,
      `恢复后保存的审批规则会停用，需要在审批规则列表里逐条重新启用：快照之后撤销过的权限不会随恢复生效。`,
    ],
  };
}

/** 本地时间 `YYYY-MM-DD HH:mm:ss`。 */
function formatSavedAt(ms: number): string {
  const at = new Date(ms);
  const two = (n: number) => String(n).padStart(2, '0');
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}
