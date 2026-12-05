// 全局磁盘满门禁（票 171）的纯视图投影与代次单调订阅流。
// 结论完全来自宿主 `StorageFullSnapshot` / `StorageFullState`，视图只做投影与有序合并，绝不自动重放旧动作。
import type {
  AffectedStorageVolume,
  StorageFullSnapshot,
  StorageFullSource,
  StorageFullState,
  StorageVolumeRole,
} from '@durio/protocol';

export type StorageFullVolumeLine = {
  key: string;
  roleLabel: string;
  mountPoint: string;
  path: string;
  spaceText: string;
};

export type StorageFullBannerView = {
  title: string;
  ariaLabel: string;
  summary: string;
  sourceLabel: string;
  detail: string;
  volumes: StorageFullVolumeLine[];
};

export type StorageFullFeed = {
  subscribe: (onEvent: (snapshot: StorageFullSnapshot) => void) => Promise<() => void>;
  snapshot: () => Promise<StorageFullSnapshot>;
};

const ROLE_LABEL: Record<StorageVolumeRole, string> = {
  appData: '应用数据区卷',
  workspace: '工作目录卷',
  externalBackup: '外部备份目标卷',
};

const SOURCE_LABEL: Record<StorageFullSource, string> = {
  preflight: '多卷空间预检',
  sqliteFull: '核心库写入满盘（SQLITE_FULL）',
  enospc: '磁盘写入空间耗尽（ENOSPC）',
};

export function formatStorageBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return unit === 0 ? `${Math.round(value)} B` : `${value.toFixed(1)} ${units[unit]}`;
}

export function describeStorageVolume(volume: AffectedStorageVolume): StorageFullVolumeLine {
  return {
    key: `${volume.role}:${volume.volumeId}:${volume.path}`,
    roleLabel: ROLE_LABEL[volume.role],
    mountPoint: volume.mountPoint || volume.path,
    path: volume.path,
    spaceText: `可用 ${formatStorageBytes(volume.availableBytes)}（需至少 ${formatStorageBytes(volume.requiredFreeBytes)}）`,
  };
}

export function describeStorageFull(state: StorageFullState): StorageFullBannerView {
  const title = '磁盘空间不足，已暂停新写入与新任务';
  return {
    title,
    ariaLabel: title,
    summary:
      '新 Run、新改动批次基线、新模型请求与新完整备份已暂停；停止在途执行与撤销授权仍可继续。请释放受影响卷的空间后点击「重新检测」，解封后不会自动重放此前被拒或失败的操作。',
    sourceLabel: SOURCE_LABEL[state.source],
    detail: state.detail,
    volumes: state.volumes.map(describeStorageVolume),
  };
}

/** 按 `generation` 单调合并新快照；旧代次事件绝不覆盖更新的激活或复检解封状态。 */
export function acceptStorageFullSnapshot(
  latestGeneration: number,
  incoming: StorageFullSnapshot,
): { generation: number; state: StorageFullState | null; accepted: boolean } {
  if (incoming.generation <= latestGeneration) {
    return { generation: latestGeneration, state: null, accepted: false };
  }
  return {
    generation: incoming.generation,
    state: incoming.state,
    accepted: true,
  };
}

/** 订阅 `EVENT_STORAGE_FULL` 并拉取初始快照：先订阅再查快照，按 `generation` 单调合并。 */
export function followStorageFull(
  feed: StorageFullFeed,
  onSnapshot: (snapshot: StorageFullSnapshot) => void,
  onError?: (error: unknown) => void,
): () => void {
  let active = true;
  let unlisten: (() => void) | undefined;
  let latestGeneration = -1;

  const reportError = (label: string, error: unknown) => {
    if (!active) return;
    if (onError) onError(error);
    else console.error(`[durio] ${label}：`, error);
  };

  const deliver = (incoming: StorageFullSnapshot) => {
    if (!active) return;
    const merged = acceptStorageFullSnapshot(latestGeneration, incoming);
    if (!merged.accepted) return;
    latestGeneration = merged.generation;
    onSnapshot(incoming);
  };

  const subscribed = feed.subscribe((snapshot) => deliver(snapshot));
  void subscribed.then(
    (stop) => {
      if (!active) stop();
      else unlisten = stop;
    },
    (error: unknown) => reportError('订阅磁盘满事件失败', error),
  );
  void subscribed
    .then(
      () => feed.snapshot(),
      () => feed.snapshot(),
    )
    .then(
      (initial) => deliver(initial),
      (error: unknown) => reportError('读取磁盘满状态快照失败', error),
    );

  return () => {
    active = false;
    unlisten?.();
  };
}
