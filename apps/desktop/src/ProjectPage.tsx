// 项目页（票 144；规格 141 §1.4、票 22 Q4）：
// - 项目名编辑（调用宿主 `rename_project`）
// - 带来源文件与识别时间的只读识别摘要（明确注明「识别出的包管理器将作为 Agent 安装依赖的默认选择」）
// - 清单文件经 `FileWatch` 变更后通过 `watchCoalesce` 自动刷新
// - 监听状态（监听中 / 正在重新同步 / 不可用原因）
// - 验证命令分节入口（复用既有 VerificationPanel）
// - 供票 149 接入的「工作目录」与「危险区」分节容器
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  EVENT_FILE_WATCH,
  type FileWatchEvent,
  type ProjectIdentification,
  type ProjectView,
  type WatchState,
} from '@durio/protocol';
import type { Editor } from './editorView.ts';
import { LITERAL } from './literalInput.ts';
import {
  buildProjectIdentificationView,
  createProjectIdentificationFeed,
  describeProjectWorkspaces,
  describeWatchStatus,
  type ProjectWatchStatus,
  submitProjectRename,
  type ViewTone,
  type WorkspaceIdentificationView,
  watchStatusFromState,
} from './projectIdentificationView.ts';
import { VerificationPanel } from './VerificationPanel.tsx';

const BUTTON = 'rounded-md border border-line px-2.5 py-1 text-xs text-primary hover:bg-subtle disabled:opacity-40';
const TONE_TEXT: Record<ViewTone, string> = {
  ok: 'text-ok',
  err: 'text-err',
  active: 'text-active',
  muted: 'text-muted',
};
const TONE_DOT: Record<ViewTone, string> = {
  ok: 'bg-ok',
  err: 'bg-err',
  active: 'bg-active',
  muted: 'bg-muted',
};

export type ProjectPageProps = {
  /** 当前展示的项目视图；无项目时展示明确空态。 */
  project: ProjectView | null | undefined;
  /** 可选：由外层工作台传入的监听状态；未传入时由项目页主动读取 `watch_workspace` 并订阅 `file-watch`。 */
  watchState?: WatchState;
  /** 可选：编辑器句柄；提供时在「验证命令」分节直接复用既有 `VerificationPanel`。 */
  editor?: Editor;
  /** 项目重命名成功后的回调，便于工作台同步侧栏名称与窗口标题。 */
  onProjectRenamed?: (updated: ProjectView) => void;
  /** 可选：跳转到工作台 Verification 面板的入口回调。 */
  onOpenVerification?: () => void;
  /** 预留给票 149 接入的「工作目录」分节内容（添加／重新定位／说明文件开关／移除）。 */
  workspacesSection?: ReactNode;
  /** 预留给票 149 接入的「危险区」分节内容（项目数据占用与彻底清除应用内数据）。 */
  dangerZoneSection?: ReactNode;
};

