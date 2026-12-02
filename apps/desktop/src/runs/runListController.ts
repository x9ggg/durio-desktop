import type { RunPage, RunSummary } from '@durio/protocol';
import { EMPTY_RUN_LIST, readNextPage, rereadRunList, type RunList } from '../runListView.ts';
import { sessionKey } from './sessionTree.ts';

export type RunListState = {
  scopeKey: string | undefined;
  list: RunList;
  hasMore: boolean;
  loading: boolean;
  loadingMore: boolean;
  lastPageAddedSessions: number | undefined;
  error: string | undefined;
};

export const INITIAL_RUN_LIST_STATE: RunListState = {
  scopeKey: undefined,
  list: EMPTY_RUN_LIST,
  hasMore: false,
  loading: false,
  loadingMore: false,
  lastPageAddedSessions: undefined,
  error: undefined,
};

export type ScopedRunPageReader = (scopeKey: string, after: number | null) => Promise<RunPage>;

export type RunListController = {
  setScope: (scopeKey: string | undefined) => void;
  reread: () => Promise<void>;
  loadMore: () => Promise<void>;
  cancel: () => void;
};

type ListBox = {
  state: RunListState;
  pages: number;
  seq: number;
  emit: (next: RunListState) => void;
};

function uniqueSessionCount(runs: readonly RunSummary[]): number {
  const keys = new Set<string>();
  for (const run of runs) {
    keys.add(sessionKey(run.projectId, run.sessionId));
  }
  return keys.size;
}

function loadedListState(scopeKey: string, list: RunList, lastPageAddedSessions: number | undefined): RunListState {
  return {
    scopeKey,
    list,
    hasMore: list.next !== null,
    loading: false,
    loadingMore: false,
    lastPageAddedSessions,
    error: undefined,
  };
}

async function runGuardedListFetch(
  box: ListBox,
  scope: string,
  pendingPatch: Pick<RunListState, 'loading' | 'loadingMore'>,
  fetchNext: () => Promise<{ next: RunList; addedSessions: number | undefined }>,
): Promise<void> {
  const mySeq = ++box.seq;
  box.emit({ ...box.state, ...pendingPatch, error: undefined });
  try {
    const { next, addedSessions } = await fetchNext();
    if (mySeq !== box.seq) return;
    box.pages = next.pages;
    box.emit(loadedListState(scope, next, addedSessions));
  } catch (err: unknown) {
    if (mySeq !== box.seq) return;
    box.emit({ ...box.state, loading: false, loadingMore: false, error: String(err) });
  }
}

/**
 * 作用域隔离的 100-Run 分页列表控制器：
 * - 显式暴露 `hasMore`（`RunPage.next !== null`），翻页新增 0 会话时仍保持可用；
 * - 切项目或切筛选当帧递增 seq 并重置状态，迟到回包与迟到错误绝不回灌进新作用域。
 */
export function createRunListController(
  readPage: ScopedRunPageReader,
  onState: (state: RunListState) => void,
): RunListController {
  const box: ListBox = {
    state: INITIAL_RUN_LIST_STATE,
    pages: 1,
    seq: 0,
    emit(next) {
      box.state = next;
      onState(next);
    },
  };

  const setScope = (nextScopeKey: string | undefined) => {
    if (nextScopeKey === box.state.scopeKey) return;
    box.seq += 1;
    box.pages = 1;
    box.emit({ ...INITIAL_RUN_LIST_STATE, scopeKey: nextScopeKey });
  };

  const reread = async () => {
    const scope = box.state.scopeKey;
    if (scope === undefined) return;
    const pagesToRead = box.pages;
    await runGuardedListFetch(box, scope, { loading: true, loadingMore: false }, async () => {
      const next = await rereadRunList((after) => readPage(scope, after), pagesToRead);
      return { next, addedSessions: undefined };
    });
  };

  const loadMore = async () => {
    const scope = box.state.scopeKey;
    if (scope === undefined || !box.state.hasMore || box.state.loadingMore) return;
    const before = box.state.list;
    const beforeSessions = uniqueSessionCount(before.runs);
    await runGuardedListFetch(box, scope, { loading: false, loadingMore: true }, async () => {
      const next = await readNextPage(before, (after) => readPage(scope, after));
      return { next, addedSessions: uniqueSessionCount(next.runs) - beforeSessions };
    });
  };

  const cancel = () => {
    box.seq += 1;
  };

  return { setScope, reread, loadMore, cancel };
}
