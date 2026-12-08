// 终端的展示与控制（票 64；开发服务器的服务状态与打开浏览器，票 65）：状态、可用操作、输出接续与界面控制器。全部来自宿主记录；界面不判断进程是否在运行，
// 输入、尺寸与停止都带上当前显示的实例身份，由宿主决定是否交给它。关闭视图只是不再显示，不停止进程。
import type {
  AccessAction,
  StartTerminal,
  TermSize,
  TerminalAnswer,
  TerminalChunk,
  TerminalInstanceView,
  TerminalMode,
  TerminalOutput,
  TerminalView,
  ServiceView,
} from '@durio/protocol';
import { sourceText } from './approvalView.ts';
import { userReleaseLine } from './recoveryReleaseView.ts';
import { latestOnly, type Tone } from './runView.ts';

export const RESTART_NOTE = '授权在此实例启动后扩大：它仍按启动时的边界运行，新授权待重启生效';

export type TerminalStatus = { tone: Tone; label: string; detail: string; note?: string };

/** 实例的真实状态：启动中、运行中（含已请求停止）与各种结局；停止请求与结局分开写，收束未确认另行说明。 */
export function terminalStatus(view: TerminalView): TerminalStatus {
  const instance = view.instance;
  const [tone, label, detail] = stateText(instance);
  const reattached =
    instance.owner.kind === 'job' && instance.owner.reattachedAt !== null && instance.endedAt === null
      ? '已重连（崩溃前保留）'
      : '';
  const facts = [`实例 #${instance.seq}`, reattached, detail, endedStop(instance), unsettled(instance)].filter(Boolean);
  const note = instance.restartPending && instance.endedAt === null ? RESTART_NOTE : undefined;
  return { tone, label, detail: facts.join(' · '), ...(note && { note }) };
}

function stateText(instance: TerminalInstanceView): [Tone, string, string] {
  const state = instance.state;
  switch (state.state) {
    case 'starting':
      return ['active', '启动中', '已交给执行监督器，命令进程尚未启动'];
    case 'running':
      if (instance.stopReason !== null) {
        return ['active', '正在停止', `组长 ${instance.leader} · 已请求停止（${instance.stopReason}），等待实际退出`];
      }
      return instance.suspendedAt !== null
        ? [
            'active',
            '进程组已挂起',
            `组长 ${instance.leader} · 进程组已挂起（保留既有资源与写锁，不承诺冻结脱离组后代；与 Agent 暂停不同）`,
          ]
        : ['active', '运行中', `组长 ${instance.leader}`];
    case 'exited':
      return exitText(state.exit);
    case 'startFailed':
      return ['err', '未启动', state.detail];
    case 'lost':
      return ['err', '结果未知', state.detail];
  }
}

type Exit = Extract<TerminalInstanceView['state'], { state: 'exited' }>['exit'];

function exitText(exit: Exit): [Tone, string, string] {
  if (exit === null) return ['err', '已退出', '收束到期时组长仍未退出，退出未确认'];
  if (exit.kind === 'signal') return ['err', '已退出', `被信号 ${exit.signal} 终止`];
  return [exit.code === 0 ? 'ok' : 'err', '已退出', `退出码 ${exit.code}`];
}

function endedStop(instance: TerminalInstanceView): string {
  return instance.endedAt !== null && instance.stopReason !== null ? `停止请求：${instance.stopReason}` : '';
}

function unsettled(instance: TerminalInstanceView): string {
  const released = userReleaseLine(instance.userRelease);
  if (released) return released;
  const collection = instance.collection;
  return collection?.state === 'pending' ? `进程组收束未确认（${collection.detail}）：仍占用这个终端，不能重启` : '';
}

export type ServiceStatus = { tone: Tone; label: string; detail: string };

/**
 * 开发服务器（票 65）的服务状态：启动中、就绪、未确认、已退出与失败分开，附端口例外与实际监听地址；
 * 普通终端为 undefined。状态由宿主核对得出，界面只呈现。
 */
