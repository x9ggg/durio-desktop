// RunsPanel 与 UsageCard 的异步状态控制器：按 Workspace／选择条件／Task 隔离状态与取消在途请求，
// 避免事件刷新引起的重复 IPC 扇出、跨 Workspace 串数据、静默吞错及已清理敏感原文残留。
import type { PriceBook, RunSelection, WorkspaceRules } from '@durio/protocol';
import { selectionOf, type RunPick } from './runListView.ts';
import { earliestRestorableLine } from './runView.ts';
import type { UsageSummary } from './usageView.ts';

export type SelectedRunCountState = {
  workspaceId: string | undefined;
  date: string | undefined;
  count: number | undefined;
  error: string | undefined;
};

const EMPTY_SELECTED_COUNT: SelectedRunCountState = {
  workspaceId: undefined,
  date: undefined,
  count: undefined,
  error: undefined,
};

/**
 * 票 134：「某日期之前的全部」计数控制器。
 *
 * 只在选择条件（`workspaceId` 与 `before` 日期）真正变化时向宿主调用 `count_selected_runs`，
 * 不随每次 `EVENT_RUN_CHANGED`（`revision`）或翻页重算：
 * - 翻页期间有新 Run 写入时：
 *   1. 若所选日期在过去，新写入的 Run 的 `acceptedAt` 晚于该日零点，原本就不会进入选中集合，数字不变；
 *   2. 若所选日期在未来，界面保持选定该日期时的计数快照，不因流式状态变化反复查库；清空再重选或更改日期会重新计数，
 *      实际预演、清理、彻底清除与导出在宿主执行时始终按当时数据库重新求出集合；
 *   3. 逐个勾选 Run（`pick.kind === 'runs'`）不调用 `count_selected_runs`，翻页与新 Run 写入不改变已勾选的集合与个数。
 */
export function followSelectedRunCount(
  countRuns: (workspaceId: string, selection: Extract<RunSelection, { kind: 'before' }>) => Promise<number>,
  onState: (state: SelectedRunCountState) => void,
) {
  let lastKey: string | undefined;
  let seq = 0;
  return {
    sync(workspaceId: string | undefined, pick: RunPick): Promise<void> {
      const selection = selectionOf(pick);
      const key =
        workspaceId !== undefined && pick.kind === 'before' && selection?.kind === 'before'
          ? `${workspaceId}\0${pick.date}`
          : undefined;
      if (key === lastKey) return Promise.resolve();
      lastKey = key;
      const mySeq = ++seq;
      if (key === undefined || workspaceId === undefined || pick.kind !== 'before' || selection?.kind !== 'before') {
        onState(EMPTY_SELECTED_COUNT);
        return Promise.resolve();
      }
      const date = pick.date;
      onState({ workspaceId, date, count: undefined, error: undefined });
      return countRuns(workspaceId, selection).then(
        (count) => {
          if (mySeq === seq) onState({ workspaceId, date, count, error: undefined });
        },
        (error: unknown) => {
          if (mySeq === seq) onState({ workspaceId, date, count: undefined, error: String(error) });
        },
      );
    },
    cancel() {
      seq += 1;
      lastKey = undefined;
    },
  };
}

export const EMPTY_PRICE_BOOK: PriceBook = { rules: [], rates: [] };

export type PriceBookState = {
  book: PriceBook;
  error: string | undefined;
};

/**
 * 票 75：参考价格规则与汇率。只在初始挂载与模型服务面板保存新版本（`PRICE_BOOK_CHANGED`）时读取，
 * 不随每次 `EVENT_RUN_CHANGED`（`revision`）重复读取，避免每次 Run 变化产生新 `book` 引用并触发 `TaskUsageCard` 双倍 IPC。
 */
export function followPriceBook(readBook: () => Promise<PriceBook>, onState: (state: PriceBookState) => void) {
  let book: PriceBook = EMPTY_PRICE_BOOK;
  let seq = 0;
  return {
    refresh(): Promise<void> {
      const mySeq = ++seq;
      return readBook().then(
        (next) => {
          if (mySeq !== seq) return;
          book = next;
          onState({ book, error: undefined });
        },
        (error: unknown) => {
          if (mySeq !== seq) return;
          onState({ book, error: String(error) });
        },
      );
    },
    cancel() {
      seq += 1;
    },
  };
}

export type TaskUsageState = {
  taskId: string | undefined;
  summary: UsageSummary | undefined;
  error: string | undefined;
};

/** Task 用量汇总的读取控制器：只采纳最新一次读取结果，切 Task 时隔离旧结果，错误显式上报。 */
export function followTaskUsage(
  readUsage: (taskId: string, book: PriceBook) => Promise<UsageSummary>,
  onState: (state: TaskUsageState) => void,
) {
  let seq = 0;
  return {
    load(taskId: string, book: PriceBook): Promise<void> {
      const mySeq = ++seq;
      return readUsage(taskId, book).then(
        (summary) => {
          if (mySeq === seq) onState({ taskId, summary, error: undefined });
        },
        (error: unknown) => {
          if (mySeq === seq) onState({ taskId, summary: undefined, error: String(error) });
        },
      );
    },
    cancel() {
      seq += 1;
    },
  };
}

