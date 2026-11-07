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
import type { Tone } from './runView.ts';

export const RESTART_NOTE = '授权在此实例启动后扩大：它仍按启动时的边界运行，新授权待重启生效';

export type TerminalStatus = { tone: Tone; label: string; detail: string; note?: string };

/** 实例的真实状态：启动中、运行中（含已请求停止）与各种结局；停止请求与结局分开写，收束未确认另行说明。 */
export function terminalStatus(view: TerminalView): TerminalStatus {
  const instance = view.instance;
  const [tone, label, detail] = stateText(instance);
  const facts = [`实例 #${instance.seq}`, detail, endedStop(instance), unsettled(instance)].filter(Boolean);
  const note = instance.restartPending && instance.endedAt === null ? RESTART_NOTE : undefined;
  return { tone, label, detail: facts.join(' · '), ...(note && { note }) };
}

function stateText(instance: TerminalInstanceView): [Tone, string, string] {
  const state = instance.state;
  switch (state.state) {
    case 'starting':
      return ['active', '启动中', '已交给执行监督器，命令进程尚未启动'];
    case 'running':
      return instance.stopReason === null
        ? ['active', '运行中', `组长 ${instance.leader}`]
        : ['active', '正在停止', `组长 ${instance.leader} · 已请求停止（${instance.stopReason}），等待实际退出`];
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
    (collected ? '已收束，占用已释放' : `占用：${port}Workspace 写入归属（进程组收束确认后释放）`);
  const grant = owner.access.map((a) => `${JOB_ACTION[a.action]} ${a.path}（${sourceText(a.source)}）`).join('；');
  return {
    label: `后台作业 ${owner.jobId}`,
    detail: [`接管自 Run ${owner.sourceRunId}，不随它结束`, `独立授权：${grant || '默认范围'}`, held].join(' · '),
  };
}

const JOB_ACTION: Record<AccessAction, string> = {
  read: '只读＋执行',
  write: '读写',
  listen: '入站监听（仅此端口）',
  keep: '保留为后台作业',
};

/** 运行表单的请求：填了端口即开发服务器（1–65535 的整数），否则是普通终端；端口不合法时返回说明，不交给宿主。 */
export function startRequest(command: string, mode: TerminalMode, port: string): StartTerminal | string {
  const text = port.trim();
  if (text === '') return { command, mode, servicePort: null };
  const value = Number(text);
  if (!Number.isInteger(value) || value < 1 || value > 65535) return '端口须是 1–65535 的整数';
  return { command, mode, servicePort: value };
}

/**
 * 可用操作：输入只对仍在运行的实例；停止只发一次；重启要等旧实例的进程组确认收束（运行中的由宿主先停止）；
 * Run 的 Agent 启动的实例与后台作业不在这里重启（前者等于从 Run 接管，后者按作业自己的授权，票 66）；打开浏览器只对
 * 仍在运行、已就绪的开发服务器。
 */
export function terminalControls(view: TerminalView) {
  const instance = view.instance;
  const live = instance.endedAt === null;
  const stopping = instance.stopReason !== null;
  return {
    input: live,
    stop: live && !stopping,
    restart: instance.owner.kind === 'user' && (live ? !stopping : instance.collection?.state === 'collected'),
    /** 开发服务器仍在运行且就绪时，由宿主在外部浏览器打开它的实际地址。 */
    browser: live && view.service?.state.state === 'ready',
    /** Run 的服务仍在运行、尚未在收束时，可保留为 Background Job（票 66；来源 Run 是否仍在执行由宿主核对）。 */
    keep: live && !stopping && instance.owner.kind === 'run',
  };
}

/**
 * 一个实例的输出接续：重新打开视图时先读回宿主保留的段，再只接受更新的段；别的实例的段不接受。
 * 读回之前就到了的段先显示，读回只补上它之前的部分。
 */
export class OutputFeed {
  readonly instanceId: string;
  dropped = 0;
  private next = 0;
  private first: number | undefined;

  constructor(instanceId: string) {
    this.instanceId = instanceId;
  }

  replay(output: TerminalOutput): TerminalChunk[] {
    this.dropped = output.droppedBytes;
    const first = this.first;
    if (first === undefined) {
      this.next = (output.chunks.at(-1)?.index ?? -1) + 1;
      return output.chunks;
    }
    return output.chunks.filter((c) => c.index < first);
  }

  accept(chunk: TerminalChunk): boolean {
    if (chunk.instanceId !== this.instanceId || chunk.index < this.next) return false;
    this.first ??= chunk.index;
    this.next = chunk.index + 1;
    return true;
  }
}

const RED = '\u001b[31m';
const RESET = '\u001b[0m';

/** 交给 xterm 的字节：伪终端的字节流原样；经管道的输出换行补回车，stderr 用红色标出（两路不合并成一路）。 */
export function rendered(chunk: TerminalChunk): Uint8Array {
  const bytes = Uint8Array.from(atob(chunk.data), (c) => c.charCodeAt(0));
  if (chunk.stream === 'terminal') return bytes;
  const text = new TextDecoder().decode(bytes).replaceAll('\n', '\r\n');
  return new TextEncoder().encode(chunk.stream === 'stderr' ? `${RED}${text}${RESET}` : text);
}

/** 输入、尺寸或停止的答复：被拒绝时显示宿主给的原因。 */
export function answerNotice(answer: TerminalAnswer): string {
  return answer.kind === 'refused' ? answer.detail : '';
}

export type TerminalsState = { terminals: TerminalView[]; open: string | undefined; notice: string };

export type TerminalDeps = {
  list: () => Promise<TerminalView[]>;
  start: (request: StartTerminal) => Promise<TerminalView>;
  restart: (sessionId: string, size: TermSize | undefined) => Promise<TerminalView>;
  stop: (instanceId: string) => Promise<TerminalAnswer>;
  openService: (instanceId: string) => Promise<TerminalAnswer>;
  keep: (instanceId: string) => Promise<TerminalView>;
};

/** 终端面板的控制器：列表从宿主读回；打开／关闭视图只改显示。 */
export function followTerminals(
  deps: TerminalDeps,
  onState: (state: TerminalsState) => void,
  onError: (e: unknown) => void,
) {
  let state: TerminalsState = { terminals: [], open: undefined, notice: '' };
  const set = (next: Partial<TerminalsState>) => {
    state = { ...state, ...next };
    onState(state);
  };
  const refresh = async () => set({ terminals: await deps.list() });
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
    /** 运行表单：端口不合法时只显示说明，不交给宿主。 */
    submit: (command: string, mode: TerminalMode, port: string) => {
      const request = startRequest(command, mode, port);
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
};

/**
 * 一个实例的视图：先订阅之后的输出再读回宿主保留的输出（两者按段号接续），键入的内容交给这个实例；
 * 伪终端另可调整尺寸，管道方式按行发送或关闭输入。`dispose` 只是不再显示，不停止进程。
 */
export function followScreen(instanceId: string, pty: boolean, deps: ScreenDeps) {
  const feed = new OutputFeed(instanceId);
  const write = (chunk: TerminalChunk) => deps.write(rendered(chunk));
  const unlisten = deps.listen((chunk) => feed.accept(chunk) && write(chunk));
  // 订阅生效之后才读回：读回之后到达的段都不会漏掉，重复的由段号去掉。
  void unlisten.then(() => deps.output()).then((output) => feed.replay(output).forEach(write));
  const answered = (answer: Promise<TerminalAnswer>) =>
    void answer.then(
      (a) => deps.notice(answerNotice(a)),
      (e: unknown) => deps.notice(String(e)),
    );
  const send = (data: string, close: boolean) => answered(deps.send(data, close));
  const typed = deps.onData((data) => send(data, false));
  return {
    resize: (size: TermSize) => {
      deps.fit(size);
      if (pty) answered(deps.resize(size));
    },
    /** 管道方式才有：按行发送与关闭标准输入。伪终端的输入是键入本身。 */
    lines: pty ? undefined : { line: (line: string) => send(`${line}\n`, false), endInput: () => send('', true) },
    dispose: () => {
      typed.dispose();
      void unlisten.then((stop) => stop());
    },
  };
}