export function serviceStatus(view: TerminalView): ServiceStatus | undefined {
  const service = view.service;
  if (!service) return undefined;
  const [tone, label, detail] = serviceText(service);
  return { tone, label, detail: `端口 ${service.port} · 本机监听例外：入站，仅此端口，${until(view)} · ${detail}` };
}

/** 监听例外到何时为止，以及由谁放行。 */
function until(view: TerminalView): string {
  const owner = view.instance.owner;
  switch (owner.kind) {
    case 'run':
      return `至 Run ${owner.runId} 结束 · 由 Run ${owner.runId} 的 Agent 启动，Run 结束且未被接管时随之收束`;
    case 'job':
      return `由后台作业 ${owner.jobId} 自己的授权放行，至作业停止`;
    case 'user':
      return '至本实例结束';
  }
}

function serviceText(service: ServiceView): [Tone, string, string] {
  const state = service.state;
  switch (state.state) {
    case 'starting':
      return ['active', '启动中', '尚未核对到本实例的监听与 HTTP 应答'];
    case 'ready':
      return ['ok', '就绪', `本实例监听 ${service.readyAddress} 并已应答 HTTP · ${state.url}`];
    case 'unconfirmed':
      return ['err', '未确认', state.detail];
    case 'exited':
      return ['err', '已退出', `曾在 ${service.readyAddress} 就绪，之后已退出`];
    case 'failed':
      return ['err', '失败', state.detail];
  }
}

export type JobStatus = { label: string; detail: string };

/**
 * 接管为 Background Job 的实例（票 66）：作业身份与来源 Run、作业自己的授权，以及它此刻的资源占用（端口与写入
 * 归属，进程组收束确认后才释放）。其他实例为 undefined。全部来自宿主记录。
 */
export function jobStatus(view: TerminalView): JobStatus | undefined {
  const owner = view.instance.owner;
  if (owner.kind !== 'job') return undefined;
  const collected = view.instance.collection?.state === 'collected';
  const port = view.service ? `端口 ${view.service.port}、` : '';
  const held =
    userReleaseLine(view.instance.userRelease) ??
    (collected
      ? '已收束，占用已释放'
      : owner.readOnlyVerified
        ? `${port ? `占用：${port.replace(/、$/, '')} · ` : ''}已核实只读（不占 Workspace 写入归属）`
        : `占用：${port}Workspace 写入归属（进程组收束确认后释放）`);
  const grant = owner.access.map((a) => `${JOB_ACTION[a.action]} ${a.path}（${sourceText(a.source)}）`).join('；');
  const origin =
    owner.sourceRunId !== null ? `接管自 Run ${owner.sourceRunId}，不随它结束` : '由用户受管终端转为独立后台作业';
  const parts = [origin, `独立授权：${grant || '默认范围'}`, held];
  if (owner.reattachedAt !== null) {
    parts.push('已重连（崩溃前保留）');
  } else if (owner.detachStage === 'armed' && view.instance.endedAt === null) {
    parts.push('崩溃脱离保护已就绪');
  }
  if (owner.grantExpiresAt !== null) {
    parts.push(`授权到期时间戳 ${owner.grantExpiresAt}`);
  }
  if (!owner.currentInstance) {
    parts.push('历史旧实例（禁止输入与控制）');
  }
  return {
    label: `后台作业 ${owner.jobId}`,
    detail: parts.join(' · '),
  };
}

const JOB_ACTION: Record<AccessAction, string> = {
  read: '只读＋执行',
  write: '读写',
  listen: '入站监听（仅此端口）',
  keep: '保留为后台作业',
};

