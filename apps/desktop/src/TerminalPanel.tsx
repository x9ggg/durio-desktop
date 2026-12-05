// 终端抽屉（票 64、65、66、147、166）：原型 20 双栏可折叠抽屉（左侧 240px 按 Workspace 分组的终端列表
// ＋右侧命令栏、两档固定网格 80×24／120×32 与限高可滚动输出视口）。
// 仅在抽屉可见且父容器具备非零宽高时首次执行 term.open()，此后以 hidden 保活不重复订阅或重放输出；
// 原位跟随 Custard／Husk 双主题更新 xterm 配色，保留 Geist Mono + liga:0、droppedNotice 与 LITERAL 契约。
// 判断都在 terminalView.ts 与 terminal/terminalLifecycle.ts。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useMemo, useRef, useState } from 'react';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import {
  EVENT_TERMINAL_CHANGED,
  EVENT_TERMINAL_OUTPUT,
  type TermSize,
  type TerminalMode,
  type TerminalAnswer,
  type TerminalChunk,
  type TerminalOutput,
  type TerminalView,
  type WorkspaceView,
} from '@durio/protocol';
import { DOT } from './runView.ts';
import { shownCommand } from './contentCleanupView.ts';
import { InstanceRecoveryPanel } from './RecoveryPanel.tsx';
import './editor/editorTerminal.css';
import { codeFont } from './font.ts';
import { LITERAL } from './literalInput.ts';
import { createDeferredTerminalScreen, type DeferredTerminalScreen } from './terminal/terminalLifecycle.ts';
import {
  droppedNotice,
  followScreen,
  followTerminals,
  jobStatus,
  rowLabels,
  screenCaption,
  serviceStatus,
  shownTerminal,
  terminalControls,
  terminalGroups,
  terminalStatus,
  type JobStatus,
  type ServiceStatus,
  type TerminalGroup,
  type TerminalsState,
} from './terminalView.ts';
import { useTheme } from './theme/index.ts';
import { Button, IconButton, Tag } from './ui/index.ts';
import { workspaceLabelFromPath } from './reviewView.ts';

const SIZES: TermSize[] = [
  { rows: 24, cols: 80 },
  { rows: 32, cols: 120 },
];
const sizeText = (size: TermSize) => `${size.cols}×${size.rows}`;

