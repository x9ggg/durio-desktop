// 侧栏项目列表与「已归档的项目与会话」只读视图（票 143；规格 141 §1.3、Q2、Q6）。
// 排序、路径摘要、目录徽标与归档确认文案全部取自 projectView.ts 纯函数，不在界面暴露内部 UUID。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useRef, useState } from 'react';
import type {
  ProjectActiveResource,
  ProjectView,
  RunPage,
  RunSummary,
  StopAnswer,
  TerminalAnswer,
} from '@durio/protocol';
import { LITERAL } from './literalInput.ts';
import type { Tone } from './runView.ts';
import { describeDirectory } from './workspaceView.ts';
import {
  ARCHIVE_CONTINUES_NOTE,
  ACTIVE_RESOURCE_KIND_LABEL,
  archiveConfirmView,
  archivedResourceActions,
  archivedRunRow,
  archivedRunStopResult,
  archivedTerminalStopResult,
  loadArchivedProjectRuns,
  projectRowView,
  splitProjects,
  validateProjectNameInput,
  type ArchiveConfirmation,
  type ProjectRowView,
  type ProjectsController,
  type ProjectsState,
} from './projectView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs text-primary disabled:opacity-50';
const TONE_TEXT = { ok: 'text-ok', err: 'text-err', active: 'text-active' } as const;

export function ProjectSidebar({
  state,
  controller,
  onQuickSwitch,
  onCloneRepository,
  archivedFocusSeq = 0,
}: {
  state: ProjectsState;
  controller: ProjectsController;
  onQuickSwitch: () => void;
  onCloneRepository?: () => void;
  archivedFocusSeq?: number;
}) {
  const { active, archived } = splitProjects(state.projects);
  const currentId = state.current?.project.id;
  const [renamingId, setRenamingId] = useState<string>();
  const [showArchived, setShowArchived] = useState(false);
  const archivedSectionRef = useRef<HTMLDivElement>(null);
  const handledArchivedSeqRef = useRef(0);

  useEffect(() => {
    if (!archivedFocusSeq || handledArchivedSeqRef.current === archivedFocusSeq) return;
    handledArchivedSeqRef.current = archivedFocusSeq;
    setShowArchived(true);
    archivedSectionRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    archivedSectionRef.current?.focus();
  }, [archivedFocusSeq]);

  return (
    <aside aria-label="项目列表" className="flex flex-col gap-3 rounded-xl border border-line bg-raised p-4">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-[15px] font-semibold text-primary">项目</h2>
        <div className="flex items-center gap-1.5">
          <button type="button" onClick={onQuickSwitch} className={BUTTON} title="快速切换项目（⌘P 后键入 #）">
            # 切换
          </button>
          {onCloneRepository && (
            <button
              type="button"
              aria-label="克隆仓库"
              title="克隆仓库…"
              onClick={onCloneRepository}
              className={BUTTON}
            >
              克隆…
            </button>
          )}
          <button
            type="button"
            aria-label="打开文件夹"
            title="打开文件夹…"
            disabled={state.opening}
            onClick={() => void controller.openFolder()}
            className="rounded-md bg-durio px-2.5 py-1 text-xs font-medium text-on-durio disabled:opacity-50"
          >
            {state.opening ? '…' : '+'}
          </button>
        </div>
      </div>

      {state.error && (
        <p role="alert" className="break-all text-xs text-err">
          {state.error}
        </p>
      )}
      {state.notice && (
        <p role="status" className={`break-all text-xs ${TONE_TEXT[state.notice.tone]}`}>
          {state.notice.text}
        </p>
      )}

      {active.length === 0 ? (
        <p className="rounded-md bg-subtle px-3 py-2 text-xs text-muted">
          暂无活动项目。点击「+」打开文件夹、点击「克隆…」克隆仓库，或从下方已归档视图恢复。
        </p>
      ) : (
        <ul aria-label="活动项目" className="flex flex-col gap-2">
          {active.map((item) => {
            const row = projectRowView(item, currentId);
            return (
              <ActiveProjectItem
                key={row.id}
                row={row}
                busy={state.busy}
                renaming={renamingId === row.id}
                onStartRename={() => setRenamingId(row.id)}
                onCancelRename={() => setRenamingId(undefined)}
                onRename={async (nextName) => {
                  const res = await controller.renameProject(row.id, nextName);
                  if (res.ok) setRenamingId(undefined);
                  return res.error;
                }}
                onSwitch={() => void controller.switchProject(row.id)}
                onTogglePin={() => void controller.togglePin(row.id, !row.pinned)}
                onArchive={() => void controller.requestArchive(row.id)}
              />
            );
          })}
        </ul>
      )}

      <div
        ref={archivedSectionRef}
        tabIndex={-1}
        className="rounded-md border-t border-line pt-3 outline-none focus:ring-2 focus:ring-brand/40"
      >
        <button
          type="button"
          aria-expanded={showArchived}
          onClick={() => setShowArchived((open) => !open)}
          className="flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs font-medium text-muted hover:bg-subtle hover:text-primary"
        >
          <span>已归档的项目与会话（{archived.length}）</span>
          <span>{showArchived ? '收起' : '查看'}</span>
        </button>
        {showArchived && (
          <ArchivedProjectsSection
            archived={archived}
            archivedActive={state.archivedActive}
            busy={state.busy}
            controller={controller}
          />
        )}
      </div>

      {state.archiveConfirm && (
        <ArchiveConfirmDialog
          confirmation={state.archiveConfirm}
          busy={state.busy}
          onConfirm={() => void controller.confirmArchive()}
          onCancel={controller.cancelArchive}
        />
      )}
    </aside>
  );
}

