// 模型服务设置面板的展示规则与读取／保存顺序（票 69）。显示的设置、凭证状态与选用结果全部来自宿主；
// 凭证只随保存交给宿主写入登录钥匙串，宿主不交回。
import type {
  ActiveModel,
  CredentialProblem,
  CredentialState,
  ModelSettings,
  ModelSettingsField,
  ModelSettingsView,
  ModelSource,
  NotSavedReason,
  SaveModelSettings,
} from '@durio/protocol';
import { latestOnly, type Tone } from './runView.ts';
import { noticeView, type Notice } from './workspaceView.ts';

type Line = { tone: Tone; label: string; detail: string };

export const FIELD_NAME: Record<ModelSettingsField, string> = {
  label: '服务名称',
  baseUrl: '地址',
  modelId: 'model ID',
  credentialName: '凭证引用名',
  credential: '凭证',
};

const PROBLEM_LABEL: Record<CredentialProblem['kind'], string> = {
  missing: '缺失',
  denied: '被拒绝',
  unavailable: '钥匙串不可用',
  failed: '读取失败',
  notText: '不是文本',
};

/** 钥匙串读写失败的说明；保留系统状态码。 */
function problemText(problem: CredentialProblem, name: string): string {
  switch (problem.kind) {
    case 'missing':
      return `登录钥匙串中没有「${name}」：在下面填写凭证并保存。`;
    case 'denied':
      return `访问「${name}」被拒绝（OSStatus ${problem.code}）：在系统对话框中允许 durio，或在「钥匙串访问」中调整该项的访问控制。`;
    case 'unavailable':
      return `登录钥匙串不可用（OSStatus ${problem.code}）：确认登录钥匙串存在且已解锁。`;
    case 'failed':
      return `访问「${name}」失败（OSStatus ${problem.code}）。`;
    case 'notText':
      return `「${name}」存着的内容不是文本，不能作为凭证。`;
  }
}

/** 命名凭证此刻在登录钥匙串中的状态。 */
export function credentialLine(state: CredentialState, name: string): Line {
  switch (state.state) {
    case 'notConfigured':
      return { tone: 'active', label: '未设置', detail: '保存设置后才有命名凭证。' };
    case 'available':
      return { tone: 'ok', label: '可用', detail: `登录钥匙串中有命名凭证「${name}」；值不显示。` };
    case 'problem':
      return { tone: 'err', label: PROBLEM_LABEL[state.problem.kind], detail: problemText(state.problem, name) };
  }
}

function sourceName(source: ModelSource): string {
  return source.kind === 'environment' ? '开发接缝' : `设置修订 ${source.revision ?? '（读取失败）'}`;
}

/** 本次启动实际选用的模型服务。 */
export function activeLine(active: ActiveModel): Line {
  switch (active.kind) {
    case 'notConfigured':
      return { tone: 'active', label: '未配置', detail: '本次启动没有模型服务；保存设置后重启 durio 生效。' };
    case 'unusable':
      return {
        tone: 'err',
        label: active.source.kind === 'environment' ? '开发接缝不可用' : `${sourceName(active.source)} 不可用`,
        detail: active.reason,
      };
    case 'ready': {
      const s = active.service;
      if (active.source.kind === 'environment') {
        const detail = `本次启动使用 DURIO_MODEL_* 环境变量：${s.label} · ${s.modelId}（凭证：${s.credentialSource}）`;
        return { tone: 'ok', label: '开发接缝', detail };
      }
      const detail = `${s.label} · ${s.modelId} · ${s.baseUrl}（凭证：${s.credentialSource}）`;
      return { tone: 'ok', label: sourceName(active.source), detail };
    }
  }
}

/** 已保存的修订与本次启动所用的不同时，说明它何时生效。 */
export function pendingText(view: ModelSettingsView): string | undefined {
  const saved = view.saved?.revision;
  if (saved === undefined) return undefined;
  const source = view.active.kind === 'notConfigured' ? undefined : view.active.source;
  if (source?.kind === 'environment') {
    return `本次启动使用开发接缝（DURIO_MODEL_* 环境变量）；设置修订 ${saved} 在不设置这些变量的启动中使用。`;
  }
  if (source?.revision === saved) return undefined;
  return `已保存设置修订 ${saved}，重启 durio 后生效。`;
}