/** 运行表单的请求：显式携带目标 `workspaceId`；填了端口即开发服务器（1–65535 的整数），否则是普通终端；不合法时返回说明，不交给宿主。 */
export function startRequest(
  workspaceId: string | undefined,
  command: string,
  mode: TerminalMode,
  port: string,
  readOnly = false,
): StartTerminal | string {
  const target = workspaceId?.trim() ?? '';
  if (target === '') return '没有可用的目标 Workspace，无法启动终端';
  const text = port.trim();
  if (text === '') {
    return readOnly
      ? { workspaceId: target, command, mode, servicePort: null, readOnly: true }
      : { workspaceId: target, command, mode, servicePort: null };
  }
  const value = Number(text);
  if (!Number.isInteger(value) || value < 1 || value > 65535) return '端口须是 1–65535 的整数';
  return readOnly
    ? { workspaceId: target, command, mode, servicePort: value, readOnly: true }
    : { workspaceId: target, command, mode, servicePort: value };
}

/**
 * 可用操作：输入只对仍在运行的实例；停止只发一次（即使所属 Workspace 已移除或已切换 Project，运行中实例仍可停止）；
 * 重启要等旧实例的进程组确认收束且所属 Workspace 未移除（运行中的由宿主先停止）；
 * Run 的 Agent 启动的实例与后台作业不在这里重启（前者等于从 Run 接管，后者走「按作业授权重启」，票 66、票 174）；
 * 挂起／继续仅对已报告组长、未请求停止的当前运行中进程组开放；打开浏览器只对仍在运行、已就绪的开发服务器。
 */
function canRestartUser(workspaceRemoved: boolean, instance: TerminalInstanceView): boolean {
  if (workspaceRemoved || instance.owner.kind !== 'user') return false;
  if (instance.endedAt === null) return instance.stopReason === null;
  return instance.collection?.state === 'collected';
}

function canRestartJob(workspaceRemoved: boolean, instance: TerminalInstanceView): boolean {
  if (workspaceRemoved || instance.endedAt === null) return false;
  if (instance.owner.kind !== 'job' || !instance.owner.currentInstance) return false;
  if (instance.userRelease?.applies) {
    return instance.state.state === 'lost' && instance.collection?.state === 'pending';
  }
  return instance.collection?.state === 'collected' || instance.state.state === 'startFailed';
}

export function terminalControls(view: TerminalView) {
  const instance = view.instance;
  const live = instance.endedAt === null;
  const stopping = instance.stopReason !== null;
  const runningWithLeader = live && !stopping && instance.state.state === 'running' && instance.leader !== null;
  return {
    input: live,
    stop: live && !stopping,
    restart: canRestartUser(view.workspaceRemoved, instance),
    /** 开发服务器仍在运行且就绪时，由宿主在外部浏览器打开它的实际地址。 */
    browser: live && view.service?.state.state === 'ready',
    /** Run 的服务仍在运行、尚未在收束时，可保留为 Background Job（票 66；来源 Run 是否仍在执行由宿主核对）。 */
    keep: live && !stopping && instance.owner.kind === 'run',
    /** 用户受管终端仍在运行且所属 Workspace 未移除时，可原地转为独立后台作业（票 174）。 */
    promote: !view.workspaceRemoved && live && !stopping && instance.owner.kind === 'user',
    /** 运行中且已报告组长的进程组可挂起（SIGSTOP，保资源与写锁，与 Agent 暂停不同，票 174）。 */
    suspend: runningWithLeader && instance.suspendedAt === null,
    /** 已挂起且未停止的进程组可继续（SIGCONT，票 174）。 */
    resume: runningWithLeader && instance.suspendedAt !== null,
    /** 独立后台作业的当前实例已确认收束且未手工解除时，可按持久化作业授权显式重启（票 174）。 */
    restartJob: canRestartJob(view.workspaceRemoved, instance),
  };
}

export type TerminalGroup = {
  workspaceId: string;
  label: string;
  removed: boolean;
  otherProject: boolean;
  badge: string;
  terminals: TerminalView[];
};

/**
 * 合并当前项目的终端与跨项目仍活跃的终端（票 147）：
 * 切换选定 Workspace 或 Project 绝不隐藏活跃终端及其停止入口；按 `sessionId` 去重。
 */