export function TerminalPanel({
  workspace,
  projectId,
  workspaces,
  visible = true,
  onCollapse,
}: {
  workspace: WorkspaceView | null | undefined;
  projectId?: string;
  workspaces?: WorkspaceView[];
  visible?: boolean;
  onCollapse?: () => void;
}) {
  const [state, setState] = useState<TerminalsState>({ terminals: [], open: undefined, notice: '' });
  const [error, setError] = useState<string>();
  const [size, setSize] = useState<TermSize>(SIZES[0]!);
  const [showStartForm, setShowStartForm] = useState(false);
  const effectiveProjectId = projectId ?? workspace?.workspace.projectId ?? null;
  const projectIdRef = useRef<string | null>(effectiveProjectId);
  projectIdRef.current = effectiveProjectId;

  const availableWorkspaces = useMemo(
    () => (workspaces ?? (workspace ? [workspace] : [])).filter((w) => w.directory.state === 'available'),
    [workspaces, workspace],
  );
  const defaultWorkspaceId =
    (workspace && workspace.directory.state === 'available' ? workspace.workspace.id : undefined) ??
    availableWorkspaces[0]?.workspace.id;
  const [selectedTarget, setSelectedTarget] = useState<string | undefined>(defaultWorkspaceId);
  const targetWorkspaceId =
    selectedTarget && availableWorkspaces.some((w) => w.workspace.id === selectedTarget)
      ? selectedTarget
      : defaultWorkspaceId;

  useEffect(() => {
    setSelectedTarget(defaultWorkspaceId);
  }, [defaultWorkspaceId]);

  const panel = useMemo(
    () =>
      followTerminals(
        {
          list: () =>
            projectIdRef.current
              ? invoke<TerminalView[]>('list_terminals', { projectId: projectIdRef.current, workspaceId: null })
              : Promise.resolve([]),
          listActive: () => invoke<TerminalView[]>('list_active_terminals'),
          start: (request) => invoke<TerminalView>('start_terminal', { request }),
          restart: (sessionId, nextSize) => invoke<TerminalView>('restart_terminal', { sessionId, size: nextSize }),
          stop: (instanceId) => invoke<TerminalAnswer>('stop_terminal', { instanceId }),
          openService: (instanceId) => invoke<TerminalAnswer>('open_service', { instanceId }),
          keep: (instanceId) => invoke<TerminalView>('keep_service', { instanceId }),
          promote: (instanceId) =>
            invoke<TerminalView>('promote_terminal_to_job', { instanceId, grantExpiresAt: null }),
          suspend: (instanceId) => invoke<TerminalAnswer>('suspend_terminal', { instanceId }),
          resume: (instanceId) => invoke<TerminalAnswer>('resume_terminal', { instanceId }),
          restartJob: (jobId, nextSize) => invoke<TerminalView>('restart_background_job', { jobId, size: nextSize }),
        },
        (next) => {
          setState(next);
          setError(undefined);
        },
        (e) => setError(String(e)),
      ),
    [],
  );

  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void panel.refresh();
    void listen(EVENT_TERMINAL_CHANGED, () => {
      if (active) void panel.refresh();
    }).then(
      (unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      },
      (e: unknown) => {
        if (active) setError(String(e));
      },
    );
    return () => {
      active = false;
      stop?.();
    };
  }, [panel, effectiveProjectId, workspace?.workspace.id]);

  const groups = terminalGroups(state.terminals, {
    activeWorkspaceId: workspace?.workspace.id,
    otherProjectSessionIds: state.otherProjectIds,
  });
  const activeTerminal = shownTerminal(state);
  const startFormVisible = showStartForm || !activeTerminal;

  return (
    <section className="du-term-drawer" aria-label="终端">
      <aside className="du-term-sidebar" aria-label="终端会话列表">
        <div className="du-term-side-head">
          <span className="flex items-center gap-1.5 text-primary">
            <span>终端</span>
            {state.terminals.length > 0 && <Tag mono>{state.terminals.length}</Tag>}
          </span>
          <IconButton
            icon="plus"
            size="sm"
            active={showStartForm}
            label="运行新终端命令"
            onClick={() => setShowStartForm((open) => !open)}
          />
        </div>
        <div className="du-term-side-list">
          {groups.length === 0 ? (
            <p className="px-2 py-3 text-xs text-muted">暂无终端会话。在右侧输入命令即可启动。</p>
          ) : (
            groups.map((group) => (
              <TerminalGroupView
                key={`${group.otherProject ? 'other' : 'project'}:${group.workspaceId}`}
                group={group}
                openSessionId={state.open}
                size={size}
                panel={panel}
              />
            ))
          )}
        </div>
      </aside>

      <div className="du-term-main">
        {startFormVisible && (
          <div className="shrink-0 border-b border-line bg-sidebar px-3 py-2">
            <StartForm
              size={size}
              onSize={setSize}
              workspaces={availableWorkspaces}
              targetWorkspaceId={targetWorkspaceId}
              showTargetSelector={
                availableWorkspaces.length > 1 ||
                (targetWorkspaceId !== undefined && targetWorkspaceId !== workspace?.workspace.id)
              }
              onTargetWorkspace={setSelectedTarget}
              onSubmit={(wsId, command, mode, port, readOnly) => {
                void panel.submit(wsId, command, mode, port, readOnly);
                setShowStartForm(false);
              }}
            />
          </div>
        )}

        <p role="alert" className="shrink-0 border-b border-line bg-subtle px-3 py-1 text-xs text-err empty:hidden">
          {error}
        </p>
        <p role="status" className="shrink-0 border-b border-line bg-subtle px-3 py-1 text-xs text-active empty:hidden">
          {state.notice}
        </p>

        {activeTerminal ? (
          <OpenScreen
            terminal={activeTerminal}
            size={size}
            visible={visible}
            onSize={setSize}
            onNotice={panel.notice}
            onStop={() => void panel.stop(activeTerminal.instance.instanceId)}
            onRestart={() => void panel.restart(activeTerminal.sessionId, size)}
            onBrowser={() => void panel.openService(activeTerminal.instance.instanceId)}
            onKeep={() => void panel.keep(activeTerminal.instance.instanceId)}
            onPromote={() => void panel.promote(activeTerminal.instance.instanceId)}
            onSuspend={() => void panel.suspend(activeTerminal.instance.instanceId)}
            onResume={() => void panel.resume(activeTerminal.instance.instanceId)}
            onRestartJob={() => {
              if (activeTerminal.instance.owner.kind === 'job') {
                void panel.restartJob(activeTerminal.instance.owner.jobId, size);
              }
            }}
            onCollapse={onCollapse}
          />
        ) : (
          <div className="flex flex-1 flex-col items-center justify-center gap-2 p-4 text-xs text-muted">
            <p>选择一个终端会话查看输出，或在上方启动新命令。</p>
            {onCollapse && (
              <Button size="sm" variant="ghost" icon="x" onClick={onCollapse}>
                收起终端抽屉
              </Button>
            )}
          </div>
        )}
      </div>
    </section>
  );
}

