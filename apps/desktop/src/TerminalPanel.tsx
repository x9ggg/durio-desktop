// 终端（票 64）：在当前 Workspace 运行安装／测试／构建等命令，显示流式输出与宿主记录的真实状态。
// 填了端口的是开发服务器（票 65）：另显示宿主核对的服务状态，就绪后可由宿主在外部浏览器打开实际地址。
// Run 的开发服务器可在该 Run 仍在执行时保留为后台作业（票 66），作业另显示身份、授权与占用。
// 输入、尺寸与停止带上当前显示的实例身份；关闭视图只是不再显示，进程继续运行，重新打开从宿主读回同一实例的输出。
// 命令、端口与标准输入都是字面量输入，展开 LITERAL（见 literalInput.ts；76 实机中 `--` 曾被换成破折号）。
// 判断都在 terminalView.ts。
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
import { codeFont } from './font.ts';
import { LITERAL } from './literalInput.ts';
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
import { workspaceLabelFromPath } from './reviewView.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';
const SIZES: TermSize[] = [
  { rows: 24, cols: 80 },
  { rows: 32, cols: 120 },
];
const sizeText = (size: TermSize) => `${size.cols}×${size.rows}`;

export function TerminalPanel({
  workspace,
  projectId,
  workspaces,
}: {
  workspace: WorkspaceView | null | undefined;
  projectId?: string;
  workspaces?: WorkspaceView[];
}) {
  const [state, setState] = useState<TerminalsState>({ terminals: [], open: undefined, notice: '' });
  const [error, setError] = useState<string>();
  const [size, setSize] = useState<TermSize>(SIZES[0]!);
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
          restart: (sessionId, size) => invoke<TerminalView>('restart_terminal', { sessionId, size }),
          stop: (instanceId) => invoke<TerminalAnswer>('stop_terminal', { instanceId }),
          openService: (instanceId) => invoke<TerminalAnswer>('open_service', { instanceId }),
          keep: (instanceId) => invoke<TerminalView>('keep_service', { instanceId }),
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

  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">终端</h2>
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
        onSubmit={(wsId, command, mode, port) => void panel.submit(wsId, command, mode, port)}
      />
      <p className="mt-2 text-sm text-err empty:hidden">{error}</p>
      <p className="mt-2 text-sm text-active empty:hidden">{state.notice}</p>
      <div className="mt-3 flex flex-col gap-3">
        {groups.map((group) => (
          <TerminalGroupView
            key={`${group.otherProject ? 'other' : 'project'}:${group.workspaceId}`}
            group={group}
            openSessionId={state.open}
            size={size}
            panel={panel}
          />
        ))}
      </div>
      <OpenScreen terminal={shownTerminal(state)} size={size} onNotice={panel.notice} />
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
    <section className="flex flex-col gap-2" aria-label={`工作目录终端 · ${group.label}`}>
      <p className="flex flex-wrap items-center gap-2 text-xs text-muted">
        <span className="font-medium text-primary">{group.label}</span>
        {group.badge && (
          <span className="rounded border border-line bg-subtle px-1.5 py-0.5 text-active">{group.badge}</span>
        )}
      </p>
      <ul className="flex flex-col gap-2">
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
  onSubmit: (workspaceId: string | undefined, command: string, mode: TerminalMode, port: string) => void;
}) {
  const [command, setCommand] = useState('');
  const [pty, setPty] = useState(true);
  const [port, setPort] = useState('');
  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    onSubmit(targetWorkspaceId, command, pty ? { kind: 'pty', size } : { kind: 'pipes' }, port);
  };
  return (
    <form onSubmit={submit} className="flex flex-wrap items-center gap-2 text-sm">
      {showTargetSelector && workspaces.length > 0 && (
        <select
          aria-label="目标工作目录"
          value={targetWorkspaceId ?? ''}
          onChange={(e) => onTargetWorkspace(e.target.value)}
          className="rounded-md border border-line bg-subtle px-2 py-1 text-xs text-primary"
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
        className="min-w-64 flex-1 rounded-md border border-line bg-subtle px-2 py-1 font-mono"
      />
      <input
        aria-label="开发服务器端口"
        {...LITERAL}
        value={port}
        onChange={(e) => setPort(e.target.value)}
        placeholder="开发服务器端口（可选）"
        inputMode="numeric"
        className="w-40 rounded-md border border-line bg-subtle px-2 py-1 font-mono"
      />
      <label className="flex items-center gap-1 text-muted">
        <input type="checkbox" checked={pty} onChange={(e) => setPty(e.target.checked)} />
        伪终端
      </label>
      <select
        aria-label="终端尺寸"
        value={sizeText(size)}
        onChange={(e) => onSize(SIZES.find((s) => sizeText(s) === e.target.value)!)}
        className="rounded-md border border-line bg-subtle px-1 py-1"
      >
        {SIZES.map((s) => (
          <option key={sizeText(s)}>{sizeText(s)}</option>
        ))}
      </select>
      <button
        type="submit"
        disabled={!command.trim() || !targetWorkspaceId}
        className="rounded-md bg-durio px-3 py-1 font-medium text-on-durio disabled:opacity-50"
      >
        运行
      </button>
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
}: {
  terminal: TerminalView;
  open: boolean;
  onOpen: () => void;
  onStop: () => void;
  onRestart: () => void;
  onBrowser: () => void;
  onKeep: () => void;
}) {
  const status = terminalStatus(terminal);
  const service = serviceStatus(terminal);
  const job = jobStatus(terminal);
  const controls = terminalControls(terminal);
  const labels = rowLabels(terminal, open);
  return (
    <li className="rounded-md bg-subtle px-3 py-2 text-sm">
      <p className="flex items-start gap-2">
        <span className={`mt-1.5 size-2 shrink-0 rounded-full ${DOT[status.tone]}`} />
        <span className="font-mono break-all text-primary">{shownCommand(terminal.command)}</span>
        <span className="shrink-0 text-xs text-muted">{labels.mode}</span>
      </p>
      <p className="mt-1 text-xs text-muted">
        <span className="font-medium text-primary">{status.label}</span> · {status.detail}
      </p>
      <p className="mt-1 text-xs text-active empty:hidden">{status.note}</p>
      <ServiceLine status={service} />
      <JobLine status={job} />
      <div className="mt-2 flex gap-2">
        <button type="button" className={BUTTON} onClick={onOpen}>
          {labels.view}
        </button>
        <button type="button" className={BUTTON} disabled={!controls.stop} onClick={onStop}>
          停止
        </button>
        <button type="button" className={BUTTON} disabled={!controls.restart} onClick={onRestart}>
          重启
        </button>
        <BrowserButton shown={service !== undefined} enabled={controls.browser} onClick={onBrowser} />
        <KeepButton shown={controls.keep} onClick={onKeep} />
      </div>
    </li>
  );
}

/** 开发服务器的服务状态行；普通终端没有。 */
function ServiceLine({ status }: { status: ServiceStatus | undefined }) {
  if (!status) return null;
  return (
    <section className="mt-1 flex items-start gap-2 text-xs text-muted" aria-label="开发服务器状态">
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
    <section className="mt-1 text-xs text-muted" aria-label="后台作业">
      <span className="font-medium text-primary">{status.label}</span> · {status.detail}
    </section>
  );
}

/** Run 的服务仍在运行时才有：保留为后台作业，Run 结束后按作业自己的授权继续运行（票 66）。 */
function KeepButton({ shown, onClick }: { shown: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <button type="button" className={BUTTON} onClick={onClick}>
      保留为后台作业
    </button>
  );
}

/** 开发服务器才有：就绪时由宿主在外部浏览器打开实际地址。 */
function BrowserButton({ shown, enabled, onClick }: { shown: boolean; enabled: boolean; onClick: () => void }) {
  if (!shown) return null;
  return (
    <button type="button" className={BUTTON} disabled={!enabled} onClick={onClick}>
      在浏览器中打开
    </button>
  );
}

type ScreenView = ReturnType<typeof followScreen>;

/** 打开着的那个终端的视图；没有打开的就不显示。每个实例一个视图（key 为实例身份）。 */
function OpenScreen(props: { terminal: TerminalView | undefined; size: TermSize; onNotice: (text: string) => void }) {
  const { terminal } = props;
  if (!terminal) return null;
  return <TerminalScreen key={terminal.instance.instanceId} {...props} terminal={terminal} />;
}

/** 一个实例的终端视图；卸载只是不再显示。 */
function TerminalScreen({
  terminal,
  size,
  onNotice,
}: {
  terminal: TerminalView;
  size: TermSize;
  onNotice: (text: string) => void;
}) {
  const [dropped, setDropped] = useState(0);
  const { host, view } = useScreen(terminal, size, onNotice, setDropped);
  const truncated = droppedNotice(dropped);
  return (
    <div className="mt-3 flex flex-col gap-2">
      <p className="text-xs text-muted">{screenCaption(terminal)}</p>
      <p role="status" className="text-xs text-active empty:hidden">
        {truncated}
      </p>
      <section ref={host} aria-label="终端输出" className="overflow-auto rounded-md bg-black p-1" />
      <PipesInput lines={view?.lines} />
    </div>
  );
}

/** 在 `host` 里创建 xterm 并交给 followScreen 接线；尺寸变化时跟随。每个实例一个视图（key 为实例身份）。 */
function useScreen(
  terminal: TerminalView,
  size: TermSize,
  onNotice: (text: string) => void,
  onDropped: (droppedBytes: number) => void,
): { host: React.RefObject<HTMLElement | null>; view: ScreenView | undefined } {
  const host = useRef<HTMLElement>(null);
  const initialSize = useRef(size);
  const callbacks = useRef({ onNotice, onDropped });
  callbacks.current = { onNotice, onDropped };
  const [view, setView] = useState<ScreenView>();
  const instanceId = terminal.instance.instanceId;
  const pty = terminal.pty;
  useEffect(() => {
    const container = host.current;
    if (!container) return;
    const term = new Terminal({
      rows: initialSize.current.rows,
      cols: initialSize.current.cols,
      disableStdin: !pty,
      fontFamily: codeFont(),
    });
    term.open(container);
    const next = followScreen(instanceId, pty, {
      write: (bytes) => term.write(bytes),
      listen: (onChunk) => listen<TerminalChunk>(EVENT_TERMINAL_OUTPUT, (event) => onChunk(event.payload)),
      output: () => invoke<TerminalOutput>('terminal_output', { instanceId }),
      onData: (onData) => term.onData(onData),
      send: (data, close) => invoke<TerminalAnswer>('terminal_input', { instanceId, data, close }),
      resize: (next) => invoke<TerminalAnswer>('resize_terminal', { instanceId, size: next }),
      notice: (text) => callbacks.current.onNotice(text),
      fit: (next) => term.resize(next.cols, next.rows),
      onDropped: (bytes) => callbacks.current.onDropped(bytes),
    });
    setView(next);
    return () => {
      next.dispose();
      term.dispose();
    };
  }, [instanceId, pty]);
  useEffect(() => {
    view?.resize(size);
  }, [view, size]);
  return { host, view };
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
    <form onSubmit={submit} className="flex gap-2 text-sm">
      <input
        aria-label="标准输入"
        {...LITERAL}
        value={line}
        onChange={(e) => setLine(e.target.value)}
        className="flex-1 rounded-md border border-line bg-subtle px-2 py-1 font-mono"
      />
      <button type="submit" className={BUTTON}>
        发送一行
      </button>
      <button type="button" className={BUTTON} onClick={onClose}>
        关闭输入
      </button>
    </form>
  );
}
