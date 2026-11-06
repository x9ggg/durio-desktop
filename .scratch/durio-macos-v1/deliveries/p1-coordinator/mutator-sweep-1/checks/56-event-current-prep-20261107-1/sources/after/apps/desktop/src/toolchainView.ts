// 项目工具链面板的展示规则与读取顺序（票 54）。显示的登记、核对结果与候选全部来自宿主。
import type {
  CommandLineTools,
  ExecutionBasis,
  NotRegisteredReason,
  RegisterToolchain,
  ToolCandidate,
  ToolCheck,
  ToolKind,
  ToolProblem,
  ToolSource,
  ToolchainDiscovery,
  ToolchainView,
} from '@durio/protocol';
import { latestOnly, type Tone } from './runView.ts';
import { noticeView, type Notice } from './workspaceView.ts';

export const TOOL_NAME: Record<ToolKind, string> = { node: 'Node', npm: 'npm', pnpm: 'pnpm' };

/** 每种工具在项目里的用途。 */
export const PURPOSE: Record<ToolKind, string> = {
  node: '运行项目的 JavaScript／TypeScript 工具、测试与开发服务器',
  npm: '安装依赖、运行 package.json 里的脚本',
  pnpm: '安装依赖、运行 package.json 里的脚本',
};

/** 缺少某种工具时的安装指引；durio 不代装。 */
export const INSTALL_GUIDE: Record<ToolKind, string> = {
  node: '未找到 Node：请自行安装（nodejs.org 的 LTS 安装包，或 Homebrew 的 brew install node，或 nvm 等版本管理器），然后重新发现。',
  npm: '未找到 npm：它随 Node 一起安装；如果只缺 npm，请重新安装 Node，然后重新发现。',
  pnpm: '未找到 pnpm：如需使用，请自行安装（例如 npm install -g pnpm），然后重新发现。',
};

export const SOURCE_NAME: Record<ToolSource, string> = {
  loginPath: '登录 shell 的 PATH',
  homebrew: 'Homebrew',
  nvm: 'nvm',
  fnm: 'fnm',
  volta: 'Volta',
  mise: 'mise',
  asdf: 'asdf',
};

/** 工具为什么不能登记或不能使用；保留操作系统的原始错误。 */
export function problemText(problem: ToolProblem): string {
  switch (problem.kind) {
    case 'missing':
      return `文件不存在：可能已卸载或移动（${problem.detail}）。`;
    case 'notExecutable':
      return '不是可执行文件。';
    case 'unreadable':
      return `无法读取（${problem.detail}）。`;
    case 'unidentifiableVolume':
      return `所在的卷（${problem.fileSystem}）无法确认文件身份，之后不能核对它是否变化。`;
    case 'bundledRuntime':
      return `这是 durio 随包的 Node（${problem.root}），只供 durio 自身使用，不作为项目工具链。`;
    case 'broadResource':
      return `需要只读访问 ${problem.path}，范围过宽（根目录、用户主目录、临时目录或 durio 的数据），不能登记。`;
    default:
      return changeText(problem);
  }
}

type Change = Extract<ToolProblem, { kind: 'moved' | 'replaced' | 'modified' | 'resourceReplaced' }>;

/** 登记之后工具或其只读目录变了：都需要重新发现并确认。 */
function changeText(problem: Change): string {
  switch (problem.kind) {
    case 'moved':
      return `命令现在指向另一个文件 ${problem.nowAt}（例如升级后），需要重新发现并确认。`;
    case 'replaced':
      return '登记的文件已被另一个文件替换，需要重新发现并确认。';
    case 'modified':
      return '登记的文件内容已改变（大小或修改时间不同），需要重新发现并确认。';
    case 'resourceReplaced':
      return `只读目录 ${problem.path} 已被另一个目录替换，需要重新发现并确认。`;
  }
}

const CHANGED: ReadonlyArray<ToolProblem['kind']> = ['moved', 'replaced', 'modified', 'resourceReplaced'];

/**
 * 一个已登记工具此刻的核对结果。只核对了路径与身份，没有运行过工具：一致时也不说「可用」，
 * 能否运行由首次受限执行确认。
 */