function ActiveProjectItem({
  row,
  busy,
  renaming,
  onStartRename,
  onCancelRename,
  onRename,
  onSwitch,
  onTogglePin,
  onArchive,
}: {
  row: ProjectRowView;
  busy: boolean;
  renaming: boolean;
  onStartRename: () => void;
  onCancelRename: () => void;
  onRename: (nextName: string) => Promise<string | undefined>;
  onSwitch: () => void;
  onTogglePin: () => void;
  onArchive: () => void;
}) {
  return (
    <li
      className={`flex flex-col gap-1.5 rounded-lg border p-2.5 text-xs ${
        row.current ? 'border-line bg-subtle' : 'border-transparent bg-base'
      }`}
    >
      {renaming ? (
        <RenameForm initialName={row.name} busy={busy} onSubmit={onRename} onCancel={onCancelRename} />
      ) : (
        <button
          type="button"
          aria-current={row.current ? 'page' : undefined}
          onClick={onSwitch}
          disabled={busy}
          className="flex w-full flex-col gap-0.5 text-left disabled:opacity-60"
        >
          <span className="flex flex-wrap items-center gap-1.5">
            <span className="break-all font-medium text-primary">{row.name}</span>
            {row.pinned && (
              <span className="rounded bg-durio px-1.5 py-0.5 text-[10px] font-medium text-on-durio">置顶</span>
            )}
            {row.badge && (
              <span className="rounded bg-raised px-1.5 py-0.5 text-[10px] font-medium text-err">
                {row.badge.label}
              </span>
            )}
          </span>
          <span className="break-all font-mono text-[11px] text-muted">{row.workspaceSummary}</span>
          <span className="text-[11px] text-faint">上次打开：{row.lastOpened}</span>
        </button>
      )}
      <div className="flex flex-wrap gap-1.5">
        <button type="button" disabled={busy} onClick={onTogglePin} className={BUTTON}>
          {row.pinned ? '取消置顶' : '置顶'}
        </button>
        <button type="button" disabled={busy || renaming} onClick={onStartRename} className={BUTTON}>
          重命名
        </button>
        <button type="button" disabled={busy} onClick={onArchive} className={BUTTON}>
          从列表里移除
        </button>
      </div>
    </li>
  );
}

