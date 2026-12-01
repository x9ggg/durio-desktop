// 应用顶层全局「指令」面板（票 155）：
// 编写、启停并保存跨所有项目生效的全局指令；展示 UTF-8 字节预算、≈ token 预览估算，
// 以及「先存全局指令、后登记凭证」场景下的已知秘密拦截告警。
import { invoke } from '@tauri-apps/api/core';
import { useCallback, useEffect, useMemo, useReducer, useRef } from 'react';
import type { GlobalInstructionsView, SaveGlobalInstructionsOutcome } from '@durio/protocol';
import {
  buildSaveGlobalInstructionsRequest,
  initialGlobalInstructionsState,
  projectGlobalInstructions,
  reduceGlobalInstructions,
} from './globalInstructionsView.ts';

const BUTTON = 'rounded-md border border-line px-3 py-1.5 text-xs text-primary hover:bg-subtle disabled:opacity-40';

export function GlobalInstructionsPanel({
  panelRef,
  recheckRevision = 0,
  onChanged,
}: {
  panelRef?: React.RefObject<HTMLElement | null>;
  recheckRevision?: number;
  onChanged?: () => void;
}) {
  const [state, dispatch] = useReducer(reduceGlobalInstructions, undefined, initialGlobalInstructionsState);
  const mountedRef = useRef(true);
  const epochRef = useRef(0);
  const savingRef = useRef(false);
  const pendingRecheckRef = useRef(false);
  const prevRecheckRef = useRef(recheckRevision);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const refresh = useCallback(async (preserveDirty = false) => {
    if (savingRef.current) {
      pendingRecheckRef.current = true;
      return;
    }
    const epoch = ++epochRef.current;
    dispatch({ type: 'beginLoad', background: preserveDirty });
    try {
      const view = await invoke<GlobalInstructionsView>('global_instructions');
      if (!mountedRef.current || epochRef.current !== epoch) return;
      dispatch({ type: 'finishLoad', view, preserveDirty });
    } catch (error: unknown) {
      if (!mountedRef.current || epochRef.current !== epoch) return;
      dispatch({ type: 'failLoad', error });
    }
  }, []);

  useEffect(() => {
    void refresh(false);
  }, [refresh]);

  useEffect(() => {
    if (recheckRevision === prevRecheckRef.current) return;
    prevRecheckRef.current = recheckRevision;
    if (savingRef.current) {
      pendingRecheckRef.current = true;
      return;
    }
    void refresh(true);
  }, [recheckRevision, refresh]);

  const view = useMemo(() => projectGlobalInstructions(state), [state]);

  const handleSave = async () => {
    if (savingRef.current || state.saving || !view.canSave) return;
    savingRef.current = true;
    // 推进 epoch，令保存前已发出但尚未返回的 refresh 响应失效，防止旧读取覆盖刚保存的结果。
    epochRef.current += 1;
    dispatch({ type: 'beginSave' });
    try {
      const request = buildSaveGlobalInstructionsRequest(state);
      const outcome = await invoke<SaveGlobalInstructionsOutcome>('save_global_instructions', { request });
      if (!mountedRef.current) return;
      dispatch({ type: 'finishSave', outcome });
      if (outcome.outcome === 'saved') {
        onChanged?.();
      }
    } catch (error: unknown) {
      if (!mountedRef.current) return;
      dispatch({ type: 'failSave', error });
    } finally {
      savingRef.current = false;
      if (mountedRef.current && pendingRecheckRef.current) {
        pendingRecheckRef.current = false;
        void refresh(true);
      }
    }
  };

  return (
    <section
      ref={panelRef}
      id="global-instructions-panel"
      aria-label="全局指令"
      tabIndex={-1}
      className="rounded-xl border border-line bg-raised p-5 outline-none focus:ring-2 focus:ring-brand/40"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-[15px] font-semibold text-primary">指令（全局）</h2>
          <p className="mt-0.5 text-xs text-muted">{view.statusLine}</p>
        </div>
        <button
          type="button"
          disabled={state.loading || state.saving}
          onClick={() => void refresh(true)}
          className={BUTTON}
        >
          {state.loading ? '读取中…' : '重新核对'}
        </button>
      </div>

      {view.secretWarning && (
        <div role="alert" className="mt-3 rounded-md border border-err/60 bg-subtle p-3 text-xs text-err">
          <p className="font-medium">已知秘密告警</p>
          <p className="mt-1 break-all">{view.secretWarning}</p>
        </div>
      )}

      {state.loadError && (
        <p role="alert" className="mt-2 text-xs break-all text-err">
          {state.loadError}
        </p>
      )}

      {view.ready && (
        <form
          className="mt-3 flex flex-col gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            void handleSave();
          }}
        >
          <label className="flex cursor-pointer items-center gap-2 text-xs text-primary">
            <input
              type="checkbox"
              aria-label="启用全局指令"
              checked={state.draftEnabled}
              disabled={state.saving}
              onChange={(e) => dispatch({ type: 'toggleEnabled', enabled: e.target.checked })}
            />
            <span className="font-medium">启用全局指令</span>
            <span className="text-muted">（独立 32 KiB 预算；跨所有项目生效，随完整备份保留，不受项目清除影响）</span>
          </label>

          <textarea
            aria-label="全局指令正文"
            rows={5}
            spellCheck={false}
            value={state.draftContent}
            disabled={state.saving}
            placeholder="编写跨所有项目生效的个人编码与回复约定（为空或停用时不注入空块；请勿写入任何 API Key 或凭证）"
            onChange={(e) => dispatch({ type: 'editContent', content: e.target.value })}
            className="w-full rounded-md border border-line bg-base p-3 font-mono text-xs text-primary outline-none focus:border-brand disabled:opacity-50"
          />

          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className={view.overLimit ? 'font-medium text-err' : 'text-muted'}>
              {view.budgetLine}
              {view.overLimit ? '（已超出 32 KiB 上限，无法保存）' : ''}
            </span>
            {view.updatedAtText && <span className="text-muted">最近保存：{view.updatedAtText}</span>}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="submit"
              disabled={!view.canSave}
              className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-xs font-medium text-on-durio disabled:opacity-50"
            >
              {state.saving ? '正在保存…' : '保存全局指令'}
            </button>
            <button
              type="button"
              disabled={!view.dirty || state.saving}
              onClick={() => dispatch({ type: 'resetDraft' })}
              className={BUTTON}
            >
              还原未保存修改
            </button>
            {state.notice && (
              <p
                role={state.notice.tone === 'err' ? 'alert' : 'status'}
                className={`text-xs break-all ${
                  state.notice.tone === 'err' ? 'text-err' : state.notice.tone === 'ok' ? 'text-ok' : 'text-active'
                }`}
              >
                {state.notice.text}
              </p>
            )}
          </div>
        </form>
      )}
    </section>
  );
}