export function ProjectPage({
  project,
  watchState,
  editor,
  onProjectRenamed,
  onOpenVerification,
  workspacesSection,
  dangerZoneSection,
}: ProjectPageProps) {
  const projectId = project?.project.id;
  const projectName = project?.project.name ?? '';
  const workspacesKey = project
    ? project.workspaces.map((w) => `${w.workspace.id}:${w.workspace.rootPath}`).join('|')
    : '';
  const projectRef = useRef(project);
  projectRef.current = project;
  const mountedRef = useRef(true);
  const renameTokenRef = useRef(0);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const [identification, setIdentification] = useState<ProjectIdentification | null | undefined>(
    project ? undefined : null,
  );
  const [loadError, setLoadError] = useState<string>();
  const [watchStatus, setWatchStatus] = useState<ProjectWatchStatus>(() => watchStatusFromState(watchState));
  const [editingName, setEditingName] = useState(false);
  const [nameDraft, setNameDraft] = useState(projectName);
  const [savingName, setSavingName] = useState(false);
  const [renameNotice, setRenameNotice] = useState<{ tone: ViewTone; text: string }>();

  useEffect(() => {
    renameTokenRef.current += 1;
    setEditingName(false);
    setSavingName(false);
    setRenameNotice(undefined);
    setNameDraft(projectRef.current?.project.name ?? '');
    setIdentification(projectId ? undefined : null);
    setLoadError(undefined);
  }, [projectId]);

  useEffect(() => {
    if (!editingName) setNameDraft(projectName);
  }, [editingName, projectName]);

  const onIdentifySuccess = useCallback((value: ProjectIdentification) => {
    setIdentification(value);
    setLoadError(undefined);
  }, []);

  const onIdentifyError = useCallback((error: unknown) => {
    setLoadError(`项目识别失败：${String(error)}`);
  }, []);

  const feed = useMemo(() => {
    const current = projectRef.current;
    if (!projectId || !current) return undefined;
    void workspacesKey;
    return createProjectIdentificationFeed({
      project: current,
      identify: (id) => invoke<ProjectIdentification>('identify_project', { projectId: id }),
      onUpdate: onIdentifySuccess,
      onError: onIdentifyError,
      onWatchStatus: setWatchStatus,
    });
  }, [projectId, workspacesKey, onIdentifySuccess, onIdentifyError]);

  useEffect(() => {
    if (!watchState) return;
    if (feed) feed.watchState(watchState);
    else setWatchStatus(watchStatusFromState(watchState));
  }, [feed, watchState]);

  const hasExternalWatchState = watchState !== undefined;
  useEffect(() => {
    if (!feed) {
      setIdentification(null);
      setLoadError(undefined);
      setWatchStatus({ kind: 'idle' });
      return;
    }
    let active = true;
    feed.refresh();

    if (!hasExternalWatchState) {
      void invoke<WatchState>('watch_workspace').then(
        (state) => {
          if (active) feed.watchState(state);
        },
        (error: unknown) => {
          if (active) setWatchStatus({ kind: 'unavailable', detail: String(error) });
        },
      );
    }

    const subscription = listen<FileWatchEvent>(EVENT_FILE_WATCH, ({ payload }) => {
      if (active) feed.fileEvent(payload);
    });

    return () => {
      active = false;
      feed.cancel();
      void subscription.then(
        (unlisten) => unlisten(),
        () => {},
      );
    };
  }, [feed, hasExternalWatchState]);

  const handleRenameSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!project || savingName) return;
    const submittedProjectId = project.project.id;
    const token = ++renameTokenRef.current;
    setSavingName(true);
    setRenameNotice(undefined);
    const result = await submitProjectRename(
      (id, name) => invoke<ProjectView>('rename_project', { projectId: id, name }),
      submittedProjectId,
      nameDraft,
    );
    if (!mountedRef.current) return;
    const stillCurrent = renameTokenRef.current === token && projectRef.current?.project.id === submittedProjectId;
    if (!result.ok) {
      if (stillCurrent) {
        setSavingName(false);
        setRenameNotice({ tone: 'err', text: result.error });
      }
      return;
    }
    onProjectRenamed?.(result.project);
    if (!stillCurrent) return;
    setSavingName(false);
    setEditingName(false);
    setNameDraft(result.project.project.name);
    setRenameNotice({ tone: 'ok', text: `已将项目重命名为「${result.project.project.name}」。` });
    feed?.refresh();
  };

  if (!project) {
    return (
      <section aria-label="项目页" className="rounded-xl border border-line bg-raised p-5">
        <h2 className="text-[15px] font-semibold text-primary">项目</h2>
        <p className="mt-2 text-sm text-muted">尚未选择项目。打开一个文件夹后可在此查看项目识别与配置。</p>
      </section>
    );
  }

  const view = buildProjectIdentificationView(identification);
  const watchBadge = describeWatchStatus(watchStatus);
  const workspaceRows = describeProjectWorkspaces(project);

  return (
    <section aria-label="项目页" className="flex flex-col gap-5">
      {/* 项目概览与名称编辑 */}
      <section className="rounded-xl border border-line bg-raised p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          {editingName ? (
            <form className="flex flex-1 flex-wrap items-center gap-2" onSubmit={(e) => void handleRenameSubmit(e)}>
              <input
                aria-label="项目名称"
                {...LITERAL}
                value={nameDraft}
                onChange={(e) => setNameDraft(e.target.value)}
                disabled={savingName}
                className="min-w-48 flex-1 rounded-md border border-line bg-base px-2.5 py-1 text-sm text-primary"
              />
              <button type="submit" disabled={savingName} className={BUTTON}>
                {savingName ? '正在保存…' : '保存名称'}
              </button>
              <button
                type="button"
                disabled={savingName}
                onClick={() => {
                  setEditingName(false);
                  setNameDraft(project.project.name);
                  setRenameNotice(undefined);
                }}
                className={BUTTON}
              >
                取消
              </button>
            </form>
          ) : (
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-lg font-semibold text-primary">{project.project.name}</h2>
              <button type="button" onClick={() => setEditingName(true)} className={BUTTON}>
                重命名
              </button>
            </div>
          )}
          <button type="button" onClick={() => feed?.refresh()} className={BUTTON}>
            重新识别
          </button>
        </div>

        <p role="status" className={`mt-2 text-xs empty:hidden ${TONE_TEXT[renameNotice?.tone ?? 'ok']}`}>
          {renameNotice?.text ?? ''}
        </p>

        {/* 文件监听状态 */}
        <div className="mt-3 flex items-start gap-2 rounded-md bg-subtle px-3 py-2 text-xs">
          <span className={`mt-1 size-2 shrink-0 rounded-full ${TONE_DOT[watchBadge.tone]}`} />
          <div className="flex flex-col gap-0.5">
            <span className={`font-medium ${TONE_TEXT[watchBadge.tone]}`}>文件监听 · {watchBadge.label}</span>
            <span className="text-muted">{watchBadge.detail}</span>
          </div>
        </div>
      </section>

      {/* 项目识别摘要 */}
      <section aria-label="项目识别摘要" className="rounded-xl border border-line bg-raised p-5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h3 className="text-[15px] font-semibold text-primary">项目识别</h3>
          {view.identifiedAtText && <span className="text-xs text-muted">最近识别：{view.identifiedAtText}</span>}
        </div>
        <p className="mt-1 text-xs text-muted">{view.readOnlyNote}</p>
        <p className="mt-2 rounded-md bg-subtle px-3 py-2 text-xs text-body">{view.packageManagerNote}</p>
        <p role="alert" className="mt-2 text-xs break-all text-err empty:hidden">
          {loadError}
        </p>
        {view.emptyMessage && <p className="mt-3 text-sm text-muted">{view.emptyMessage}</p>}
        <div className="mt-3 flex flex-col gap-4">
          {view.workspaces.map((ws) => (
            <WorkspaceIdentificationCard key={ws.workspaceId} workspace={ws} />
          ))}
        </div>
      </section>

      {/* 验证命令分节入口（复用既有 Verification 面板） */}
      <section
        aria-label="验证命令"
        data-section="verification"
        className="rounded-xl border border-line bg-raised p-5"
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-[15px] font-semibold text-primary">验证命令</h3>
            <p className="mt-1 text-xs text-muted">
              与工作台 Verification 面板共用同一份发现与调整结果，包管理器判断同源。
            </p>
          </div>
          {onOpenVerification && (
            <button type="button" onClick={onOpenVerification} className={BUTTON}>
              打开 Verification 面板
            </button>
          )}
        </div>
        {editor ? (
          <div className="mt-3">
            <VerificationPanel workspace={project.activeWorkspace} editor={editor} />
          </div>
        ) : (
          <p className="mt-3 text-xs text-muted">在工作台 Verification 面板中可查看与调整本项目的验证命令及证据。</p>
        )}
      </section>

      {/* 工作目录分节容器（预留给票 149 整合添加／重定位／说明文件开关／移除） */}
      <section aria-label="工作目录" data-section="workspaces" className="rounded-xl border border-line bg-raised p-5">
        <h3 className="text-[15px] font-semibold text-primary">工作目录</h3>
        {workspacesSection ?? (
          <ul className="mt-3 flex flex-col gap-2 text-xs">
            {workspaceRows.length === 0 ? (
              <li className="text-muted">当前项目尚未登记活动的工作目录。</li>
            ) : (
              workspaceRows.map((row) => (
                <li key={row.id} className="rounded-md bg-subtle px-3 py-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium text-primary">{row.label}</span>
                    {row.isActive && (
                      <span className="rounded border border-line px-1.5 py-0.5 text-[11px] text-body">当前选定</span>
                    )}
                    <span className={TONE_TEXT[row.status.tone]}>{row.status.label}</span>
                  </div>
                  <p className="mt-0.5 font-mono break-all text-muted">{row.rootPath}</p>
                </li>
              ))
            )}
          </ul>
        )}
      </section>

      {/* 危险区分节容器（预留给票 149 接入数据占用与彻底清除项目应用内数据） */}
      <section aria-label="危险区" data-section="danger-zone" className="rounded-xl border border-line bg-raised p-5">
        <h3 className="text-[15px] font-semibold text-primary">危险区</h3>
        {dangerZoneSection ?? (
          <p className="mt-2 text-xs text-muted">工作目录移除与项目应用内数据清除入口将在此分节呈现。</p>
        )}
      </section>
    </section>
  );
}