function RenameForm({
  initialName,
  busy,
  onSubmit,
  onCancel,
}: {
  initialName: string;
  busy: boolean;
  onSubmit: (nextName: string) => Promise<string | undefined>;
  onCancel: () => void;
}) {
  const [name, setName] = useState(initialName);
  const [problem, setProblem] = useState<string>();

  async function save() {
    const invalid = validateProjectNameInput(name);
    if (invalid) {
      setProblem(invalid);
      return;
    }
    setProblem(undefined);
    const error = await onSubmit(name);
    if (error) setProblem(error);
  }

  return (
    <form
      aria-label="重命名项目"
      className="flex flex-col gap-1.5"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') onCancel();
      }}
    >
      <input
        {...LITERAL}
        aria-label="项目名称"
        autoFocus
        value={name}
        onChange={(e) => setName(e.target.value)}
        className="rounded-md border border-line bg-base px-2 py-1 text-xs text-primary"
      />
      <div className="flex gap-1.5">
        <button
          type="submit"
          disabled={busy}
          className="rounded-md bg-durio px-2 py-1 text-xs font-medium text-on-durio disabled:opacity-50"
        >
          保存名称
        </button>
        <button type="button" onClick={onCancel} className={BUTTON}>
          取消
        </button>
      </div>
      {problem && (
        <p role="alert" className="text-xs text-err">
          {problem}
        </p>
      )}
    </form>
  );
}