export function mergeProjectAndActiveTerminals(
  projectTerminals: TerminalView[],
  activeTerminals: TerminalView[],
): { terminals: TerminalView[]; otherProjectIds: ReadonlySet<string> } {
  const seen = new Set(projectTerminals.map((t) => t.sessionId));
  const otherProjectIds = new Set<string>();
  const terminals = [...projectTerminals];
  for (const terminal of activeTerminals) {
    if (!seen.has(terminal.sessionId)) {
      seen.add(terminal.sessionId);
      otherProjectIds.add(terminal.sessionId);
      terminals.push(terminal);
    }
  }
  return { terminals, otherProjectIds };
}

/**
 * 按 Workspace 分组展示终端与后台作业（票 147）：
 * - 当前项目内各 Workspace 各自成组（历史已移除的标「Workspace 已移除」）；
 * - 来自其他项目的活跃终端单独分组并标「其他项目 · 活跃终端」，保留可见性与停止入口。
 */
export function terminalGroups(
  terminals: TerminalView[],
  options?: {
    activeWorkspaceId?: string;
    otherProjectSessionIds?: ReadonlySet<string>;
  },
): TerminalGroup[] {
  const otherIds = options?.otherProjectSessionIds;
  const groups = new Map<string, TerminalGroup>();
  for (const terminal of terminals) {
    const otherProject = otherIds?.has(terminal.sessionId) ?? false;
    const key = `${otherProject ? 'other:' : 'project:'}${terminal.workspaceId}`;
    let group = groups.get(key);
    if (!group) {
      const removed = terminal.workspaceRemoved;
      const badge = [otherProject ? '其他项目 · 活跃终端' : '', removed ? 'Workspace 已移除' : '']
        .filter(Boolean)
        .join(' · ');
      group = {
        workspaceId: terminal.workspaceId,
        label: terminal.workspaceLabel || terminal.workspaceId,
        removed,
        otherProject,
        badge,
        terminals: [],
      };
      groups.set(key, group);
    }
    group.terminals.push(terminal);
  }
  const activeWs = options?.activeWorkspaceId;
  return [...groups.values()].sort((a, b) => {
    if (a.otherProject !== b.otherProject) return a.otherProject ? 1 : -1;
    if (a.removed !== b.removed) return a.removed ? 1 : -1;
    if (activeWs) {
      if (a.workspaceId === activeWs && b.workspaceId !== activeWs) return -1;
      if (b.workspaceId === activeWs && a.workspaceId !== activeWs) return 1;
    }
    return 0;
  });
}

/**
 * 一个实例的输出接续：重新打开视图时先读回宿主保留的段，再只接受更新的段；别的实例的段不接受。
 * 读回完成前先到达的实时段暂存于缓冲，待读回完成后按段号顺序拼接并去重，不把旧段追加到新段后面。
 */
export class OutputFeed {
  readonly instanceId: string;
  dropped = 0;
  private replayed = false;
  private pending: TerminalChunk[] = [];
  private next = 0;

  constructor(instanceId: string) {
    this.instanceId = instanceId;
  }

  replay(output: TerminalOutput): TerminalChunk[] {
    this.replayed = true;
    this.dropped = output.droppedBytes;
    const out: TerminalChunk[] = [];
    for (const chunk of output.chunks) {
      if (chunk.instanceId !== this.instanceId || chunk.index < this.next) continue;
      this.next = chunk.index + 1;
      out.push(chunk);
    }
    return this.drainPending(out);
  }

  /** 读回失败时切到实时模式，并按段号顺序冲出期间暂存的实时段，避免后续输出永远卡在缓冲。 */
  failReplay(): TerminalChunk[] {
    this.replayed = true;
    return this.drainPending([]);
  }

  accept(chunk: TerminalChunk): boolean {
    if (chunk.instanceId !== this.instanceId) return false;
    if (!this.replayed) {
      this.pending.push(chunk);
      return false;
    }
    if (chunk.index < this.next) return false;
    this.next = chunk.index + 1;
    return true;
  }