function WorkspaceIdentificationCard({ workspace }: { workspace: WorkspaceIdentificationView }) {
  if (!workspace.available) {
    return (
      <div className="rounded-lg border border-line bg-subtle p-4 text-xs">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <span className="font-medium text-primary">{workspace.label}</span>
          <span className="text-err">{workspace.unavailableTitle}</span>
        </div>
        <p className="mt-1 font-mono break-all text-muted">{workspace.rootPath}</p>
        <p className="mt-2 text-err">{workspace.unavailableDetail}</p>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-3 rounded-lg border border-line bg-subtle p-4 text-xs">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <span className="text-sm font-medium text-primary">{workspace.label}</span>
          <span className="ml-2 rounded border border-line px-1.5 py-0.5 text-[11px] text-body">
            {workspace.ecosystemLabel}
          </span>
        </div>
        <span className="font-mono break-all text-muted">{workspace.rootPath}</span>
      </div>

      {/* 解析／读取失败提示 */}
      {workspace.issues.length > 0 && (
        <div role="alert" className="rounded-md border border-line bg-raised p-3">
          <p className="font-medium text-err">清单与配置读取问题</p>
          <ul className="mt-1 flex flex-col gap-1">
            {workspace.issues.map((issue) => (
              <li key={`${issue.sourceFile}-${issue.reason}`} className="text-err">
                <span className="font-mono">{issue.sourceFile}</span>：{issue.reason}
                <span className="ml-2 text-muted">（{issue.identifiedAtText}）</span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {/* 核心事实：包名、包管理器、框架 */}
      <dl className="grid grid-cols-[6.5rem_1fr] gap-x-3 gap-y-2">
        {workspace.packageName && (
          <>
            <dt className="text-muted">包名称</dt>
            <dd className="text-primary">
              <span className="font-mono">{workspace.packageName.value}</span>
              <ProvenanceMeta
                sourceFile={workspace.packageName.sourceFile}
                identifiedAtText={workspace.packageName.identifiedAtText}
              />
            </dd>
          </>
        )}

        <dt className="text-muted">包管理器</dt>
        <dd>
          <span className={`font-medium ${TONE_TEXT[workspace.packageManager.tone]}`}>
            {workspace.packageManager.label}
          </span>
          <span className="ml-2 text-muted">{workspace.packageManager.detail}</span>
          <ProvenanceMeta
            sourceFile={workspace.packageManager.sourceFile}
            identifiedAtText={workspace.packageManager.identifiedAtText}
          />
        </dd>

        <dt className="text-muted">框架</dt>
        <dd>
          {workspace.frameworks.length === 0 ? (
            <div>
              <span className="text-muted">{workspace.frameworksEmptyLabel}</span>
              {workspace.frameworksNote && <span className="ml-2 text-muted">{workspace.frameworksNote}</span>}
            </div>
          ) : (
            <ul className="flex flex-wrap gap-2">
              {workspace.frameworks.map((fw) => (
                <li key={fw.value} className="rounded border border-line bg-raised px-2 py-0.5 text-primary">
                  {fw.value}
                  <ProvenanceMeta sourceFile={fw.sourceFile} identifiedAtText={fw.identifiedAtText} />
                </li>
              ))}
            </ul>
          )}
        </dd>

        {workspace.jsConfigs.length > 0 && (
          <>
            <dt className="text-muted">语言配置</dt>
            <dd>
              <ul className="flex flex-col gap-1">
                {workspace.jsConfigs.map((cfg) => (
                  <li key={cfg.sourceFile} className="text-primary">
                    {cfg.value}
                    <ProvenanceMeta sourceFile={cfg.sourceFile} identifiedAtText={cfg.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}

        {workspace.runtimeConstraints.length > 0 && (
          <>
            <dt className="text-muted">运行时约束</dt>
            <dd>
              <ul className="flex flex-col gap-1">
                {workspace.runtimeConstraints.map((item) => (
                  <li key={`${item.sourceFile}-${item.value}`} className="font-mono text-primary">
                    {item.value}
                    <ProvenanceMeta sourceFile={item.sourceFile} identifiedAtText={item.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}

        <dt className="text-muted">Git 远端</dt>
        <dd>
          {workspace.gitRemotes.length === 0 ? (
            <span className="text-muted">未检测到 Git 远端</span>
          ) : (
            <ul className="flex flex-col gap-1">
              {workspace.gitRemotes.map((remote) => (
                <li key={`${remote.name}-${remote.value}`} className="break-all text-primary">
                  <span className="font-medium">{remote.name}</span>{' '}
                  <span className="font-mono text-body">{remote.value}</span>
                  <ProvenanceMeta sourceFile={remote.sourceFile} identifiedAtText={remote.identifiedAtText} />
                </li>
              ))}
            </ul>
          )}
        </dd>

        <dt className="text-muted">语言占比</dt>
        <dd className="flex flex-col gap-1">
          <p className="text-muted">{workspace.languages.summaryText}</p>
          {workspace.languages.truncationNotice && (
            <p className="font-medium text-active">{workspace.languages.truncationNotice}</p>
          )}
          {workspace.languages.unreadableNotice && (
            <p className="text-active">{workspace.languages.unreadableNotice}</p>
          )}
          {workspace.languages.items.length > 0 && (
            <ul className="mt-1 flex flex-wrap gap-2">
              {workspace.languages.items.map((lang) => (
                <li key={lang.value} className="rounded border border-line bg-raised px-2 py-0.5 text-primary">
                  {lang.value} {lang.percentText}
                  <span className="ml-1 text-muted">（{lang.files}）</span>
                </li>
              ))}
            </ul>
          )}
          <ProvenanceMeta
            sourceFile={workspace.languages.sourceFile}
            identifiedAtText={workspace.languages.identifiedAtText}
          />
        </dd>

        {workspace.scripts.length > 0 && (
          <>
            <dt className="text-muted">package 脚本</dt>
            <dd>
              <ul className="flex flex-col gap-1 font-mono">
                {workspace.scripts.map((script) => (
                  <li key={script.name} className="break-all text-body">
                    <span className="text-primary">{script.name}</span>: {script.value}
                    <ProvenanceMeta sourceFile={script.sourceFile} identifiedAtText={script.identifiedAtText} />
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}
      </dl>
    </div>
  );
}

function ProvenanceMeta({ sourceFile, identifiedAtText }: { sourceFile: string | null; identifiedAtText: string }) {
  return (
    <span className="ml-2 font-sans text-[11px] text-muted">
      {sourceFile ? `来源 ${sourceFile} · ${identifiedAtText}` : identifiedAtText}
    </span>
  );
}