export function describeCheck(check: ToolCheck): { tone: Tone; label: string; detail: string } {
  if (check.state === 'matches') {
    return {
      tone: 'ok',
      label: '与登记一致',
      detail: '路径与身份已核对；尚未在受限环境中运行，能否运行由首次项目命令确认。',
    };
  }
  const { problem } = check;
  const label = problem.kind === 'missing' ? '缺失' : CHANGED.includes(problem.kind) ? '已变化' : '不可用';
  return { tone: 'err', label, detail: problemText(problem) };
}

/** 整个工具链的一行状态，只按这次读回的核对结果判断。 */
export function toolchainSummary(view: ToolchainView): { tone: Tone; label: string; detail: string } {
  if (view.tools.length === 0) {
    return { tone: 'active', label: '尚未登记', detail: '发现并确认 Node 与包管理器后，项目命令才有工具链。' };
  }
  if (view.execution === null) {
    return {
      tone: 'err',
      label: '工具链不可用',
      detail: '有登记的工具缺失或已变化；项目命令不会使用它，请重新发现并确认。',
    };
  }
  return { tone: 'ok', label: '已登记', detail: '路径与身份与登记时一致；功能核对尚未执行。' };
}

/** 一个工具的事实：命令、实际文件、来源、只读目录与身份。 */
export function candidateFacts(candidate: ToolCandidate): Array<[string, string]> {
  return [
    ['命令', candidate.command],
    ['实际文件', candidate.realPath],
    ['来源', SOURCE_NAME[candidate.source]],
    ['只读目录', candidate.resources.map((r) => r.path).join('，')],
    ['身份', candidate.identity],
  ];
}

export function commandLineToolsText(clt: CommandLineTools): Notice {
  return clt.state === 'present'
    ? { tone: 'ok', text: `Command Line Tools：${clt.root}（git 与编译器使用其中的实际程序）` }
    : {
        tone: 'active',
        text: `未找到 Command Line Tools（${clt.root}）：需要 git 或编译器时请自行运行 xcode-select --install。`,
      };
}

/** 受限执行将使用的工具链依据（只读、可写、PATH、环境）。 */
export function executionFacts(basis: ExecutionBasis): Array<[string, string]> {
  return [
    ['PATH', basis.path.join(':')],
    ['只读执行', basis.readOnly.join('，')],
    ['另可写', basis.writable.length > 0 ? basis.writable.join('，') : '无'],
    ['平台服务', basis.machServices.join('，')],
    ['环境', basis.env.map(([name, value]) => `${name}=${value}`).join('，')],
  ];
}

export function reasonText(reason: NotRegisteredReason): string {
  switch (reason.kind) {
    case 'noNode':
      return '请选择一个 Node。';
    case 'noPackageManager':
      return '请至少选择一个包管理器（npm 或 pnpm）。';
    case 'duplicateKind':
      return `${TOOL_NAME[reason.tool]} 只能选一个。`;
    case 'changed':
      return `${reason.command} 在发现之后已变化，与确认时看到的不同；请重新发现并确认。`;
    case 'unusable':
      return `${reason.command} 现在不能登记：${problemText(reason.problem)}`;
    case 'store':
      return `核心库写入失败，登记保持原样（${reason.detail}）。`;
  }
}

/** 登录 shell 探测的一行说明。 */
export function loginPathText(discovery: ToolchainDiscovery): Notice {
  const probe = discovery.loginPath;
  if (probe.outcome === 'read') {
    return {
      tone: 'ok',
      text: `登录 shell ${probe.shell} 的 PATH 共 ${probe.entries.length} 项，另搜索了已知安装位置。`,
    };
  }
  const shell = probe.shell === '' ? '' : ` ${probe.shell}`;
  return { tone: 'err', text: `登录 shell${shell} 探测失败（${probe.detail}）；仍搜索了已知安装位置。` };
}

/** 所选候选（按命令路径），按发现时的顺序；同一种只保留一个由 `toggle` 保证。 */
export function chosen(discovery: ToolchainDiscovery | undefined, selection: string[]): ToolCandidate[] {
  return (discovery?.candidates ?? []).filter((c) => selection.includes(c.command));
}

/** 所选还缺什么；可以确认时为 undefined。 */
export function selectionProblem(picked: ToolCandidate[]): string | undefined {
  if (!picked.some((c) => c.kind === 'node')) return reasonText({ kind: 'noNode' });
  if (!picked.some((c) => c.kind !== 'node')) return reasonText({ kind: 'noPackageManager' });
  return undefined;
}