  private drainPending(out: TerminalChunk[]): TerminalChunk[] {
    const buffered = this.pending.splice(0).sort((a, b) => a.index - b.index);
    for (const chunk of buffered) {
      if (chunk.index < this.next) continue;
      this.next = chunk.index + 1;
      out.push(chunk);
    }
    return out;
  }
}

const RED = '\u001b[31m';
const RESET = '\u001b[0m';

/**
 * 为单个终端视图创建有状态的解码器：伪终端的字节流原样；管道模式按 stdout／stderr 各自持有独立的
 * `TextDecoder('utf-8')` 并启用 `{ stream: true }`，避免跨块拆分的 UTF-8／多字节字符乱码。
 */
export function createChunkRenderer(): (chunk: TerminalChunk) => Uint8Array {
  const decoders = {
    stdout: new TextDecoder('utf-8'),
    stderr: new TextDecoder('utf-8'),
  };
  const encoder = new TextEncoder();
  return (chunk: TerminalChunk): Uint8Array => {
    const bytes = Uint8Array.from(atob(chunk.data), (c) => c.charCodeAt(0));
    if (chunk.stream === 'terminal') return bytes;
    const text = decoders[chunk.stream].decode(bytes, { stream: true }).replaceAll('\n', '\r\n');
    if (text === '') return new Uint8Array(0);
    return encoder.encode(chunk.stream === 'stderr' ? `${RED}${text}${RESET}` : text);
  };
}

/** 交给 xterm 的单块字节：伪终端的字节流原样；经管道的输出换行补回车，stderr 用红色标出（两路不合并成一路）。 */
export function rendered(chunk: TerminalChunk): Uint8Array {
  const bytes = Uint8Array.from(atob(chunk.data), (c) => c.charCodeAt(0));
  if (chunk.stream === 'terminal') return bytes;
  const text = new TextDecoder('utf-8').decode(bytes).replaceAll('\n', '\r\n');
  return new TextEncoder().encode(chunk.stream === 'stderr' ? `${RED}${text}${RESET}` : text);
}

/** 较早的输出超出宿主保留上限被丢弃时的截断提示；未丢弃时为空。 */
export function droppedNotice(droppedBytes: number): string {
  return droppedBytes > 0 ? `较早的 ${droppedBytes} 字节输出已超出保留上限，未显示` : '';
}

/** 输入、尺寸或停止的答复：被拒绝或已尝试停止但请求未落盘时显示宿主给的原因。 */
export function answerNotice(answer: TerminalAnswer): string {
  return answer.kind === 'accepted' ? '' : answer.detail;
}

export type TerminalsState = {
  terminals: TerminalView[];
  otherProjectIds?: ReadonlySet<string>;
  open: string | undefined;
  notice: string;
};

export type TerminalDeps = {
  list: () => Promise<TerminalView[]>;
  /** 可选：读取跨项目仍在活跃的终端，切换 Project 时不丢失活跃终端可见性与停止入口（票 147）。 */
  listActive?: () => Promise<TerminalView[]>;
  start: (request: StartTerminal) => Promise<TerminalView>;
  restart: (sessionId: string, size: TermSize | undefined) => Promise<TerminalView>;
  stop: (instanceId: string) => Promise<TerminalAnswer>;
  openService: (instanceId: string) => Promise<TerminalAnswer>;
  keep: (instanceId: string) => Promise<TerminalView>;
  /** 可选：将用户受管终端原地转为独立后台作业（票 174）。 */
  promote?: (instanceId: string) => Promise<TerminalView>;
  /** 可选：挂起进程组（SIGSTOP，票 174）。 */
  suspend?: (instanceId: string) => Promise<TerminalAnswer>;
  /** 可选：继续已挂起进程组（SIGCONT，票 174）。 */
  resume?: (instanceId: string) => Promise<TerminalAnswer>;
  /** 可选：按独立作业授权重启已收束后台作业（票 174）。 */
  restartJob?: (jobId: string, size: TermSize | undefined) => Promise<TerminalView>;
};