export type WorkspaceRulesState = {
  workspaceId: string | undefined;
  rules: WorkspaceRules | undefined;
  error: string | undefined;
};

export type WorkspaceRulesHost = {
  read: (workspaceId: string) => Promise<WorkspaceRules>;
  remove: (ruleId: number) => Promise<WorkspaceRules>;
  enable: (ruleId: number) => Promise<WorkspaceRules>;
};

/** Workspace 规则控制器：切 Workspace 立刻清空旧规则与旧错误，读／删／重启用带 epoch 与序号保护，读取失败显式呈现。 */
export function followWorkspaceRules(host: WorkspaceRulesHost, onState: (state: WorkspaceRulesState) => void) {
  let state: WorkspaceRulesState = { workspaceId: undefined, rules: undefined, error: undefined };
  let epoch = 0;
  let seq = 0;
  const emit = (next: WorkspaceRulesState) => {
    state = next;
    onState(state);
  };
  const mutate = (work: () => Promise<WorkspaceRules>): Promise<void> => {
    if (state.workspaceId === undefined) return Promise.resolve();
    const workspaceId = state.workspaceId;
    const myEpoch = epoch;
    seq += 1;
    return work().then(
      (after) => {
        if (myEpoch !== epoch) return;
        seq += 1;
        emit({ workspaceId, rules: after, error: undefined });
      },
      (error: unknown) => {
        if (myEpoch !== epoch) return;
        emit({ workspaceId, rules: state.rules, error: String(error) });
      },
    );
  };
  return {
    sync(workspaceId: string | undefined): Promise<void> {
      if (workspaceId !== state.workspaceId) {
        epoch += 1;
        emit({ workspaceId, rules: undefined, error: undefined });
      }
      const myEpoch = epoch;
      const mySeq = ++seq;
      if (workspaceId === undefined) return Promise.resolve();
      return host.read(workspaceId).then(
        (rules) => {
          if (myEpoch === epoch && mySeq === seq) emit({ workspaceId, rules, error: undefined });
        },
        (error: unknown) => {
          if (myEpoch === epoch && mySeq === seq) emit({ workspaceId, rules: state.rules, error: String(error) });
        },
      );
    },
    remove: (ruleId: number) => mutate(() => host.remove(ruleId)),
    enable: (ruleId: number) => mutate(() => host.enable(ruleId)),
    cancel() {
      epoch += 1;
      seq += 1;
    },
  };
}

export type EarliestRestorableState = {
  workspaceId: string | undefined;
  line: string;
  error: string | undefined;
};

/** 「最早可恢复到」控制器：切 Workspace 立即重置，取消旧请求，错误与正常说明分开呈现。 */
export function followEarliestRestorable(
  readEarliest: (workspaceId: string) => Promise<number | null>,
  onState: (state: EarliestRestorableState) => void,
) {
  let currentWorkspace: string | undefined;
  let epoch = 0;
  let seq = 0;
  return {
    sync(workspaceId: string): Promise<void> {
      if (workspaceId !== currentWorkspace) {
        currentWorkspace = workspaceId;
        epoch += 1;
        onState({ workspaceId, line: '', error: undefined });
      }
      const myEpoch = epoch;
      const mySeq = ++seq;
      return readEarliest(workspaceId).then(
        (at) => {
          if (myEpoch === epoch && mySeq === seq) {
            onState({ workspaceId, line: earliestRestorableLine(at), error: undefined });
          }
        },
        (error: unknown) => {
          if (myEpoch === epoch && mySeq === seq) {
            onState({ workspaceId, line: '', error: String(error) });
          }
        },
      );
    },
    cancel() {
      epoch += 1;
      seq += 1;
    },
  };
}

export type ClearableContentState<T> = {
  value: T | undefined;
  error: string | undefined;
};

/**
 * 可被内容清理清空的按需详情（Turn 上下文原文、ToolCall 输出、Attempt 请求与响应）：
 * 一旦所属 Run 变为 `cleared === true`，立即清空已展开的原文与错误，并丢弃仍在途的读取结果，避免已清理的敏感原文留在界面。
 * 读取失败（例如 Blob 校验失败返回「内容损坏：内容与标识不符」）时同样清空旧值，绝不把过时正常内容与错误并排展示（票 152）。
 */
export function followClearableContent<T>(onState: (state: ClearableContentState<T>) => void) {
  let cleared = false;
  let seq = 0;
  let state: ClearableContentState<T> = { value: undefined, error: undefined };
  const emit = (next: ClearableContentState<T>) => {
    state = next;
    onState(state);
  };
  return {
    setCleared(nextCleared: boolean) {
      cleared = nextCleared;
      if (cleared) {
        seq += 1;
        if (state.value !== undefined || state.error !== undefined) {
          emit({ value: undefined, error: undefined });
        }
      }
    },
    load(read: () => Promise<T>): Promise<void> {
      if (cleared) return Promise.resolve();
      const mySeq = ++seq;
      return read().then(
        (value) => {
          if (!cleared && mySeq === seq) emit({ value, error: undefined });
        },
        (error: unknown) => {
          if (!cleared && mySeq === seq) emit({ value: undefined, error: String(error) });
        },
      );
    },
    cancel() {
      seq += 1;
    },
  };
}