function TerminalGroupView({
  group,
  openSessionId,
  size,
  panel,
}: {
  group: TerminalGroup;
  openSessionId: string | undefined;
  size: TermSize;
  panel: ReturnType<typeof followTerminals>;
}) {
  return (
    <section className="flex flex-col gap-1.5" aria-label={`工作目录终端 · ${group.label}`}>
      <p className="flex flex-wrap items-center gap-1.5 px-1 text-[11px] text-muted">
        <span className="font-medium text-primary">{group.label}</span>
        {group.badge && <Tag tone="outline">{group.badge}</Tag>}
      </p>
      <ul className="flex flex-col gap-1.5">
        {group.terminals.map((terminal) => (
          <TerminalRow
            key={terminal.sessionId}
            terminal={terminal}
            open={terminal.sessionId === openSessionId}
            onOpen={() => panel.toggle(terminal.sessionId)}
            onStop={() => void panel.stop(terminal.instance.instanceId)}
            onRestart={() => void panel.restart(terminal.sessionId, size)}
            onBrowser={() => void panel.openService(terminal.instance.instanceId)}
            onKeep={() => void panel.keep(terminal.instance.instanceId)}
            onPromote={() => void panel.promote(terminal.instance.instanceId)}
            onSuspend={() => void panel.suspend(terminal.instance.instanceId)}
            onResume={() => void panel.resume(terminal.instance.instanceId)}
            onRestartJob={() => {
              if (terminal.instance.owner.kind === 'job') {
                void panel.restartJob(terminal.instance.owner.jobId, size);
              }
            }}
          />
        ))}
      </ul>
    </section>
  );
}

function StartForm({
  size,
  onSize,
  workspaces,
  targetWorkspaceId,
  showTargetSelector,
  onTargetWorkspace,
  onSubmit,
}: {
  size: TermSize;
  onSize: (size: TermSize) => void;
  workspaces: WorkspaceView[];
  targetWorkspaceId: string | undefined;
  showTargetSelector: boolean;
  onTargetWorkspace: (workspaceId: string) => void;
  onSubmit: (
    workspaceId: string | undefined,
    command: string,
    mode: TerminalMode,
    port: string,
    readOnly: boolean,
  ) => void;
}) {
  const [command, setCommand] = useState('');
  const [pty, setPty] = useState(true);
  const [port, setPort] = useState('');
  const [readOnly, setReadOnly] = useState(false);
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    onSubmit(targetWorkspaceId, command, pty ? { kind: 'pty', size } : { kind: 'pipes' }, port, readOnly);
    setCommand('');
  };
  return (
    <form onSubmit={submit} className="flex flex-wrap items-center gap-1.5 text-xs">
      {showTargetSelector && workspaces.length > 0 && (
        <select
          aria-label="目标工作目录"
          value={targetWorkspaceId ?? ''}
          onChange={(e) => onTargetWorkspace(e.target.value)}
          className="rounded-md border border-line bg-base px-2 py-1 text-xs text-primary"
        >
          {workspaces.map((ws) => (
            <option key={ws.workspace.id} value={ws.workspace.id}>
              {workspaceLabelFromPath(ws.workspace.rootPath) ?? ws.workspace.rootPath}
            </option>
          ))}
        </select>
      )}
      <input
        aria-label="终端命令"
        {...LITERAL}
        value={command}
        onChange={(e) => setCommand(e.target.value)}
        placeholder="在 Workspace 根目录运行的命令，例如 pnpm install"
        className="min-w-44 flex-1 rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary"
      />
      <input
        aria-label="开发服务器端口"
        {...LITERAL}
        value={port}
        onChange={(e) => setPort(e.target.value)}
        placeholder="端口（可选）"
        inputMode="numeric"
        className="w-28 rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary"
      />
      <label className="flex items-center gap-1 text-muted">
        <input type="checkbox" checked={pty} onChange={(e) => setPty(e.target.checked)} />
        伪终端
      </label>
      <label className="flex items-center gap-1 text-muted">
        <input
          type="checkbox"
          aria-label="以工作目录只读模式运行"
          checked={readOnly}
          onChange={(e) => setReadOnly(e.target.checked)}
        />
        工作目录只读
      </label>
      <select
        aria-label="终端尺寸"
        value={sizeText(size)}
        onChange={(e) => onSize(SIZES.find((s) => sizeText(s) === e.target.value)!)}
        className="rounded-md border border-line bg-base px-1.5 py-1 text-xs text-primary"
      >
        {SIZES.map((s) => (
          <option key={sizeText(s)}>{sizeText(s)}</option>
        ))}
      </select>
      <Button type="submit" size="sm" variant="primary" disabled={!command.trim() || !targetWorkspaceId}>
        运行
      </Button>
    </form>
  );
}

