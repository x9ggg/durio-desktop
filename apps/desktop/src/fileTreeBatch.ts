// 文件树多选折叠、目录边界分类（普通目录／嵌套仓库／已登记子工作目录）、集中 busy／脏标签确认与批量汇报（票 158，纯函数）。
import type {
  BatchDeleteOutcome,
  BatchFileItem,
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

export type FoldedTreeItem = {
  item: SelectedTreeItem;
  coveredBy: string;
};

export type FoldedSkippedDetail = {
  workspaceId: string;
  path: string;
  coveredBy: string;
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
  foldedSkipped: FoldedSkippedDetail[];
  summary: string;
};

/** 路径 `ancestor` 是否是 `descendant` 的严格分量前缀（`dir` 覆盖 `dir/a.ts`，但不覆盖 `dir-2/a.ts`）。 */
export function isStrictComponentPrefix(ancestor: string, descendant: string): boolean {
  if (!ancestor || ancestor === descendant) return false;
  return descendant.startsWith(`${ancestor}/`);
}

/** 规范化相对路径分量（去除多余 `/`）；空串、`.`、`..` 或绝对路径返回 undefined。 */
function normalizedRelativePath(path: string): { norm: string; depth: number } | undefined {
  if (!path || path.startsWith('/')) return undefined;
  const parts = path.split('/').filter((segment) => segment !== '' && segment !== '.');
  if (parts.length === 0 || parts.some((segment) => segment === '..')) return undefined;
  return { norm: parts.join('/'), depth: parts.length };
}

/**
 * 按路径分量且严格限定同一 Workspace 折叠已被选中父目录涵盖的冗余子项（与宿主 `fold_batch_items` 规则同源）：
 * - 同一项（含重复出现的子项）存在同 Workspace 更浅层选中祖先时，统一绑定到最浅层活动祖先；
 * - 无更浅祖先的重复选择折叠到自身活动项；
 * - 跨 Workspace 同名路径绝不互相折叠。
 */
export function foldSelectedItems(items: ReadonlyArray<SelectedTreeItem>): {
  effective: SelectedTreeItem[];
  folded: FoldedTreeItem[];
} {
  const candidateSeen = new Set<string>();
  const byWs = new Map<string, Array<{ path: string; depth: number }>>();
  for (const item of items) {
    const parsed = normalizedRelativePath(item.path);
    if (!parsed) continue;
    const wsKey = item.workspaceId ?? '';
    const id = `${wsKey}\0${parsed.norm}`;
    if (candidateSeen.has(id)) continue;
    candidateSeen.add(id);
    const list = byWs.get(wsKey) ?? [];
    list.push({ path: parsed.norm, depth: parsed.depth });
    byWs.set(wsKey, list);
  }
  for (const list of byWs.values()) {
    list.sort((a, b) => a.depth - b.depth);
  }

  const seenActive = new Set<string>();
  const effective: SelectedTreeItem[] = [];
  const folded: FoldedTreeItem[] = [];
  for (const item of items) {
    const wsKey = item.workspaceId ?? '';
    const parsed = normalizedRelativePath(item.path);
    if (parsed) {
      const candidates = byWs.get(wsKey) ?? [];
      const ancestor = candidates.find(
        (cand) => cand.depth < parsed.depth && isStrictComponentPrefix(cand.path, parsed.norm),
      );
      if (ancestor) {
        folded.push({ item, coveredBy: ancestor.path });
        continue;
      }
      const id = `${wsKey}\0${parsed.norm}`;
      if (seenActive.has(id)) {
        folded.push({ item, coveredBy: parsed.norm });
      } else {
        seenActive.add(id);
        effective.push(item);
      }
    } else {
      const id = `${wsKey}\0${item.path}`;
      if (seenActive.has(id)) {
        folded.push({ item, coveredBy: item.path });
      } else {
        seenActive.add(id);
        effective.push(item);
      }
    }
  }
  return { effective, folded };
}

/** 供无批量宿主端点时的退化路径复用，与 Rust `fold_batch_items` 保持一致的祖先优先折叠。 */
export function foldBatchFileItems(items: ReadonlyArray<BatchFileItem>): {
  active: Array<{ item: BatchFileItem; keyPath: string }>;
  folded: Array<{ workspaceId: string; path: string; coveredBy: string; coveredByKey: string }>;
} {
  const candidateSeen = new Set<string>();
  const byWs = new Map<string, Array<{ path: string; depth: number }>>();
  for (const item of items) {
    const parsed = normalizedRelativePath(item.path);
    if (!parsed) continue;
    const id = `${item.workspaceId}\0${parsed.norm}`;
    if (candidateSeen.has(id)) continue;
    candidateSeen.add(id);
    const list = byWs.get(item.workspaceId) ?? [];
    list.push({ path: parsed.norm, depth: parsed.depth });
    byWs.set(item.workspaceId, list);
  }
  for (const list of byWs.values()) {
    list.sort((a, b) => a.depth - b.depth);
  }

  const seenActive = new Set<string>();
  const active: Array<{ item: BatchFileItem; keyPath: string }> = [];
  const folded: Array<{ workspaceId: string; path: string; coveredBy: string; coveredByKey: string }> = [];
  for (const item of items) {
    const parsed = normalizedRelativePath(item.path);
    if (parsed) {
      const candidates = byWs.get(item.workspaceId) ?? [];
      const ancestor = candidates.find(
        (cand) => cand.depth < parsed.depth && isStrictComponentPrefix(cand.path, parsed.norm),
      );
      if (ancestor) {
        folded.push({
          workspaceId: item.workspaceId,
          path: item.path,
          coveredBy: ancestor.path,
          coveredByKey: ancestor.path,
        });
        continue;
      }
      const id = `${item.workspaceId}\0${parsed.norm}`;
      if (seenActive.has(id)) {
        folded.push({
          workspaceId: item.workspaceId,
          path: item.path,
          coveredBy: parsed.norm,
          coveredByKey: parsed.norm,
        });
      } else {
        seenActive.add(id);
        active.push({ item, keyPath: parsed.norm });
      }
    } else {
      const id = `${item.workspaceId}\0${item.path}`;
      if (seenActive.has(id)) {
        folded.push({
          workspaceId: item.workspaceId,
          path: item.path,
          coveredBy: item.path,
          coveredByKey: item.path,
        });
      } else {
        seenActive.add(id);
        active.push({ item, keyPath: item.path });
      }
    }
  }
  return { active, folded };
}

/** 规范化用户输入的目标目录相对路径（空串、`.`、单独 `/` 表示根目录；保留任意以 `/` 开头的绝对路径交由宿主拒绝）。 */
export function normalizeTargetDir(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed === '' || trimmed === '.' || trimmed === '/') return '';
  if (trimmed.startsWith('/')) return trimmed;
  return trimmed.replace(/\/+$/, '');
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

/**
 * 判断同一 Workspace 内源路径与目标目录是否跨越 Git 仓库边界（供「移动到…」标注「不同 Git 仓库」）：
 * - Git 状态未知或读取失败返回 `'unknown'`；
 * - 无论工作目录本身是否为 Git 仓库，只有两端所属的最深嵌套仓库根不同时才跨越边界；
 *   因此在非 Git 工作目录的两个普通目录之间移动返回 `false`，不误报「不同 Git 仓库」。
 */
export function crossesGitRepositoryBoundary(
  gitStatus: GitTreeStatus | undefined,
  fromPath: string,
  targetDir: string,
): boolean | 'unknown' {
  if (!gitStatus || gitStatus.state === 'failed') return 'unknown';
  const fromOwner = nestedRepoOwner(gitStatus.nested, fromPath);
  const toOwner = nestedRepoOwner(gitStatus.nested, targetDir);
  return fromOwner !== toOwner;
}

/** 选择「移动到…」候选列表的默认高亮索引：优先首个可用项，全禁用时退回 0，空列表返回 -1。 */
export function defaultMoveCandidateIndex(candidates: ReadonlyArray<MoveTargetCandidate>): number {
  if (candidates.length === 0) return -1;
  const enabled = candidates.findIndex((c) => !c.disabledReason);
  return Math.max(enabled, 0);
}

/**
 * 解析「移动到…」对话框的提交动作（票 158）：
 * - 有匹配候选且当前高亮项可用 -> 提交该候选路径与对象身份；
 * - 有匹配候选但当前高亮项已禁用 -> 阻止提交（绝不静默回退到原始 `query` 误移入根目录）；
 * - 仅当无任何匹配候选时，才提交用户手动输入的原始路径 `query`。
 */
export function resolveMoveDialogSubmission(
  candidates: ReadonlyArray<MoveTargetCandidate>,
  activeIndex: number,
  query: string,
): { kind: 'submit'; targetDir: string; targetDirObject?: string } | { kind: 'blocked'; reason: string } {
  if (candidates.length > 0) {
    const idx = Math.max(0, Math.min(activeIndex, candidates.length - 1));
    const active = candidates[idx]!;
    if (active.disabledReason) {
      return { kind: 'blocked', reason: active.disabledReason };
    }
    return {
      kind: 'submit',
      targetDir: active.path,
      ...(active.object !== undefined ? { targetDirObject: active.object } : {}),
    };
  }
  return { kind: 'submit', targetDir: query };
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
  extraFoldedSkipped: ReadonlyArray<FoldedSkippedDetail> = [],
): { tone: 'ok' | 'active' | 'err'; summary: string; report?: BatchOperationReport } {
  const failed: BatchFailureDetail[] = [
    ...outcome.failed.map((f) => ({
      workspaceId: f.workspaceId,
      path: f.path,
      reason: f.outcome.outcome === 'done' ? '未知原因' : outcomeText(f.outcome),
    })),
    ...withheld,
  ];
  const foldedSkipped: FoldedSkippedDetail[] = [
    ...outcome.folded
      .filter((f) => !f.ancestorSucceeded)
      .map((f) => ({ workspaceId: f.workspaceId, path: f.path, coveredBy: f.coveredBy })),
    ...extraFoldedSkipped,
  ];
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
  const issueCount = failed.length + foldedSkipped.length;
  const summary =
    okCount > 0
      ? `部分移动完成：已移动 ${okCount} 项到 ${targetLabel}，${issueCount} 项失败／跳过（${detailText}）`
      : `未能移动（${issueCount} 项失败／跳过）：${detailText}`;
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
  extraFoldedSkipped: ReadonlyArray<FoldedSkippedDetail> = [],
): { tone: 'ok' | 'active' | 'err'; summary: string; report?: BatchOperationReport } {
  const failed: BatchFailureDetail[] = [
    ...outcome.failed.map((f) => ({
      workspaceId: f.workspaceId,
      path: f.path,
      reason: f.outcome.outcome === 'done' ? '未知原因' : outcomeText(f.outcome),
    })),
    ...withheld,
  ];
  const foldedSkipped: FoldedSkippedDetail[] = [
    ...outcome.folded
      .filter((f) => !f.ancestorSucceeded)
      .map((f) => ({ workspaceId: f.workspaceId, path: f.path, coveredBy: f.coveredBy })),
    ...extraFoldedSkipped,
  ];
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
  const issueCount = failed.length + foldedSkipped.length;
  const summary =
    okCount > 0
      ? `部分移到废纸篓：已移入 ${okCount} 项（可在访达中恢复），${issueCount} 项失败／跳过（${detailText}）`
      : `未能移到废纸篓（${issueCount} 项失败／跳过）：${detailText}`;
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