/** 终端面板的控制器：列表从宿主读回；打开／关闭视图只改显示。 */
export function followTerminals(
  deps: TerminalDeps,
  onState: (state: TerminalsState) => void,
  onError: (e: unknown) => void,
) {
  let state: TerminalsState = { terminals: [], otherProjectIds: new Set(), open: undefined, notice: '' };
  const set = (next: Partial<TerminalsState>) => {
    state = { ...state, ...next };
    onState(state);
  };
  const readList = latestOnly<{ terminals: TerminalView[]; otherProjectIds: ReadonlySet<string> }>();
  let listSeq = 0;
  const fetchMerged = async () => {
    const [projectTerminals, activeTerminals] = await Promise.all([
      deps.list(),
      deps.listActive ? deps.listActive() : Promise.resolve([]),
    ]);
    return mergeProjectAndActiveTerminals(projectTerminals, activeTerminals);
  };
  const refresh = async () => {
    const mine = ++listSeq;
    try {
      await readList(fetchMerged, ({ terminals, otherProjectIds }) => set({ terminals, otherProjectIds }));
    } catch (e) {
      if (mine === listSeq) throw e;
    }
  };
  const guarded = (work: () => Promise<void>) => work().catch(onError);
  const start = (request: StartTerminal) =>
    guarded(async () => {
      const started = await deps.start(request);
      set({ open: started.sessionId, notice: '' });
      await refresh();
    });
  return {
    refresh: () => guarded(refresh),
    start,
    /** 运行表单：目标 Workspace 缺失或端口不合法时只显示说明，不交给宿主。 */
    submit: (workspaceId: string | undefined, command: string, mode: TerminalMode, port: string, readOnly = false) => {
      const request = startRequest(workspaceId, command, mode, port, readOnly);
      return typeof request === 'string' ? Promise.resolve(set({ notice: request })) : start(request);
    },
    restart: (sessionId: string, size: TermSize | undefined) =>
      guarded(async () => {
        await deps.restart(sessionId, size);
        set({ notice: '' });
        await refresh();
      }),
    stop: (instanceId: string) =>
      guarded(async () => {
        set({ notice: answerNotice(await deps.stop(instanceId)) });
        await refresh();
      }),
    openService: (instanceId: string) =>
      guarded(async () => set({ notice: answerNotice(await deps.openService(instanceId)) })),
    /** 保留为后台作业：宿主拒绝时显示原因（例如来源 Run 已结束），列表不变。 */
    keep: (instanceId: string) =>
      guarded(async () => {
        await deps.keep(instanceId);
        set({ notice: '' });
        await refresh();
      }),
    /** 用户受管终端原地转为独立后台作业（票 174）。 */
    promote: (instanceId: string) =>
      guarded(async () => {
        if (!deps.promote) return;
        await deps.promote(instanceId);
        set({ notice: '' });
        await refresh();
      }),
    /** 挂起进程组（SIGSTOP，票 174）。 */
    suspend: (instanceId: string) =>
      guarded(async () => {
        if (!deps.suspend) return;
        set({ notice: answerNotice(await deps.suspend(instanceId)) });
        await refresh();
      }),
    /** 继续已挂起进程组（SIGCONT，票 174）。 */
    resume: (instanceId: string) =>
      guarded(async () => {
        if (!deps.resume) return;
        set({ notice: answerNotice(await deps.resume(instanceId)) });
        await refresh();
      }),
    /** 按作业授权重启已收束后台作业（票 174）。 */
    restartJob: (jobId: string, size: TermSize | undefined) =>
      guarded(async () => {
        if (!deps.restartJob) return;
        const restarted = await deps.restartJob(jobId, size);
        set({ open: restarted.sessionId, notice: '' });
        await refresh();
      }),
    open: (sessionId: string) => set({ open: sessionId }),
    close: () => set({ open: undefined }),
    toggle: (sessionId: string) => set({ open: state.open === sessionId ? undefined : sessionId }),
    notice: (text: string) => set({ notice: text }),
  };
}

/** 一行的说明：运行方式与视图按钮。 */
export function rowLabels(view: TerminalView, open: boolean) {
  return { mode: view.pty ? '伪终端' : '管道', view: open ? '关闭视图' : '打开视图' };
}

