// 文件树多选折叠、目录边界分类（普通目录／嵌套仓库／已登记子工作目录）、集中 busy／脏标签确认与批量汇报（票 158，纯函数）。
import type {
  BatchDeleteOutcome,
  BatchMoveOutcome,
  FileOperationOutcome,
  GitTreeStatus,
  TreeEntry,
} from '@durio/protocol';

export type SelectedTreeItem = {
  key: string;
  workspaceId: string | undefined;
  path: string;
  entry: TreeEntry;
};

export type DirectoryBoundary = 'directory' | 'nestedRepo' | 'subWorkspace';

export type DirectoryBoundaryInfo = {
  kind: DirectoryBoundary;
  /** 是否命中主仓库的嵌套仓库标记（`gitStatus.nested`）。 */
  nestedRepo: boolean;
  /** 若该目录本身是另一个已登记（未软移除）Workspace 根目录，记录其 Workspace ID。 */
  subWorkspaceId?: string;
  /** 界面展示标签；普通子目录为空串。 */
  badge: string;
};

export type BusyHit = {
  workspaceId: string | undefined;
  path: string;
};

export type MoveTargetCandidate = {
  path: string;
  label: string;
  object?: string;
  boundary: DirectoryBoundaryInfo;
  crossesGitRepo: boolean;
  disabledReason?: string;
  expandable: boolean;
  expanded: boolean;
};

export type BatchFailureDetail = {
  workspaceId: string;
  path: string;
  reason: string;
};

export type BatchOperationReport = {
  kind: 'move' | 'delete';
  succeededCount: number;
  failed: BatchFailureDetail[];
  foldedSkipped: Array<{ workspaceId: string; path: string; coveredBy: string }>;
  summary: string;
};

/** 路径 `ancestor` 是否是 `descendant` 的严格分量前缀（`dir` 覆盖 `dir/a.ts`，但不覆盖 `dir-2/a.ts`）。 */
export function isStrictComponentPrefix(ancestor: string, descendant: string): boolean {
  if (!ancestor || ancestor === descendant) return false;
  return descendant.startsWith(`${ancestor}/`);
}

/**
 * 按路径分量且严格限定同一 Workspace 折叠已被选中父目录涵盖的冗余子项（与宿主 `fold_batch_items` 规则同源）：
 * - 重复选择的同一项折叠到自身；
 * - 同 Workspace 下存在更浅层选中祖先时绑定到最浅层活动祖先；
 * - 跨 Workspace 同名路径绝不互相折叠。
 */
export function foldSelectedItems(items: ReadonlyArray<SelectedTreeItem>): {
  effective: SelectedTreeItem[];
  folded: Array<{ item: SelectedTreeItem; coveredBy: string }>;
} {
  const seen = new Set<string>();
  const unique: SelectedTreeItem[] = [];
  const folded: Array<{ item: SelectedTreeItem; coveredBy: string }> = [];

  for (const item of items) {
    const id = `${item.workspaceId ?? ''}\0${item.path}`;
    if (seen.has(id)) {
      folded.push({ item, coveredBy: item.path });
      continue;
    }
    seen.add(id);
    unique.push(item);
  }

  const byWs = new Map<string, Array<{ path: string; depth: number }>>();
  for (const item of unique) {
    if (!item.path) continue;
    const wsKey = item.workspaceId ?? '';
    const depth = item.path.split('/').length;
    const list = byWs.get(wsKey) ?? [];
    list.push({ path: item.path, depth });
    byWs.set(wsKey, list);
  }
  for (const list of byWs.values()) {
    list.sort((a, b) => a.depth - b.depth);
  }

  const effective: SelectedTreeItem[] = [];
  for (const item of unique) {
    const wsKey = item.workspaceId ?? '';
    const depth = item.path ? item.path.split('/').length : 0;
    const candidates = byWs.get(wsKey) ?? [];
    const ancestor = candidates.find((cand) => cand.depth < depth && isStrictComponentPrefix(cand.path, item.path));
    if (ancestor) {
      folded.push({ item, coveredBy: ancestor.path });
    } else {
      effective.push(item);
    }
  }
  return { effective, folded };
}

/** 规范化用户输入的目标目录相对路径（空串、`.`、`/` 均表示根目录）。 */
export function normalizeTargetDir(raw: string): string {
  const trimmed = raw.trim().replace(/^\/+|\/+$/g, '');
  if (trimmed === '' || trimmed === '.') return '';
  return trimmed;
}

/**
 * 区分普通子目录、嵌套仓库（`gitStatus.nested`）与已登记子 Workspace 根目录：
 * - 不凭「同一树根」断言属于同一 Git 仓库；
 * - 优先消费宿主随 `TreeEntry.subWorkspaceId` 返回的事实，并兼容同项目 `roots` 中已列出的子根。
 */