/** Q6 归档前活跃资源确认对话框：逐项列出活跃执行并明确说明归档不会停止执行。 */
function ArchiveConfirmDialog({
  confirmation,
  busy,
  onConfirm,
  onCancel,
}: {
  confirmation: ArchiveConfirmation;
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const view = archiveConfirmView(confirmation.project, confirmation.activeResources);
  return (
    <div
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="archive-confirm-title"
      onKeyDown={(e) => {
        if (e.key === 'Escape' && !busy) onCancel();
      }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 p-4"
    >
      <div className="flex max-h-[80vh] w-[480px] flex-col gap-3 overflow-y-auto rounded-xl border border-line bg-raised p-5 text-sm">
        <h3 id="archive-confirm-title" className="font-semibold text-primary">
          {view.title}
        </h3>
        <p className="rounded-md bg-subtle px-3 py-2 text-xs text-active">{view.note}</p>
        <p className="text-xs text-muted">以下执行当前仍在活动（共 {view.resources.length} 项）：</p>
        <ul aria-label="活跃执行资源清单" className="flex flex-col gap-2 text-xs">
          {view.resources.map((resource) => (
            <li key={resource.key} className="rounded-md border border-line bg-base p-2">
              <p className="font-medium text-primary">
                <span className="mr-1.5 rounded bg-subtle px-1.5 py-0.5 text-[11px] text-active">
                  {resource.kindLabel}
                </span>
                {resource.label}
              </p>
              <p className="mt-0.5 break-all font-mono text-[11px] text-muted">{resource.workspaceRoot}</p>
              <p className="mt-0.5 text-[11px] text-body">{resource.detail}</p>
            </li>
          ))}
        </ul>
        <div className="flex justify-end gap-2 pt-1">
          <button type="button" autoFocus disabled={busy} onClick={onCancel} className={BUTTON}>
            {view.cancelLabel}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={onConfirm}
            className="rounded-md bg-durio px-3 py-1.5 text-xs font-medium text-on-durio disabled:opacity-50"
          >
            {busy ? '正在归档…' : view.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 「已归档的项目与会话」只读视图：可查看已归档项目历史、监督并停止仍在运行的执行、一键恢复。 */
function ArchivedProjectsSection({
  archived,
  archivedActive,
  busy,
  controller,
}: {
  archived: ProjectView[];
  archivedActive: Record<string, ProjectActiveResource[]>;
  busy: boolean;
  controller: ProjectsController;
}) {
  const [inspectingId, setInspectingId] = useState<string>();

  if (archived.length === 0) {
    return <p className="mt-2 px-2 text-xs text-muted">暂无已归档项目。</p>;
  }

  return (
    <ul aria-label="已归档的项目与会话" className="mt-2 flex flex-col gap-2">
      {archived.map((item) => {
        const row = projectRowView(item, undefined);
        const inspecting = inspectingId === row.id;
        return (
          <li key={row.id} className="flex flex-col gap-2 rounded-lg border border-line bg-base p-2.5 text-xs">
            <div className="flex flex-col gap-0.5">
              <span className="flex flex-wrap items-center gap-1.5">
                <span className="break-all font-medium text-primary">{row.name}</span>
                <span className="rounded bg-subtle px-1.5 py-0.5 text-[10px] text-muted">已归档</span>
                {row.badge && (
                  <span className="rounded bg-raised px-1.5 py-0.5 text-[10px] text-err">{row.badge.label}</span>
                )}
              </span>
              <span className="break-all font-mono text-[11px] text-muted">{row.workspaceSummary}</span>
              {row.archivedAt && <span className="text-[11px] text-faint">归档于：{row.archivedAt}</span>}
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                disabled={busy}
                onClick={() => void controller.unarchiveProject(row.id)}
                className="rounded-md bg-durio px-2.5 py-1 text-xs font-medium text-on-durio disabled:opacity-50"
              >
                恢复
              </button>
              <button type="button" onClick={() => setInspectingId(inspecting ? undefined : row.id)} className={BUTTON}>
                {inspecting ? '收起历史' : '查看历史'}
              </button>
            </div>
            {inspecting && (
              <ArchivedHistoryInspector
                project={item}
                activeResources={archivedActive[row.id] ?? []}
                controller={controller}
              />
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** 单个已归档项目的只读历史与活跃执行监督面板。 */
function ArchivedHistoryInspector({
  project,
  activeResources,
  controller,
}: {
  project: ProjectView;
  activeResources: ProjectActiveResource[];
  controller: ProjectsController;
}) {
  const [runs, setRuns] = useState<RunSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string>();
  const [stopNotice, setStopNotice] = useState<{ tone: Tone; text: string }>();
  const [stoppingKeys, setStoppingKeys] = useState<ReadonlySet<string>>(() => new Set());
  const stoppingRef = useRef(new Set<string>());
  const aliveRef = useRef(true);

  const projectId = project.project.id;

  useEffect(() => {
    aliveRef.current = true;
    return () => {
      aliveRef.current = false;
    };
  }, []);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setError(undefined);
    const loadRuns = loadArchivedProjectRuns((args) => invoke<RunPage>('list_runs', args), projectId);
    void Promise.all([loadRuns, controller.refreshArchivedResources(projectId)]).then(
      ([loadedRuns]) => {
        if (!alive) return;
        setRuns(loadedRuns);
        setLoading(false);
      },
      (err: unknown) => {
        if (!alive) return;
        setError(`无法读取归档历史：${String(err)}`);
        setLoading(false);
      },
    );
    return () => {
      alive = false;
    };
  }, [projectId, controller]);

  async function stopResource(resource: ProjectActiveResource) {
    const action = archivedResourceActions(resource);
    const resourceKey = `${resource.kind}:${resource.id}`;
    if (!action.canStop || stoppingRef.current.has(resourceKey)) return;
    stoppingRef.current.add(resourceKey);
    setStoppingKeys(new Set(stoppingRef.current));
    setError(undefined);
    setStopNotice(undefined);
    try {
      if (action.stopKind === 'run') {
        const answer = await invoke<StopAnswer>('stop_run', { runId: resource.id });
        if (!aliveRef.current) return;
        const outcome = archivedRunStopResult(resource.label, answer);
        setStopNotice({ tone: outcome.tone, text: outcome.text });
      } else if (action.stopKind === 'terminal') {
        const answer = await invoke<TerminalAnswer>('stop_terminal', { instanceId: resource.id });
        if (!aliveRef.current) return;
        const outcome = archivedTerminalStopResult(resource.label, answer);
        if (!outcome.ok) setError(outcome.text);
        else setStopNotice({ tone: outcome.tone, text: outcome.text });
      }
      if (!aliveRef.current) return;
      await controller.refreshArchivedResources(projectId);
    } catch (err) {
      if (aliveRef.current) setError(`停止执行失败：${String(err)}`);
    } finally {
      stoppingRef.current.delete(resourceKey);
      if (aliveRef.current) setStoppingKeys(new Set(stoppingRef.current));
    }
  }

  return (
    <div className="flex flex-col gap-2 rounded-md bg-subtle p-2.5 text-[11px]">
      <p className="text-muted">只读查看历史与会话。如需继续编辑或发起新执行，请先点击「恢复」。</p>
      {error && (
        <p role="alert" className="text-err">
          {error}
        </p>
      )}
      {stopNotice && (
        <p role="status" className={TONE_TEXT[stopNotice.tone]}>
          {stopNotice.text}
        </p>
      )}

      <div>
        <p className="font-medium text-primary">已登记工作目录（{project.workspaces.length}）</p>
        <ul className="mt-1 flex flex-col gap-1">
          {project.workspaces.map((ws) => {
            const dir = describeDirectory(ws.directory);
            return (
              <li key={ws.workspace.id} className="flex flex-col rounded bg-base px-2 py-1">
                <span className="break-all font-mono text-primary">{ws.workspace.rootPath}</span>
                <span className={TONE_TEXT[dir.tone]}>{dir.label}</span>
              </li>
            );
          })}
        </ul>
      </div>

      {activeResources.length > 0 && (
        <div>
          <p className="font-medium text-active">仍在活动的执行（{activeResources.length}）</p>
          <p className="text-muted">{ARCHIVE_CONTINUES_NOTE}</p>
          <ul className="mt-1 flex flex-col gap-1">
            {activeResources.map((resource) => {
              const action = archivedResourceActions(resource);
              const resourceKey = `${resource.kind}:${resource.id}`;
              const stopping = stoppingKeys.has(resourceKey);
              return (
                <li key={resourceKey} className="flex flex-col gap-1 rounded border border-line bg-base p-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium text-primary">
                      {ACTIVE_RESOURCE_KIND_LABEL[resource.kind]} · {resource.label}
                    </span>
                    {action.canStop && (
                      <button
                        type="button"
                        disabled={stopping}
                        onClick={() => void stopResource(resource)}
                        className={BUTTON}
                      >
                        {stopping ? '停止中…' : '停止'}
                      </button>
                    )}
                  </div>
                  <span className="text-muted">{resource.detail}</span>
                </li>
              );
            })}
          </ul>
        </div>
      )}

      <div>
        <p className="font-medium text-primary">历史会话与 Run（只读）</p>
        {loading ? (
          <p className="mt-1 text-muted">正在读取历史记录…</p>
        ) : runs.length === 0 ? (
          <p className="mt-1 text-muted">暂无历史 Run 记录。</p>
        ) : (
          <ul className="mt-1 flex max-h-[200px] flex-col gap-1 overflow-auto">
            {runs.map((run) => {
              const row = archivedRunRow(run);
              return (
                <li key={row.id} className="flex flex-col gap-0.5 rounded bg-base px-2 py-1.5">
                  <span className="break-all font-medium text-primary">{row.input}</span>
                  <span className="flex flex-wrap items-center gap-2 text-muted">
                    <span className={TONE_TEXT[row.tone]}>{row.statusLabel}</span>
                    <span>{row.turnLabel}</span>
                    <span className="rounded border border-line bg-subtle px-1 py-0.5 font-mono text-[10px] text-body">
                      {row.workspaceLabel}
                    </span>
                    {row.removedBadge && (
                      <span className="rounded border border-line bg-subtle px-1 py-0.5 text-[10px] font-medium text-active">
                        {row.removedBadge}
                      </span>
                    )}
                    <span>{row.acceptedAtText}</span>
                  </span>
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