function TerminalRow({
  terminal,
  open,
  onOpen,
  onStop,
  onRestart,
  onBrowser,
  onKeep,
  onPromote,
  onSuspend,
  onResume,
  onRestartJob,
}: {
  terminal: TerminalView;
  open: boolean;
  onOpen: () => void;
  onStop: () => void;
  onRestart: () => void;
  onBrowser: () => void;
  onKeep: () => void;
  onPromote: () => void;
  onSuspend: () => void;
  onResume: () => void;
  onRestartJob: () => void;
}) {
  const status = terminalStatus(terminal);
  const service = serviceStatus(terminal);
  const job = jobStatus(terminal);
  const controls = terminalControls(terminal);
  const labels = rowLabels(terminal, open);
  return (
    <li
      className={`rounded-md border px-2 py-1.5 text-xs ${
        open ? 'border-line-strong bg-selected' : 'border-line bg-raised'
      }`}
    >
      <p className="flex items-start gap-1.5">
        <span className={`mt-1 size-2 shrink-0 rounded-full ${DOT[status.tone]}`} />
        <span className="min-w-0 flex-1 font-mono break-all text-primary">{shownCommand(terminal.command)}</span>
        <span className="shrink-0 text-[10px] text-faint">{labels.mode}</span>
      </p>
      <p className="mt-0.5 text-[11px] text-muted">
        <span className="font-medium text-primary">{status.label}</span> · {status.detail}
      </p>
      <p className="mt-0.5 text-[11px] text-active empty:hidden">{status.note}</p>
      <ServiceLine status={service} />
      <JobLine status={job} />
      <div className="mt-1.5 flex flex-wrap gap-1">
        <Button size="sm" variant={open ? 'primary' : 'default'} onClick={onOpen}>
          {labels.view}
        </Button>
        <Button size="sm" disabled={!controls.stop} onClick={onStop}>
          停止
        </Button>
        <Button size="sm" disabled={!controls.restart} onClick={onRestart}>
          重启
        </Button>
        <BrowserButton shown={service !== undefined} enabled={controls.browser} onClick={onBrowser} />
        <KeepButton shown={controls.keep} onClick={onKeep} />
        <PromoteButton shown={controls.promote} onClick={onPromote} />
        <SuspendResumeButton
          canSuspend={controls.suspend}
          canResume={controls.resume}
          onSuspend={onSuspend}
          onResume={onResume}
        />
        <RestartJobButton shown={controls.restartJob} onClick={onRestartJob} />
      </div>
    </li>
  );
}