/** 工具链面板显示的内容；组件只按它渲染，空文本不占位。发现结果只在发现之后、登记成功之前出现。 */
export function toolchainPanel(state: ToolchainState) {
  return {
    discover: { label: state.busy ? '请稍候…' : '发现工具链', disabled: state.busy },
    notice: noticeView(state.notice),
    discovery: state.discovery && discoveryView(state.discovery, state.selection, state.busy),
  };
}

/** 一次发现：登录 shell 探测的说明，以及所选能否确认、还缺什么；宿主操作期间不能确认。 */
function discoveryView(discovery: ToolchainDiscovery, selection: string[], busy: boolean) {
  const missing = selectionProblem(chosen(discovery, selection));
  return {
    discovery,
    selection,
    probe: noticeView(loginPathText(discovery)),
    confirm: { disabled: busy || missing !== undefined, problem: missing ?? '' },
  };
}

export type ToolchainState = {
  /** 宿主读回的登记与核对；undefined 为尚未读到。 */
  view: ToolchainView | undefined;
  /** 最近一次发现；登记成功后清除。 */
  discovery?: ToolchainDiscovery;
  /** 所选候选的命令路径。 */
  selection: string[];
  busy: boolean;
  notice?: Notice;
};

export type ToolchainHost = {
  status: () => Promise<ToolchainView>;
  discover: () => Promise<ToolchainDiscovery>;
  register: (selection: ToolCandidate[]) => Promise<RegisterToolchain>;
};

/**
 * 工具链面板的读取、发现、选择与确认。登记与核对结果只来自宿主：读回的，或确认成功时宿主交回的；
 * 重叠时只采用最后发起的那次。所选不完整时不请求宿主。
 */
export function followToolchain(
  host: ToolchainHost,
  render: (state: ToolchainState) => void,
  onError: (error: unknown) => void,
) {
  let state: ToolchainState = { view: undefined, selection: [], busy: false };
  const update = (change: Partial<ToolchainState>) => {
    state = { ...state, ...change };
    render(state);
  };
  const show = latestOnly<ToolchainView>();
  const apply = (view: ToolchainView) => update({ view });
  const refresh = () => show(host.status, apply).catch(onError);
  /** 宿主操作期间不再接受其他操作；失败只给提示。 */
  const busy = async (act: () => Promise<void>, failure: string) => {
    if (state.busy) return;
    update({ busy: true, notice: undefined });
    try {
      await act();
      update({ busy: false });
    } catch (error) {
      update({ busy: false, notice: { tone: 'err', text: `${failure}：${String(error)}` } });
    }
  };
  const discover = () =>
    busy(async () => {
      const discovery = await host.discover();
      update({ discovery, selection: [] });
    }, '无法发现工具链');
  const toggle = (command: string) => {
    const candidate = state.discovery?.candidates.find((c) => c.command === command);
    if (!candidate) return;
    const sameKind = chosen(state.discovery, state.selection).filter((c) => c.kind === candidate.kind);
    const others = state.selection.filter((s) => !sameKind.some((c) => c.command === s));
    update({ selection: state.selection.includes(command) ? others : [...others, command] });
  };
  const register = () => {
    const picked = chosen(state.discovery, state.selection);
    const missing = selectionProblem(picked);
    if (missing) return Promise.resolve(update({ notice: { tone: 'err', text: missing } }));
    return busy(async () => {
      const outcome = await host.register(picked);
      if (outcome.outcome === 'registered') {
        await show(async () => outcome.toolchain, apply);
        update({ discovery: undefined, selection: [] });
      }
      const notice: Notice =
        outcome.outcome === 'registered'
          ? { tone: 'ok', text: '已登记所选工具链。' }
          : { tone: 'err', text: `没有登记：${reasonText(outcome.reason)}` };
      update({ notice });
    }, '无法登记工具链');
  };
  return { refresh, discover, toggle, register };
}

/** 工具链面板每次读到登记与核对结果时在 window 上发出的事件：Run 的派发条件依赖它，收到后重新读取。 */
export const TOOLCHAIN_CHECKED = 'durio:toolchain-checked';