/** 设置没有保存的原因。 */
export function notSavedText(reason: NotSavedReason): string {
  switch (reason.kind) {
    case 'invalid':
      return `${FIELD_NAME[reason.field]}：${reason.detail}`;
    case 'carriesCredential':
      return `${FIELD_NAME[reason.field]} 含有凭证值；凭证只能经命名引用保存在钥匙串中。`;
    case 'keychain':
      return `写入登录钥匙串失败：${PROBLEM_LABEL[reason.problem.kind]}${'code' in reason.problem ? `（OSStatus ${reason.problem.code}）` : ''}。`;
    case 'store':
      return `核心库写入失败（${reason.detail}），设置保持原样${reason.credentialWritten ? '；钥匙串中的凭证已写入' : ''}。`;
  }
}

/** 表单内容：设置与随保存写入钥匙串的凭证（只在本页，宿主不交回）。 */
export type Draft = ModelSettings & { credential: string };

export type ModelSettingsState = {
  /** 宿主读回的设置；undefined 为尚未读到。 */
  view: ModelSettingsView | undefined;
  draft: Draft;
  busy: boolean;
  notice?: Notice;
};

/** 模型服务面板显示的内容；组件只按它渲染。读到设置之前只有读取提示，没有当前设置与表单。 */
export function modelServicePanel(state: ModelSettingsState | undefined) {
  if (!state?.view) return { current: undefined, form: undefined };
  return {
    current: currentView(state.view),
    form: {
      draft: state.draft,
      keychainService: state.view.keychainService,
      save: { label: state.busy ? '请稍候…' : '保存设置', disabled: state.busy },
      notice: noticeView(state.notice),
    },
  };
}

/** 本次启动实际选用、已保存修订的命名凭证状态，以及修订何时生效。 */
function currentView(view: ModelSettingsView) {
  return {
    active: activeLine(view.active),
    saved: view.saved
      ? `已保存设置修订 ${view.saved.revision}（${new Date(view.saved.savedAt).toLocaleString('zh-CN')}）的命名凭证`
      : '已保存的设置',
    credential: credentialLine(view.credential, view.saved?.settings.credentialName ?? ''),
    pending: pendingText(view),
  };
}

export type ModelSettingsHost = {
  read: () => Promise<ModelSettingsView>;
  save: (settings: ModelSettings, credential: string | null) => Promise<SaveModelSettings>;
};

/** 从未保存时的表单：OpenDesign Responses 单路径。 */
const DEFAULT_DRAFT: Draft = {
  label: 'OpenDesign',
  baseUrl: '',
  modelId: '',
  credentialName: 'opendesign',
  credential: '',
};

function draftOf(view: ModelSettingsView): Draft {
  return view.saved ? { ...view.saved.settings, credential: '' } : DEFAULT_DRAFT;
}

/**
 * 模型服务设置面板的读取、编辑与保存。表单在第一次读到设置时、以及保存成功后按宿主交回的修订重置；
 * 凭证为空时不提交（保留钥匙串中已有的），保存成功后从表单清除。保存期间不接受第二次保存。
 */
export function followModelSettings(
  host: ModelSettingsHost,
  render: (state: ModelSettingsState) => void,
  onError: (error: unknown) => void,
) {
  let state: ModelSettingsState = { view: undefined, draft: DEFAULT_DRAFT, busy: false };
  const update = (change: Partial<ModelSettingsState>) => {
    state = { ...state, ...change };
    render(state);
  };
  const show = latestOnly<ModelSettingsView>();
  const refresh = () =>
    show(host.read, (view) => update(state.view ? { view } : { view, draft: draftOf(view) })).catch(onError);
  const edit = (field: keyof Draft, value: string) => update({ draft: { ...state.draft, [field]: value } });
  const save = async () => {
    if (state.busy) return;
    const { credential, ...settings } = state.draft;
    update({ busy: true, notice: undefined });
    try {
      const outcome = await host.save(settings, credential === '' ? null : credential);
      if (outcome.outcome === 'saved') {
        await show(
          async () => outcome.view,
          (view) => update({ view, draft: draftOf(view) }),
        );
        const revision = outcome.view.saved?.revision;
        update({ busy: false, notice: { tone: 'ok', text: `已保存设置修订 ${revision}，重启 durio 后生效。` } });
      } else {
        update({ busy: false, notice: { tone: 'err', text: `没有保存：${notSavedText(outcome.reason)}` } });
      }
    } catch (error) {
      update({ busy: false, notice: { tone: 'err', text: `无法保存模型服务设置：${String(error)}` } });
    }
  };
  return { refresh, edit, save };
}