/** 开发服务器的服务状态行；普通终端没有。 */
function ServiceLine({ status }: { status: ServiceStatus | undefined }) {
  if (!status) return null;
  return (
    <section className="mt-1 flex items-start gap-1.5 text-[11px] text-muted" aria-label="开发服务器状态">
      <span className={`mt-1 size-2 shrink-0 rounded-full ${DOT[status.tone]}`} />
      <span>
        <span className="font-medium text-primary">开发服务器{status.label}</span> · {status.detail}
      </span>
    </section>
  );
}

/** 后台作业（票 66）的身份、授权与占用行；其他实例没有。 */
function JobLine({ status }: { status: JobStatus | undefined }) {
  if (!status) return null;
  return (
    <section className="mt-1 text-[11px] text-muted" aria-label="后台作业">
      <span className="font-medium text-primary">{status.label}</span> · {status.detail}
    </section>
  );
}

/** Run 的服务仍在运行时才有：保留为后台作业，Run 结束后按作业自己的授权继续运行（票 66）。 */
function KeepButton({ shown, onClick }: { shown: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <Button size="sm" aria-label="保留为后台作业" onClick={onClick}>
      保留为后台作业
    </Button>
  );
}

/** 用户受管终端运行时可将当前实例原地提升为独立后台作业（票 174）。 */
function PromoteButton({ shown, onClick }: { shown: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <Button size="sm" aria-label="转为后台作业" onClick={onClick}>
      转为后台作业
    </Button>
  );
}

/** 进程组挂起（SIGSTOP）／继续（SIGCONT）：保留既有资源与写锁，明确区别于 Agent 暂停（票 174）。 */
function SuspendResumeButton({
  canSuspend,
  canResume,
  onSuspend,
  onResume,
}: {
  canSuspend: boolean;
  canResume: boolean;
  onSuspend: () => void;
  onResume: () => void;
}) {
  if (canSuspend) {
    return (
      <Button
        size="sm"
        variant="ghost"
        aria-label="挂起进程组（保留既有资源与写锁，区别于 Agent 暂停）"
        onClick={onSuspend}
      >
        挂起进程组
      </Button>
    );
  }
  if (canResume) {
    return (
      <Button size="sm" variant="primary" aria-label="继续进程组" onClick={onResume}>
        继续进程组
      </Button>
    );
  }
  return null;
}

/** 已收束的独立后台作业按持久化作业授权显式重启（票 174）。 */
function RestartJobButton({ shown, onClick }: { shown: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <Button size="sm" aria-label="按作业授权重启" onClick={onClick}>
      按作业授权重启
    </Button>
  );
}

/** 开发服务器才有：就绪时由宿主在外部浏览器打开实际地址。 */
function BrowserButton({ shown, enabled, onClick }: { shown: boolean; enabled: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <Button size="sm" disabled={!enabled} onClick={onClick}>
      在浏览器中打开
    </Button>
  );
}

type ScreenView = ReturnType<typeof followScreen>;

/** 打开着的那个终端的视图；每个实例一个视图（key 为实例身份）。 */
function OpenScreen(props: {
  terminal: TerminalView;
  size: TermSize;
  visible: boolean;
  onSize: (size: TermSize) => void;
  onNotice: (text: string) => void;
  onStop: () => void;
  onRestart: () => void;
  onBrowser: () => void;
  onKeep: () => void;
  onPromote: () => void;
  onSuspend: () => void;
  onResume: () => void;
  onRestartJob: () => void;
  onCollapse?: () => void;
}) {
  return <TerminalScreen key={props.terminal.instance.instanceId} {...props} />;
}

