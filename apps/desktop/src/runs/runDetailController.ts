import type { RunDetail } from '@durio/protocol';

export type RunDetailState = {
  runId: string | undefined;
  detail: RunDetail | null | undefined;
  loading: boolean;
  error: string | undefined;
};

export const INITIAL_RUN_DETAIL_STATE: RunDetailState = {
  runId: undefined,
  detail: undefined,
  loading: false,
  error: undefined,
};

export type RunDetailController = {
  sync: (runId: string | undefined) => Promise<void>;
  cancel: () => void;
};

/**
 * 单个活跃 Run 的详情控制器（零 N+1）：
 * - `runId === undefined`（如进入 `+ 新会话` 空白态或切换项目）时当帧清空并零请求；
 * - 迟到的旧 Run 详情与错误一律丢弃。
 */
export function createRunDetailController(
  readDetail: (runId: string) => Promise<RunDetail | null>,
  onState: (state: RunDetailState) => void,
): RunDetailController {
  let state: RunDetailState = INITIAL_RUN_DETAIL_STATE;
  let seq = 0;

  const emit = (next: RunDetailState) => {
    state = next;
    onState(state);
  };

  const sync = async (runId: string | undefined) => {
    const mySeq = ++seq;
    if (runId !== state.runId) {
      emit({
        runId,
        detail: undefined,
        loading: runId !== undefined,
        error: undefined,
      });
    }
    if (runId === undefined) return;
    try {
      const detail = await readDetail(runId);
      if (mySeq !== seq) return;
      emit({ runId, detail, loading: false, error: undefined });
    } catch (err: unknown) {
      if (mySeq !== seq) return;
      emit({ runId, detail: undefined, loading: false, error: String(err) });
    }
  };

  const cancel = () => {
    seq += 1;
  };

  return { sync, cancel };
}
