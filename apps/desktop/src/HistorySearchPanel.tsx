// 工作台「历史搜索」页（票 153、167；票 19 Q19、D1／D3 确认默认）：
// 经宿主 `search_history` 异步检索核心库 FTS5（trigram）与 1–2 字受限短词回退，
// 对齐原型 20 `.du-page`（920px 居中）与 `src/ui/` 原语，保留范围切换、实体过滤、focusSeq 与命中跳转契约。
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
import './settings/settings.css';
import { Button, EmptyState, Icon, Notice, SearchField, Segmented, Tag, type SegmentedOption } from './ui/index.ts';

type SearchScope = 'currentProject' | 'allProjects';

export type HistorySearchPanelProps = {
  currentProject: ProjectView | null | undefined;
  onOpenHit: (hit: HistorySearchHit) => void | Promise<void>;
  focusSeq?: number;
  onFocusHandled?: (seq: number) => void;
  onBackToWorkbench?: () => void;
};

export function HistorySearchPanel({
  currentProject,
  onOpenHit,
  focusSeq = 0,
  onFocusHandled,
  onBackToWorkbench,
}: HistorySearchPanelProps) {
  const currentProjectId = currentProject?.project.id;
  const [state, setState] = useState<HistorySearchState>(() => initialHistorySearchState(Boolean(currentProjectId)));
  const [jumpError, setJumpError] = useState<string>();
  const [jumpingId, setJumpingId] = useState<string>();
  const initialProjectRef = useRef(currentProjectId);
  const mountedRef = useRef(true);
  const jumpingRef = useRef(false);
  const searchFormRef = useRef<HTMLFormElement>(null);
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
    const input = searchFormRef.current?.querySelector<HTMLInputElement>('input[type="search"]');
    input?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    input?.focus();
  }, [focusSeq, onFocusHandled]);

  const activeScope = effectiveScope(state.scope, currentProjectId);
  const modeNotice = describeSearchMode(state.result);
  const summary = describeResultSummary(state.result);
  const scopeOptions: readonly SegmentedOption<SearchScope>[] = [
    { value: 'currentProject', label: '当前项目', disabled: !currentProjectId },
    { value: 'allProjects', label: '全部项目' },
  ];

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
    <section aria-label="历史搜索" className="du-page">
      <header className="du-page-h">
        <div className="du-page-ht">
          {onBackToWorkbench && (
            <div className="mb-2">
              <Button variant="ghost" size="sm" icon="arrow-left" onClick={onBackToWorkbench}>
                返回工作台
              </Button>
            </div>
          )}
          <h1 className="du-settings-t flex items-center gap-2">
            <Icon name="clock" size={18} className="text-muted" />
            <span>历史搜索</span>
          </h1>
          <p className="du-settings-sub">
            检索核心库 FTS5 历史文本（已内容清理、彻底清除或项目清除的记录与凭证不会出现）。
          </p>
        </div>
        <Segmented
          label="搜索范围"
          options={scopeOptions}
          value={activeScope}
          onChange={(next) => controller.setScope(next)}
        />
      </header>

      <div className="du-sset-card">
        <div className="du-sset-body">
          <form
            ref={searchFormRef}
            className="du-filters"
            onSubmit={(event) => {
              event.preventDefault();
              controller.submitNow();
            }}
          >
            <SearchField
              label="搜索历史关键词"
              value={state.query}
              onChange={(value) => controller.setQuery(value)}
              onClear={() => controller.setQuery('')}
              placeholder="搜索项目名、用户输入、模型回复或验证结论…"
            />
            <Button type="submit" variant="primary" disabled={!state.query.trim() || state.loading}>
              {state.loading ? '搜索中…' : '搜索'}
            </Button>
          </form>

          <HistoryFilterChips
            selectedChips={state.selectedChips}
            onClear={() => controller.clearChips()}
            onToggle={(id) => controller.toggleChip(id)}
          />

          {modeNotice && (
            <div className="mt-3">
              <Notice tone="info">{modeNotice}</Notice>
            </div>
          )}

          {state.error && (
            <div className="mt-3">
              <Notice tone="err">{state.error}</Notice>
            </div>
          )}
          {jumpError && (
            <div className="mt-3">
              <Notice tone="err">{jumpError}</Notice>
            </div>
          )}

          {summary && !state.loading && !state.error && (
            <p role="status" className="mt-3 text-xs text-muted">
              {summary}
            </p>
          )}
        </div>

        {!state.query.trim() && !state.loading && (
          <div className="du-sset-body">
            <EmptyState
              icon="search"
              title="输入关键词开始检索"
              description="支持按项目名、用户输入、模型回复或验证结论定位历史记录，点击结果即可切回目标上下文。"
            />
          </div>
        )}

        {state.result && state.result.hits.length > 0 && (
          <ul className="divide-y divide-line border-t border-line">
            {state.result.hits.map((hit) => (
              <HistoryHitItem
                key={`${hit.entityKind}:${hit.entityId}`}
                hit={hit}
                currentProjectId={currentProjectId}
                jumpingId={jumpingId}
                onOpen={handleOpen}
              />
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

const FILTER_CHIP_CLASS =
  'rounded-full border border-line px-2.5 py-0.5 text-xs text-body hover:bg-hover aria-pressed:border-line-strong aria-pressed:bg-selected aria-pressed:font-medium aria-pressed:text-primary';

function HistoryFilterChips({
  selectedChips,
  onClear,
  onToggle,
}: {
  selectedChips: readonly (typeof FILTER_CHIPS)[number]['id'][];
  onClear: () => void;
  onToggle: (id: (typeof FILTER_CHIPS)[number]['id']) => void;
}) {
  return (
    <fieldset aria-label="记录类型筛选" className="mt-3 flex flex-wrap items-center gap-1.5 border-0 p-0">
      <button type="button" aria-pressed={selectedChips.length === 0} onClick={onClear} className={FILTER_CHIP_CLASS}>
        全部类型
      </button>
      {FILTER_CHIPS.map((chip) => (
        <button
          key={chip.id}
          type="button"
          aria-pressed={selectedChips.includes(chip.id)}
          onClick={() => onToggle(chip.id)}
          className={FILTER_CHIP_CLASS}
        >
          {chip.label}
        </button>
      ))}
    </fieldset>
  );
}

function HistoryHitItem({
  hit,
  currentProjectId,
  jumpingId,
  onOpen,
}: {
  hit: HistorySearchHit;
  currentProjectId: string | undefined;
  jumpingId: string | undefined;
  onOpen: (hit: HistorySearchHit) => Promise<void>;
}) {
  const key = `${hit.entityKind}:${hit.entityId}`;
  const source = describeHitSource(hit, currentProjectId);
  const segments = splitSnippetSegments(hit.snippet, hit.matches);
  const timestamp = formatHitTimestamp(hit.recordedAt);
  return (
    <li className="px-4 py-3">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          <Tag tone="brand">{source.kindLabel}</Tag>
          <span className="font-medium text-primary">{source.projectName}</span>
          {source.projectArchived && <Tag tone="outline">已归档</Tag>}
          {source.workspaceLabel && (
            <span className="font-mono text-muted">
              · {source.workspaceLabel}
              {source.workspaceRemoved ? '（已移除）' : ''}
            </span>
          )}
          {timestamp && (
            <span className="inline-flex items-center gap-1 font-mono text-muted">
              <Icon name="clock" size={12} className="text-faint" />
              {timestamp}
            </span>
          )}
        </div>
        <Button size="sm" disabled={jumpingId !== undefined} onClick={() => void onOpen(hit)}>
          {jumpingId === key ? '正在切换…' : source.actionLabel}
        </Button>
      </div>
      <p className="mt-2 break-words text-sm leading-relaxed text-body">
        {segments.map((segment) =>
          segment.highlight ? (
            <mark key={`${key}-${segment.start}`} className="du-hl">
              {segment.text}
            </mark>
          ) : (
            <span key={`${key}-${segment.start}`}>{segment.text}</span>
          ),
        )}
      </p>
    </li>
  );
}