/** 一个实例的终端视图：首次可见且容器非零面积时延迟 term.open()，后续以 hidden 保活并原位热更新主题。 */
function TerminalScreen({
  terminal,
  size,
  visible,
  onSize,
  onNotice,
  onStop,
  onRestart,
  onBrowser,
  onKeep,
  onPromote,
  onSuspend,
  onResume,
  onRestartJob,
  onCollapse,
}: {
  terminal: TerminalView;
  size: TermSize;
  visible: boolean;
  onSize: (size: TermSize) => void;
  onNotice: (text: string) => void;
  onStop: () => void;
  onRestart: () => void;
  onBrowser: () => void;
  onKeep: () => void;
  onPromote: () => void;
  onSuspend: () => void;
  onResume: () => void;
  onRestartJob: () => void;
  onCollapse?: () => void;
}) {
  const [dropped, setDropped] = useState(0);
  const { host, view, clear } = useScreen(terminal, size, visible, onNotice, setDropped);
  const truncated = droppedNotice(dropped);
  const status = terminalStatus(terminal);
  const service = serviceStatus(terminal);
  const controls = terminalControls(terminal);

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
      <div className="du-term-header">
        <div className="du-term-header-info">
          <span className={`size-2 shrink-0 rounded-full ${DOT[status.tone]}`} />
          <span className="du-term-header-title font-mono text-xs text-primary">{shownCommand(terminal.command)}</span>
          <span className="du-term-header-caption text-[11px] text-faint">{screenCaption(terminal)}</span>
        </div>
        <div className="du-term-header-actions">
          <select
            aria-label="当前终端尺寸"
            value={sizeText(size)}
            onChange={(e) => onSize(SIZES.find((s) => sizeText(s) === e.target.value)!)}
            className="rounded border border-line bg-base px-1.5 py-0.5 font-mono text-[11px] text-primary"
          >
            {SIZES.map((s) => (
              <option key={sizeText(s)}>{sizeText(s)}</option>
            ))}
          </select>
          <Button size="sm" variant="ghost" onClick={clear}>
            清空
          </Button>
          <Button size="sm" variant="ghost" icon="refresh" disabled={!controls.restart} onClick={onRestart}>
            重启
          </Button>
          <Button size="sm" variant="ghost" icon="stop" disabled={!controls.stop} onClick={onStop}>
            停止
          </Button>
          <BrowserButton shown={service !== undefined} enabled={controls.browser} onClick={onBrowser} />
          <KeepButton shown={controls.keep} onClick={onKeep} />
          <PromoteButton shown={controls.promote} onClick={onPromote} />
          <SuspendResumeButton
            canSuspend={controls.suspend}
            canResume={controls.resume}
            onSuspend={onSuspend}
            onResume={onResume}
          />
          <RestartJobButton shown={controls.restartJob} onClick={onRestartJob} />
          {onCollapse && <IconButton icon="x" size="sm" label="收起终端抽屉" onClick={onCollapse} />}
        </div>
      </div>

      <p role="status" className="shrink-0 border-b border-line bg-subtle px-3 py-1 text-xs text-active empty:hidden">
        {truncated}
      </p>

      {terminal.instance.owner.kind === 'job' &&
        terminal.instance.endedAt !== null &&
        terminal.instance.collection?.state === 'pending' && (
          <div
            data-testid="instance-recovery-scroll"
            className="min-h-0 max-h-[75%] shrink overflow-y-auto border-b border-line bg-subtle px-3 py-2"
          >
            <InstanceRecoveryPanel
              instanceId={terminal.instance.instanceId}
              revision={terminal.instance.userRelease?.confirmedAt ?? 0}
            />
          </div>
        )}

      <div className="du-term-viewport">
        <section ref={host} aria-label="终端输出" className="min-h-full min-w-fit" />
      </div>

      <PipesInput lines={view?.lines} />
    </div>
  );
}

/**
 * 延迟 open + 隐藏保活 + 双主题热同步（票 166）：
 * - 同一 `instanceId` 仅创建一份 `createDeferredTerminalScreen`；
 * - 仅在 `visible && width > 0 && height > 0` 时首次触发延迟打开并订阅一次 `EVENT_TERMINAL_OUTPUT`；
 * - 主题切换与抽屉折叠／再展开均不触发重新 open 或重复订阅。
 */
