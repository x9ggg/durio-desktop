// 工作台「历史搜索」面板（票 153；票 19 Q19、D1／D3 确认默认）：
// 经宿主 `search_history` 异步检索核心库 FTS5（trigram）与 1–2 字受限短词回退，
// 支持「当前项目 / 全部项目」范围切换、实体类型过滤、摘录高亮与点击跳转。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { HistorySearchHit, HistorySearchQuery, HistorySearchResult, ProjectView } from '@durio/protocol';
import {
  createHistorySearchController,
  describeHitSource,
  describeResultSummary,
  describeSearchMode,
  effectiveScope,
  FILTER_CHIPS,
  formatHitTimestamp,
  initialHistorySearchState,
  splitSnippetSegments,
  type HistorySearchState,
} from './historySearchView.ts';
import { LITERAL } from './literalInput.ts';

export type HistorySearchPanelProps = {
  currentProject: ProjectView | null | undefined;
  onOpenHit: (hit: HistorySearchHit) => void | Promise<void>;
  focusSeq?: number;
  onFocusHandled?: (seq: number) => void;
};

export function HistorySearchPanel({
  currentProject,
  onOpenHit,
  focusSeq = 0,
  onFocusHandled,
}: HistorySearchPanelProps) {
  const currentProjectId = currentProject?.project.id;
  const [state, setState] = useState<HistorySearchState>(() => initialHistorySearchState(Boolean(currentProjectId)));
  const [jumpError, setJumpError] = useState<string>();
  const [jumpingId, setJumpingId] = useState<string>();
  const initialProjectRef = useRef(currentProjectId);
  const mountedRef = useRef(true);
  const jumpingRef = useRef(false);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const handledFocusSeqRef = useRef(0);

  const controller = useMemo(
    () =>
      createHistorySearchController(
        {
          search: (query: HistorySearchQuery) => invoke<HistorySearchResult>('search_history', { query }),
        },
        setState,
        { currentProjectId: initialProjectRef.current },
      ),
    [],
  );

  useEffect(() => {
    mountedRef.current = true;
    controller.open();
    return () => {
      mountedRef.current = false;
      controller.close();
    };
  }, [controller]);

  useEffect(() => {
    controller.setCurrentProject(currentProjectId);
  }, [controller, currentProjectId]);

  useEffect(() => {
    if (!focusSeq || handledFocusSeqRef.current === focusSeq) return;
    handledFocusSeqRef.current = focusSeq;
    onFocusHandled?.(focusSeq);
    searchInputRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    searchInputRef.current?.focus();
  }, [focusSeq, onFocusHandled]);

  const activeScope = effectiveScope(state.scope, currentProjectId);
  const modeNotice = describeSearchMode(state.result);
  const summary = describeResultSummary(state.result);

  async function handleOpen(hit: HistorySearchHit) {
    if (jumpingRef.current) return;
    const key = `${hit.entityKind}:${hit.entityId}`;
    jumpingRef.current = true;
    setJumpingId(key);
    setJumpError(undefined);
    try {
      await onOpenHit(hit);
    } catch (error: unknown) {
      if (mountedRef.current) {
        setJumpError(`无法跳转到所选记录：${String(error)}`);
      }
    } finally {
      jumpingRef.current = false;
      if (mountedRef.current) {
        setJumpingId(undefined);
      }
    }
  }

  return (
    <section aria-label="历史搜索" className="rounded-xl border border-line bg-raised p-5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-[15px] font-semibold text-primary">历史搜索</h2>
        <fieldset aria-label="搜索范围" className="flex items-center gap-1 border-0 p-0">
          <button
            type="button"
            disabled={!currentProjectId}
            aria-pressed={activeScope === 'currentProject'}
            onClick={() => controller.setScope('currentProject')}
            className="rounded-md border border-line px-2.5 py-1 text-xs text-primary hover:bg-subtle aria-pressed:bg-subtle disabled:opacity-40"
          >
            当前项目
          </button>
          <button
            type="button"
            aria-pressed={activeScope === 'allProjects'}
            onClick={() => controller.setScope('allProjects')}
            className="rounded-md border border-line px-2.5 py-1 text-xs text-primary hover:bg-subtle aria-pressed:bg-subtle"
          >
            全部项目
          </button>
        </fieldset>
      </div>

      <form
        className="mt-3 flex flex-wrap items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          controller.submitNow();
        }}
      >
        <input
          ref={searchInputRef}
          type="search"
          aria-label="搜索历史关键词"
          value={state.query}
          onChange={(event) => controller.setQuery(event.target.value)}
          placeholder="搜索项目名、用户输入、模型回复或验证结论…"
          className="min-w-0 flex-1 rounded-md border border-line bg-base px-3 py-1.5 text-sm text-primary placeholder:text-muted focus:outline-none"
          {...LITERAL}
        />
        <button
          type="submit"
          className="shrink-0 rounded-md bg-durio px-3.5 py-1.5 text-xs font-medium text-on-durio disabled:opacity-50"
          disabled={!state.query.trim() || state.loading}
        >
          {state.loading ? '搜索中…' : '搜索'}
        </button>
      </form>

      <fieldset aria-label="记录类型筛选" className="mt-3 flex flex-wrap items-center gap-1.5 border-0 p-0">
        <button
          type="button"
          aria-pressed={state.selectedChips.length === 0}
          onClick={() => controller.clearChips()}
          className="rounded-full border border-line px-2.5 py-0.5 text-xs text-primary hover:bg-subtle aria-pressed:bg-subtle"
        >
          全部类型
        </button>
        {FILTER_CHIPS.map((chip) => {
          const active = state.selectedChips.includes(chip.id);
          return (
            <button
              key={chip.id}
              type="button"
              aria-pressed={active}
              onClick={() => controller.toggleChip(chip.id)}
              className="rounded-full border border-line px-2.5 py-0.5 text-xs text-primary hover:bg-subtle aria-pressed:bg-subtle"
            >
              {chip.label}
            </button>
          );
        })}
      </fieldset>

      {modeNotice && (
        <p role="status" className="mt-3 rounded-md border border-line bg-subtle px-3 py-2 text-xs text-muted">
          {modeNotice}
        </p>
      )}

      {state.error && <p className="mt-3 text-sm text-err">{state.error}</p>}
      {jumpError && <p className="mt-3 text-sm text-err">{jumpError}</p>}

      {!state.query.trim() && !state.loading && (
        <p className="mt-4 text-sm text-muted">
          输入关键词检索核心库历史文本（已内容清理、彻底清除或项目清除的记录与凭证不会出现）。
        </p>
      )}

      {summary && !state.loading && !state.error && (
        <p role="status" className="mt-3 text-xs text-muted">
          {summary}
        </p>
      )}

      {state.result && state.result.hits.length > 0 && (
        <ul className="mt-3 flex flex-col gap-2">
          {state.result.hits.map((hit) => {
            const key = `${hit.entityKind}:${hit.entityId}`;
            const source = describeHitSource(hit, currentProjectId);
            const segments = splitSnippetSegments(hit.snippet, hit.matches);
            const timestamp = formatHitTimestamp(hit.recordedAt);
            return (
              <li key={key} className="rounded-lg border border-line bg-base p-3">
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="rounded bg-subtle px-1.5 py-0.5 font-medium text-primary">{source.kindLabel}</span>
                    <span className="font-medium text-primary">{source.projectName}</span>
                    {source.projectArchived && (
                      <span className="rounded border border-line px-1.5 py-0.5 text-[11px] text-muted">已归档</span>
                    )}
                    {source.workspaceLabel && (
                      <span className="font-mono text-muted">
                        · {source.workspaceLabel}
                        {source.workspaceRemoved ? '（已移除）' : ''}
                      </span>
                    )}
                    {timestamp && <span className="font-mono text-muted">· {timestamp}</span>}
                  </div>
                  <button
                    type="button"
                    disabled={jumpingId !== undefined}
                    onClick={() => void handleOpen(hit)}
                    className="rounded border border-line px-2 py-0.5 text-xs text-primary hover:bg-subtle disabled:opacity-50"
                  >
                    {jumpingId === key ? '正在切换…' : source.actionLabel}
                  </button>
                </div>
                <p className="mt-2 break-words text-sm text-body">
                  {segments.map((segment) =>
                    segment.highlight ? (
                      <mark key={`${key}-${segment.start}`} className="rounded bg-durio/20 px-0.5 text-primary">
                        {segment.text}
                      </mark>
                    ) : (
                      <span key={`${key}-${segment.start}`}>{segment.text}</span>
                    ),
                  )}
                </p>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
