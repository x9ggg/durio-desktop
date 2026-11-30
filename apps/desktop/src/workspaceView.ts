// 工作台「打开文件夹」的展示规则与读取顺序（票 49）。显示的事实全部来自宿主的结果。
import type {
  DirectoryProblem,
  DirectoryState,
  NotOpenedReason,
  OpenWorkspace,
  Project,
  WorkspaceView,
} from '@durio/protocol';
import { latestOnly, type Tone } from './runView.ts';

export type Notice = { tone: Tone; text: string };

/** 工作台显示的状态：宿主读回的当前 Workspace（undefined 为尚未读到）、最近一次打开的结果、是否正在打开。 */
export type WorkbenchState = { current: WorkspaceView | null | undefined; notice?: Notice; opening: boolean };

export function activeWorkbench(bench: { refresh: () => Promise<void>; receive: () => Promise<void> }) {
  let active = true;
  const run = (operation: () => Promise<void>) => (active ? operation() : Promise.resolve());
  function close() {
    active = false;
  }
  return { refresh: () => run(bench.refresh), receive: () => run(bench.receive), close };
}

export type WorkbenchHost = {
  current: () => Promise<WorkspaceView | null>;
  open: () => Promise<OpenWorkspace>;
  takeRequested?: () => Promise<OpenWorkspace | null>;
};

const BLOCKED = '历史仍可查看，新 Run 已阻止。';

/** 目录为什么不能使用；保留操作系统的原始错误。 */
export function problemText(problem: DirectoryProblem): string {
  switch (problem.kind) {
    case 'missing':
      return `目录不存在：可能已移动、删除，或所在卷未挂载（${problem.detail}）。`;
    case 'notADirectory':
      return '选中的不是文件夹，请选择它所在的文件夹。';
    case 'moved':
      return `登记的路径现在指向 ${problem.nowAt}，不再是原来的文件夹。`;
    case 'replaced':
      return '登记的路径上现在是另一个文件夹（原来的文件夹已移走或删除，或这里挂载的是另一个卷）；它不沿用这个 Workspace，重新打开会登记为新的 Workspace。';
    case 'unverified':
      return '这条记录来自较早的版本，登记时没有保存足以确认文件夹的身份，无法确认这里仍是原来的文件夹；重新打开会登记为新的 Workspace。';
    case 'osDenied':
      return `macOS 未允许 durio 访问此文件夹（${problem.detail}）。如果它在桌面、文稿、下载、iCloud 云盘或外接／网络卷上，可在「系统设置 › 隐私与安全性 › 文件与文件夹」中允许 durio，或重新选择该文件夹。`;
    case 'permissionDenied':
      return `没有读取此文件夹的文件权限（${problem.detail}）。`;
    case 'unreadable':
      return `无法读取此文件夹（${problem.detail}）。`;
  }
}

export function describeDirectory(state: DirectoryState): { tone: Tone; label: string; detail: string } {
  if (state.state === 'available') {
    return { tone: 'ok', label: '可用', detail: state.empty ? '空文件夹' : '文件夹非空' };
  }
  const label = state.problem.kind === 'osDenied' ? '权限不足' : '目录不可用';
  return { tone: 'err', label, detail: `${problemText(state.problem)}${BLOCKED}` };
}

const CHOOSE = '请选择具体的项目文件夹。';

/** 不带参数的原因的固定说明。 */
const FIXED_REASON: Record<
  Exclude<NotOpenedReason['kind'], 'directory' | 'unidentifiableVolume' | 'store' | 'panelFailed'>,
  string
> = {
  rootVolume: `根卷不能作为工作目录，${CHOOSE}`,
  homeDirectory: `用户主目录或它的上级不能作为工作目录，${CHOOSE}`,
  systemDirectory: `macOS 系统目录不能作为工作目录，${CHOOSE}`,
  controlData: `这里是（或包含）durio 的应用数据区或系统凭证库，不能作为工作目录，${CHOOSE}`,
  invalidPath: '路径无效：不是绝对路径，或不是有效的 UTF-8。',
  busy: '上一次打开文件夹还没有结束。',
};

/** 全部 10 种 `NotOpenedReason` 的唯一文案来源（工作台打开、添加工作目录、重新定位共用）。 */
export function notOpenedReasonText(reason: NotOpenedReason): string {
  switch (reason.kind) {
    case 'directory':
      return problemText(reason.problem);
    case 'unidentifiableVolume':
      return `这个卷（${reason.fileSystem}）无法可靠识别其中的文件夹，之后不能确认打开的仍是同一个文件夹。请把项目放在 APFS 或 Mac OS 扩展格式的卷上。`;
    case 'store':
      return `核心库写入失败，没有登记或切换（${reason.detail}）。`;
    case 'panelFailed':
      return `系统面板未能打开（${reason.detail}）。`;
    default:
      return FIXED_REASON[reason.kind];
  }
}