export function directoryBoundary(
  entry: TreeEntry,
  workspaceId: string | undefined,
  rootPath: string | undefined,
  roots: ReadonlyArray<{ workspaceId: string; rootPath: string }> | undefined,
  gitStatus: GitTreeStatus | undefined,
): DirectoryBoundaryInfo {
  if (entry.kind !== 'directory') {
    return { kind: 'directory', nestedRepo: false, badge: '' };
  }
  const nestedRepo = !!gitStatus && gitStatus.state !== 'failed' && gitStatus.nested.includes(entry.path);
  let subWorkspaceId = entry.subWorkspaceId;
  if (!subWorkspaceId && rootPath && roots && roots.length > 1) {
    const abs = `${rootPath.replace(/\/+$/, '')}/${entry.path}`;
    subWorkspaceId = roots.find(
      (r) => r.workspaceId !== workspaceId && r.rootPath.replace(/\/+$/, '') === abs,
    )?.workspaceId;
  }
  if (subWorkspaceId) {
    return {
      kind: 'subWorkspace',
      nestedRepo,
      subWorkspaceId,
      badge: nestedRepo ? '已登记子工作目录 · 嵌套仓库' : '已登记子工作目录',
    };
  }
  if (nestedRepo) {
    return {
      kind: 'nestedRepo',
      nestedRepo: true,
      badge: '嵌套仓库',
    };
  }
  return { kind: 'directory', nestedRepo: false, badge: '' };
}

/** 路径所属的最深嵌套仓库根（无则返回 undefined，表示位于主工作目录层次）。 */
function nestedRepoOwner(nested: ReadonlyArray<string>, path: string): string | undefined {
  let best: string | undefined;
  for (const root of nested) {
    if (path === root || isStrictComponentPrefix(root, path)) {
      if (!best || root.length > best.length) best = root;
    }
  }
  return best;
}

/**
 * 判断同一 Workspace 内源路径与目标目录是否属于同一 Git 仓库：
 * - Git 状态未知或读取失败返回 `'unknown'`，不凭同根臆断；
 * - 跨越嵌套仓库边界（主仓库 <-> 嵌套仓库，或两个不同嵌套仓库之间）返回 `false`。
 */
export function sameGitRepository(
  gitStatus: GitTreeStatus | undefined,
  fromPath: string,
  targetDir: string,
): boolean | 'unknown' {
  if (!gitStatus || gitStatus.state === 'failed') return 'unknown';
  const fromOwner = nestedRepoOwner(gitStatus.nested, fromPath);
  const toOwner = nestedRepoOwner(gitStatus.nested, targetDir);
  if (gitStatus.state === 'notRepository') {
    if (fromOwner !== undefined && fromOwner === toOwner) return true;
    return false;
  }
  return fromOwner === toOwner;
}

export function busyHitKey(hit: BusyHit): string {
  return `${hit.workspaceId ?? ''}\0${hit.path}`;
}

/** 递归收集单个条目（及其所有后代，移动时还含目标冲突路径）命中的全部 busy 文件。 */
export function collectBusyHitsForItem(
  busyPaths: ReadonlyArray<string>,
  workspaceId: string | undefined,
  item: SelectedTreeItem,
  targetDir?: string,
): BusyHit[] {
  const hits: BusyHit[] = [];
  const seen = new Set<string>();
  const addMatching = (targetPath: string) => {
    for (const busy of busyPaths) {
      if (busy === targetPath || isStrictComponentPrefix(targetPath, busy)) {
        if (!seen.has(busy)) {
          seen.add(busy);
          hits.push({ workspaceId, path: busy });
        }
      }
    }
  };
  addMatching(item.path);
  if (targetDir !== undefined) {
    const dest = targetDir ? `${targetDir}/${item.entry.name}` : item.entry.name;
    addMatching(dest);
  }
  return hits;
}

/** 递归收集一组选中条目涉及的全部 busy 文件（去重、按所属 Workspace 严格隔离）。 */
export function collectBusyHits(
  busyForWorkspace: (workspaceId: string | undefined) => ReadonlyArray<string>,
  items: ReadonlyArray<SelectedTreeItem>,
  targetDir?: string,
): BusyHit[] {
  const out: BusyHit[] = [];
  const seen = new Set<string>();
  for (const item of items) {
    const hits = collectBusyHitsForItem(busyForWorkspace(item.workspaceId), item.workspaceId, item, targetDir);
    for (const hit of hits) {
      const k = busyHitKey(hit);
      if (!seen.has(k)) {
        seen.add(k);
        out.push(hit);
      }
    }
  }
  return out;
}

/**
 * 二次提交放行判定（票 158）：严格比对实时 busy 与用户已确认的具体 busy 集合 `confirmedBusyKeys`，
 * 仅放行当前全部 busy 命中均在已确认集合内的条目；确认后新变为 busy 的条目绝不放行。
 */