function useScreen(
  terminal: TerminalView,
  size: TermSize,
  visible: boolean,
  onNotice: (text: string) => void,
  onDropped: (droppedBytes: number) => void,
): { host: React.RefObject<HTMLElement | null>; view: ScreenView | undefined; clear: () => void } {
  const theme = useTheme();
  const host = useRef<HTMLElement>(null);
  const initialSize = useRef(size);
  const initialTheme = useRef(theme.effective);
  const visibleRef = useRef(visible);
  visibleRef.current = visible;
  const callbacks = useRef({ onNotice, onDropped });
  callbacks.current = { onNotice, onDropped };
  const screenRef = useRef<DeferredTerminalScreen<ScreenView> | null>(null);
  const [view, setView] = useState<ScreenView>();
  const instanceId = terminal.instance.instanceId;
  const pty = terminal.pty;

  useEffect(() => {
    const container = host.current;
    if (!container) return;

    const screen = createDeferredTerminalScreen<ScreenView, HTMLElement, Terminal>({
      container,
      initialSize: initialSize.current,
      initialTheme: initialTheme.current,
      createTerminal: (sz) =>
        new Terminal({
          rows: sz.rows,
          cols: sz.cols,
          disableStdin: !pty,
          fontFamily: codeFont(),
        }),
      startFollow: (xterm) =>
        followScreen(instanceId, pty, {
          write: (bytes) => xterm.write(bytes),
          listen: (onChunk) => listen<TerminalChunk>(EVENT_TERMINAL_OUTPUT, (event) => onChunk(event.payload)),
          output: () => invoke<TerminalOutput>('terminal_output', { instanceId }),
          onData: (onData) => xterm.onData(onData),
          send: (data, close) => invoke<TerminalAnswer>('terminal_input', { instanceId, data, close }),
          resize: (next) => invoke<TerminalAnswer>('resize_terminal', { instanceId, size: next }),
          notice: (text) => callbacks.current.onNotice(text),
          fit: (next) => xterm.resize(next.cols, next.rows),
          onDropped: (bytes) => callbacks.current.onDropped(bytes),
        }),
      onViewChange: setView,
    });
    screenRef.current = screen;

    const measure = () => {
      const rect = container.getBoundingClientRect();
      screen.observe(visibleRef.current, { width: rect.width, height: rect.height });
    };
    measure();
    const rafId = requestAnimationFrame(measure);
    const observer =
      typeof ResizeObserver === 'function'
        ? new ResizeObserver((entries) => {
            const box = entries[0]?.contentRect;
            if (box) {
              screen.observe(visibleRef.current, { width: box.width, height: box.height });
            } else {
              measure();
            }
          })
        : undefined;
    observer?.observe(container);

    const onVisibilityChange = () => {
      if (document.visibilityState === 'visible' && visibleRef.current) {
        screen.refresh();
      }
    };
    document.addEventListener('visibilitychange', onVisibilityChange);

    return () => {
      document.removeEventListener('visibilitychange', onVisibilityChange);
      cancelAnimationFrame(rafId);
      observer?.disconnect();
      screen.dispose();
      screenRef.current = null;
    };
  }, [instanceId, pty]);

  useEffect(() => {
    const container = host.current;
    const screen = screenRef.current;
    if (!container || !screen) return;
    const rect = container.getBoundingClientRect();
    screen.observe(visible, { width: rect.width, height: rect.height });
    const rafId = requestAnimationFrame(() => {
      const nextRect = container.getBoundingClientRect();
      screen.observe(visible, { width: nextRect.width, height: nextRect.height });
    });
    return () => cancelAnimationFrame(rafId);
  }, [visible]);

  useEffect(() => {
    screenRef.current?.setTheme(theme.effective);
  }, [theme.effective]);

  useEffect(() => {
    screenRef.current?.setSize(size);
  }, [size]);

  const clear = () => screenRef.current?.clear();

  return { host, view, clear };
}

function PipesInput({ lines }: { lines: ScreenView['lines'] }) {
  if (!lines) return null;
  return <LineInput onLine={lines.line} onClose={lines.endInput} />;
}

/** 管道方式的输入：按行发送，或关闭标准输入（EOF）。 */
function LineInput({ onLine, onClose }: { onLine: (line: string) => void; onClose: () => void }) {
  const [line, setLine] = useState('');
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    onLine(line);
    setLine('');
  };
  return (
    <form onSubmit={submit} className="flex shrink-0 gap-2 border-t border-line bg-sidebar px-3 py-1.5 text-xs">
      <input
        aria-label="标准输入"
        {...LITERAL}
        value={line}
        onChange={(e) => setLine(e.target.value)}
        placeholder="输入一行并发送到标准输入"
        className="min-w-0 flex-1 rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary"
      />
      <Button type="submit" size="sm" variant="primary">
        发送一行
      </Button>
      <Button type="button" size="sm" onClick={onClose}>
        关闭输入
      </Button>
    </form>
  );
}