/** 此刻打开视图的那个终端（已不在列表里时为 undefined）。 */
export function shownTerminal(state: TerminalsState): TerminalView | undefined {
  return state.terminals.find((t) => t.sessionId === state.open);
}

export function screenCaption(view: TerminalView): string {
  const output = view.pty ? '伪终端字节流' : 'stdout 与 stderr（红色）分开';
  return `实例 ${view.instance.instanceId} · ${output}`;
}

export type TerminalSidebarIndicator = 'running' | 'suspended' | 'failed' | 'ok';

export type TerminalSidebarRow = {
  readonly indicator: TerminalSidebarIndicator;
  readonly indicatorLabel: string;
  readonly isJob: boolean;
  readonly otherProject: boolean;
  readonly meta: string;
  readonly metaFailed: boolean;
};

function runningSidebarIndicator(instance: TerminalInstanceView): {
  indicator: TerminalSidebarIndicator;
  label: string;
} {
  if (instance.stopReason !== null) return { indicator: 'running', label: '正在停止' };
  if (instance.suspendedAt !== null) return { indicator: 'suspended', label: '已挂起' };
  return { indicator: 'running', label: '运行中' };
}

function sidebarIndicator(instance: TerminalInstanceView): { indicator: TerminalSidebarIndicator; label: string } {
  const state = instance.state;
  if (state.state === 'starting') return { indicator: 'running', label: '运行中' };
  if (state.state === 'running') return runningSidebarIndicator(instance);
  if (state.state === 'exited' && state.exit?.kind === 'code' && state.exit.code === 0) {
    return { indicator: 'ok', label: '已退出' };
  }
  return { indicator: 'failed', label: '异常退出' };
}

function exitedSidebarMeta(exit: Exit): { meta: string; metaFailed: boolean } {
  if (exit === null) return { meta: '未确认', metaFailed: true };
  if (exit.kind === 'signal') return { meta: `sig ${exit.signal}`, metaFailed: true };
  return { meta: `exit ${exit.code}`, metaFailed: exit.code !== 0 };
}

function hasServiceIssue(service: ServiceView | null): boolean {
  return service?.state.state === 'unconfirmed' || service?.state.state === 'failed';
}

function sidebarMeta(view: TerminalView): { meta: string; metaFailed: boolean } {
  if (view.service) {
    return { meta: `:${view.service.port}`, metaFailed: hasServiceIssue(view.service) };
  }
  const { instance } = view;
  switch (instance.state.state) {
    case 'running':
      return instance.suspendedAt !== null ? { meta: '已挂起', metaFailed: false } : { meta: '', metaFailed: false };
    case 'exited':
      return exitedSidebarMeta(instance.state.exit);
    case 'startFailed':
    case 'lost':
      return { meta: '异常', metaFailed: true };
    default:
      return { meta: '', metaFailed: false };
  }
}

/** 左侧终端抽屉单行会话投影：状态指示、后台作业/跨项目标签与右对齐等宽短元数据（:端口 或 exit N）。 */
export function terminalSidebarRow(view: TerminalView, options?: { otherProject?: boolean }): TerminalSidebarRow {
  const { indicator, label: indicatorLabel } = sidebarIndicator(view.instance);
  const { meta, metaFailed } = sidebarMeta(view);
  return {
    indicator,
    indicatorLabel,
    isJob: view.instance.owner.kind === 'job',
    otherProject: Boolean(options?.otherProject),
    meta,
    metaFailed,
  };
}

function isLiveAttention(instance: TerminalInstanceView): boolean {
  return instance.endedAt === null && (instance.restartPending || instance.suspendedAt !== null);
}

/** 右栏作业/服务详情条是否默认展开：存在授权待重启提示、进程挂起、启动/结果异常、收束未确认或服务异常时自动展开。 */
export function shouldExpandTerminalDetails(view: TerminalView): boolean {
  const { instance, service } = view;
  if (isLiveAttention(instance) || hasServiceIssue(service)) return true;
  if (instance.collection?.state === 'pending') return true;
  return instance.state.state === 'startFailed' || instance.state.state === 'lost';
}