/** 一次打开的结果提示；取消没有提示。 */
export function openNotice(outcome: OpenWorkspace): Notice | undefined {
  switch (outcome.outcome) {
    case 'cancelled':
      return undefined;
    case 'opened': {
      const root = outcome.view.workspace.rootPath;
      const fallback = outcome.unarchived
        ? `已从归档恢复项目 ${outcome.project.name}`
        : outcome.reused
          ? `已切换到已登记的文件夹 ${root}`
          : `已打开并新登记 ${root}`;
      return { tone: 'ok', text: outcome.notice ?? fallback };
    }
    case 'notOpened': {
      const moved = outcome.resolved !== null && outcome.resolved !== outcome.selected;
      const where = [outcome.selected, moved && `实际位置 ${outcome.resolved}`].filter(Boolean);
      const prefix = where.length > 0 ? `没有打开 ${where.join('，')}：` : '没有打开：';
      return { tone: 'err', text: `${prefix}${notOpenedReasonText(outcome.reason)}` };
    }
  }
}

export type CurrentView =
  | { shown: false; message: string }
  | {
      shown: true;
      root: string;
      status: { tone: Tone; label: string; detail: string };
      facts: Array<[string, string]>;
    };

function folderName(rootPath: string): string {
  const trimmed = rootPath.replace(/\/+$/, '');
  const slash = trimmed.lastIndexOf('/');
  const base = slash >= 0 ? trimmed.slice(slash + 1) : trimmed;
  return base || rootPath;
}

/** 当前 Workspace 一栏显示的内容（票 143：只展示可读项目名、目录名与路径，不暴露内部 UUID）。 */
export function currentView(current: WorkspaceView | null | undefined, project?: Project | null): CurrentView {
  if (current === undefined) return { shown: false, message: '正在读取当前 Workspace…' };
  if (current === null) return { shown: false, message: '尚未打开文件夹。选择一个项目文件夹开始，空文件夹也可以。' };
  const { workspace } = current;
  const facts: Array<[string, string]> = [];
  if (project?.name.trim()) facts.push(['项目', project.name]);
  facts.push(['工作目录', folderName(workspace.rootPath)]);
  facts.push(['登记于', new Date(workspace.registeredAt).toLocaleString('zh-CN')]);
  return {
    shown: true,
    root: workspace.rootPath,
    status: describeDirectory(current.directory),
    facts,
  };
}

const NOTICE_COLOR: Record<Tone, string> = { ok: 'text-ok', err: 'text-err', active: 'text-active' };

/** 一行提示的文本与颜色；没有提示时为空文本（不占位）。 */
export function noticeView(notice: Notice | undefined): { text: string; className: string } {
  return { text: notice?.text ?? '', className: NOTICE_COLOR[notice?.tone ?? 'ok'] };
}

/** 工作台面板显示的内容；组件只按它渲染，空文本不占位。 */
export function workbenchPanel(
  state: WorkbenchState,
  error: string | undefined,
  project?: Project | null,
): {
  button: { label: string; disabled: boolean };
  notice: { text: string; className: string };
  error: string;
  current: CurrentView;
} {
  return {
    button: { label: state.opening ? '正在选择…' : '打开文件夹…', disabled: state.opening },
    notice: noticeView(state.notice),
    error: error ?? '',
    current: currentView(state.current, project),
  };
}

/**
 * 工作台的读取与打开。显示的当前 Workspace 只来自宿主：读回的结果，或打开成功时宿主交回的那一个；
 * 重叠时只采用最后发起的那次，打开之前发起、迟到的读取不会覆盖打开的结果。
 * 打开开始时清掉上一次的提示，取消不留提示，没有打开时只给原因、当前 Workspace 不变。
 */
export function followWorkbench(
  host: WorkbenchHost,
  render: (state: WorkbenchState) => void,
  onError: (error: unknown) => void,
): { refresh: () => Promise<void>; open: () => Promise<void>; receive: () => Promise<void> } {
  let state: WorkbenchState = { current: undefined, opening: false };
  const update = (change: Partial<WorkbenchState>) => {
    state = { ...state, ...change };
    render(state);
  };
  const show = latestOnly<WorkspaceView | null>();
  const apply = (current: WorkspaceView | null) => update({ current });
  const accept = async (outcome: OpenWorkspace) => {
    if (outcome.outcome === 'opened') await show(async () => outcome.view, apply);
    update({ notice: openNotice(outcome) });
  };
  let requested = false;
  const receive = async () => {
    const take = host.takeRequested;
    if (!take) return;
    requested = true;
    if (state.opening) return;
    update({ opening: true });
    try {
      while (requested) {
        requested = false;
        await drainOpenRequests(take, accept);
      }
    } catch (error) {
      onError(error);
    } finally {
      update({ opening: false });
    }
  };
  const refresh = async () => {
    await show(host.current, apply).catch(onError);
    await receive();
  };
  const open = async () => {
    if (state.opening) return;
    update({ opening: true, notice: undefined });
    try {
      await accept(await host.open());
    } catch (error) {
      update({ notice: { tone: 'err', text: `无法打开文件夹：${String(error)}` } });
    } finally {
      update({ opening: false });
    }
    if (requested) await receive();
  };
  return { refresh, open, receive };
}

async function drainOpenRequests(
  take: () => Promise<OpenWorkspace | null>,
  accept: (outcome: OpenWorkspace) => Promise<void>,
): Promise<void> {
  for (let outcome = await take(); outcome; outcome = await take()) await accept(outcome);
}