export function partitionByConfirmedBusy(
  items: ReadonlyArray<SelectedTreeItem>,
  confirmedBusyKeys: ReadonlySet<string>,
  busyForWorkspace: (workspaceId: string | undefined) => ReadonlyArray<string>,
  targetDir?: string,
): {
  allowed: SelectedTreeItem[];
  withheld: Array<{ item: SelectedTreeItem; newBusy: BusyHit[] }>;
} {
  const allowed: SelectedTreeItem[] = [];
  const withheld: Array<{ item: SelectedTreeItem; newBusy: BusyHit[] }> = [];
  for (const item of items) {
    const liveHits = collectBusyHitsForItem(busyForWorkspace(item.workspaceId), item.workspaceId, item, targetDir);
    const unconfirmed = liveHits.filter((hit) => !confirmedBusyKeys.has(busyHitKey(hit)));
    if (unconfirmed.length > 0) {
      withheld.push({ item, newBusy: unconfirmed });
    } else {
      allowed.push(item);
    }
  }
  return { allowed, withheld };
}

/** 把多条路径折叠为简明摘要（供单确认框与通知使用）。 */
export function formatPathSummary(paths: ReadonlyArray<string>, maxShown = 4): string {
  if (paths.length === 0) return '';
  if (paths.length <= maxShown) return paths.join('、');
  return `${paths.slice(0, maxShown).join('、')} 等 ${paths.length} 项`;
}

export function buildBatchMoveReport(
  outcome: Extract<BatchMoveOutcome, { outcome: 'completed' }>,
  withheld: ReadonlyArray<BatchFailureDetail>,
  outcomeText: (o: Exclude<FileOperationOutcome, { outcome: 'done' }>) => string,
): { tone: 'ok' | 'active' | 'err'; summary: string; report?: BatchOperationReport } {
  const failed: BatchFailureDetail[] = [
    ...outcome.failed.map((f) => ({
      workspaceId: f.workspaceId,
      path: f.path,
      reason: f.outcome.outcome === 'done' ? '未知原因' : outcomeText(f.outcome),
    })),
    ...withheld,
  ];
  const foldedSkipped = outcome.folded
    .filter((f) => !f.ancestorSucceeded)
    .map((f) => ({ workspaceId: f.workspaceId, path: f.path, coveredBy: f.coveredBy }));
  const targetLabel = outcome.targetDir || '根目录';
  const okCount = outcome.succeeded.length;

  if (failed.length === 0 && foldedSkipped.length === 0) {
    const summary =
      okCount === 1
        ? `已将 ${outcome.succeeded[0]!.fromPath} 移动到 ${outcome.succeeded[0]!.toPath}`
        : `已将 ${okCount} 项移动到 ${targetLabel}`;
    return { tone: 'ok', summary };
  }

  const reasons = failed.map((f) => `${f.path}：${f.reason}`);
  const foldedNotes = foldedSkipped.map((f) => `${f.path}（父目录 ${f.coveredBy} 未移动，已跳过）`);
  const detailText = [...reasons, ...foldedNotes].join('；');
  const summary =
    okCount > 0
      ? `部分移动完成：已移动 ${okCount} 项到 ${targetLabel}，${failed.length} 项失败／跳过（${detailText}）`
      : `未能移动（${failed.length} 项失败／跳过）：${detailText}`;
  return {
    tone: okCount > 0 ? 'active' : 'err',
    summary,
    report: {
      kind: 'move',
      succeededCount: okCount,
      failed,
      foldedSkipped,
      summary,
    },
  };
}

export function buildBatchDeleteReport(
  outcome: BatchDeleteOutcome,
  withheld: ReadonlyArray<BatchFailureDetail>,
  outcomeText: (o: Exclude<FileOperationOutcome, { outcome: 'done' }>) => string,
): { tone: 'ok' | 'active' | 'err'; summary: string; report?: BatchOperationReport } {
  const failed: BatchFailureDetail[] = [
    ...outcome.failed.map((f) => ({
      workspaceId: f.workspaceId,
      path: f.path,
      reason: f.outcome.outcome === 'done' ? '未知原因' : outcomeText(f.outcome),
    })),
    ...withheld,
  ];
  const foldedSkipped = outcome.folded
    .filter((f) => !f.ancestorSucceeded)
    .map((f) => ({ workspaceId: f.workspaceId, path: f.path, coveredBy: f.coveredBy }));
  const okCount = outcome.succeeded.length;

  if (failed.length === 0 && foldedSkipped.length === 0) {
    const summary =
      okCount === 1
        ? `已将 ${outcome.succeeded[0]!.path} 移到废纸篓（可在访达中恢复）`
        : `已将 ${okCount} 项移到废纸篓（可在访达中恢复）`;
    return { tone: 'ok', summary };
  }

  const reasons = failed.map((f) => `${f.path}：${f.reason}`);
  const foldedNotes = foldedSkipped.map((f) => `${f.path}（父目录 ${f.coveredBy} 未删除，已跳过）`);
  const detailText = [...reasons, ...foldedNotes].join('；');
  const summary =
    okCount > 0
      ? `部分移到废纸篓：已移入 ${okCount} 项（可在访达中恢复），${failed.length} 项失败／跳过（${detailText}）`
      : `未能移到废纸篓（${failed.length} 项失败／跳过）：${detailText}`;
  return {
    tone: okCount > 0 ? 'active' : 'err',
    summary,
    report: {
      kind: 'delete',
      succeededCount: okCount,
      failed,
      foldedSkipped,
      summary,
    },
  };
}