/** 运行期详情条展开状态转移：自动展开条件发生 false -> true 跃迁时强制展开，其余情况保留用户当前展开/收起选择。 */
export function nextTerminalDetailsOpen(
  currentOpen: boolean,
  prevAutoExpand: boolean,
  nextAutoExpand: boolean,
): boolean {
  return !prevAutoExpand && nextAutoExpand ? true : currentOpen;
}

/** 终端视图接到的宿主与 xterm 接口（组件只负责创建 xterm 并交出这些）。 */
export type ScreenDeps = {
  write: (bytes: Uint8Array) => void;
  listen: (onChunk: (chunk: TerminalChunk) => void) => Promise<() => void>;
  output: () => Promise<TerminalOutput>;
  onData: (onData: (data: string) => void) => { dispose: () => void };
  send: (data: string, close: boolean) => Promise<TerminalAnswer>;
  resize: (size: TermSize) => Promise<TerminalAnswer>;
  notice: (text: string) => void;
  /** 调整 xterm 自身的行列。 */
  fit: (size: TermSize) => void;
  /** 读回历史输出时，报告宿主已截断丢弃的字节数。 */
  onDropped?: (droppedBytes: number) => void;
};

/**
 * 一个实例的视图：先订阅之后的输出（读回完成前先暂存）再读回宿主保留的输出（两者按段号顺序接续），
 * 键入的内容交给这个实例；伪终端另可调整尺寸，管道方式按行发送或关闭输入。`dispose` 只是不再显示，不停止进程。
 */
export function followScreen(instanceId: string, pty: boolean, deps: ScreenDeps) {
  const feed = new OutputFeed(instanceId);
  const render = createChunkRenderer();
  let disposed = false;
  let stopListening: (() => void) | undefined;
  const write = (chunk: TerminalChunk) => {
    if (disposed) return;
    const bytes = render(chunk);
    if (bytes.length > 0) deps.write(bytes);
  };
  const listening = deps
    .listen((chunk) => {
      if (!disposed && feed.accept(chunk)) write(chunk);
    })
    .then(
      (stop) => {
        if (disposed) {
          stop();
          return false;
        }
        stopListening = stop;
        return true;
      },
      (e: unknown) => {
        if (!disposed) deps.notice(String(e));
        return false;
      },
    );
  // 订阅生效之后才读回：读回前到达的段暂存在 OutputFeed，待读回完成后按段号顺序输出并去重。
  void listening.then((ready) => {
    if (!ready || disposed) return;
    return deps.output().then(
      (output) => {
        if (disposed) return;
        feed.replay(output).forEach(write);
        deps.onDropped?.(output.droppedBytes);
      },
      (e: unknown) => {
        if (disposed) return;
        feed.failReplay().forEach(write);
        deps.notice(String(e));
      },
    );
  });
  const answered = (answer: Promise<TerminalAnswer>) =>
    void answer.then(
      (a) => {
        if (!disposed) deps.notice(answerNotice(a));
      },
      (e: unknown) => {
        if (!disposed) deps.notice(String(e));
      },
    );
  const send = (data: string, close: boolean) => {
    if (!disposed) answered(deps.send(data, close));
  };
  const typed = deps.onData((data) => send(data, false));
  return {
    resize: (size: TermSize) => {
      if (disposed) return;
      deps.fit(size);
      if (pty) answered(deps.resize(size));
    },
    /** 管道方式才有：按行发送与关闭标准输入。伪终端的输入是键入本身。 */
    lines: pty ? undefined : { line: (line: string) => send(`${line}\n`, false), endInput: () => send('', true) },
    dispose: () => {
      if (disposed) return;
      disposed = true;
      typed.dispose();
      if (stopListening) {
        const stop = stopListening;
        stopListening = undefined;
        stop();
      }
    },
  };
}
