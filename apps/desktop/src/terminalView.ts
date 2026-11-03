// 终端的展示与控制（票 64）：状态、可用操作、输出接续与界面控制器。全部来自宿主记录；界面不判断进程是否在运行，
// 输入、尺寸与停止都带上当前显示的实例身份，由宿主决定是否交给它。关闭视图只是不再显示，不停止进程。
import type {
  StartTerminal,
  TermSize,
  TerminalAnswer,
  TerminalChunk,
  TerminalInstanceView,
  TerminalOutput,
  TerminalView,
} from '@durio/protocol';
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
  const collection = instance.collection;
  return collection?.state === 'pending' ? `进程组收束未确认（${collection.detail}）：仍占用这个终端，不能重启` : '';
}

/** 可用操作：输入只对仍在运行的实例；停止只发一次；重启要等旧实例的进程组确认收束（运行中的由宿主先停止）。 */
export function terminalControls(view: TerminalView) {
  const instance = view.instance;
  const live = instance.endedAt === null;
  const stopping = instance.stopReason !== null;
  return {
    input: live,
    stop: live && !stopping,
    restart: live ? !stopping : instance.collection?.state === 'collected',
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
  return {
    refresh: () => guarded(refresh),
    start: (request: StartTerminal) =>
      guarded(async () => {
        const started = await deps.start(request);
        set({ open: started.sessionId, notice: '' });
        await refresh();
      }),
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
    open: (sessionId: string) => set({ open: sessionId }),
    close: () => set({ open: undefined }),
    notice: (text: string) => set({ notice: text }),
  };
}
