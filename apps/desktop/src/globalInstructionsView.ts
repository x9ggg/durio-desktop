// 应用顶层全局「指令」面板视图模型与状态归约（票 155，纯函数）。
// 单源估算口径与宿主 `instructions::estimate_tokens` 一致：UTF-8 字节数 `Math.ceil(bytes / 4)`。
import type {
  GlobalInstructionsView,
  SaveGlobalInstructions,
  SaveGlobalInstructionsOutcome,
  SaveGlobalInstructionsRefusal,
} from '@durio/protocol';

export const INSTRUCTION_BYTE_LIMIT = 32 * 1024;

const UTF8 = new TextEncoder();

/** 计算字符串的 UTF-8 字节长度（与宿主 Rust `str::len()` 完全一致）。 */
export function utf8Bytes(text: string): number {
  return UTF8.encode(text).length;
}

/** 单源 `≈` token 估算公式：按 UTF-8 字节数 `ceil(bytes / 4)` 估算。 */
export function estimateTokensFromBytes(bytes: number): number {
  if (bytes <= 0) return 0;
  return Math.ceil(bytes / 4);
}

/** 格式化字节数与给定 `≈` token 估算（优先采用宿主单源估算结果）。 */
export function formatBytesAndKnownTokens(bytes: number, tokens: number, kind: 'preview' | 'injected'): string {
  const tag = kind === 'preview' ? '预览估算' : '实际注入估算';
  return `${bytes.toLocaleString('en-US')} 字节 · 约 ≈ ${tokens.toLocaleString('en-US')} tokens（${tag}）`;
}

/** 格式化字节数与 `≈` token 估算（区分预览估算与实际注入估算）。 */
export function formatBytesAndTokens(bytes: number, kind: 'preview' | 'injected'): string {
  return formatBytesAndKnownTokens(bytes, estimateTokensFromBytes(bytes), kind);
}

export type GlobalInstructionsNotice = {
  tone: 'ok' | 'err' | 'active';
  text: string;
};

export type GlobalInstructionsState = {
  loading: boolean;
  saving: boolean;
  loaded?: GlobalInstructionsView;
  draftContent: string;
  draftEnabled: boolean;
  loadError?: string;
  notice?: GlobalInstructionsNotice;
};

export type GlobalInstructionsAction =
  | { type: 'beginLoad'; background?: boolean }
  | { type: 'finishLoad'; view: GlobalInstructionsView; preserveDirty?: boolean }
  | { type: 'failLoad'; error: unknown }
  | { type: 'editContent'; content: string }
  | { type: 'toggleEnabled'; enabled: boolean }
  | { type: 'resetDraft' }
  | { type: 'beginSave' }
  | { type: 'finishSave'; outcome: SaveGlobalInstructionsOutcome }
  | { type: 'failSave'; error: unknown };

export function initialGlobalInstructionsState(): GlobalInstructionsState {
  return {
    loading: true,
    saving: false,
    draftContent: '',
    draftEnabled: true,
  };
}

export function describeSaveRefusal(reason: SaveGlobalInstructionsRefusal): string {
  switch (reason.kind) {
    case 'tooLarge':
      return `全局指令正文共 ${reason.bytes.toLocaleString('en-US')} 字节，超过 ${reason.maxBytes.toLocaleString('en-US')} 字节（32 KiB）上限，未保存。`;
    case 'containsKnownSecret':
      return reason.detail;
    case 'store':
      return reason.detail;
  }
}

export function reduceGlobalInstructions(
  state: GlobalInstructionsState,
  action: GlobalInstructionsAction,
): GlobalInstructionsState {
  switch (action.type) {
    case 'beginLoad':
      return action.background ? state : { ...state, loading: true, loadError: undefined };
    case 'finishLoad': {
      const keepDirty =
        Boolean(action.preserveDirty) &&
        state.loaded !== undefined &&
        (state.draftContent !== state.loaded.content || state.draftEnabled !== state.loaded.enabled);
      return {
        ...state,
        loading: false,
        loaded: action.view,
        draftContent: keepDirty ? state.draftContent : action.view.content,
        draftEnabled: keepDirty ? state.draftEnabled : action.view.enabled,
        loadError: undefined,
      };
    }
    case 'failLoad':
      return {
        ...state,
        loading: false,
        loadError: `无法读取全局指令：${String(action.error)}`,
      };
    case 'editContent':
      return {
        ...state,
        draftContent: action.content,
        notice: undefined,
      };
    case 'toggleEnabled':
      return {
        ...state,
        draftEnabled: action.enabled,
        notice: undefined,
      };
    case 'resetDraft':
      if (!state.loaded) return state;
      return {
        ...state,
        draftContent: state.loaded.content,
        draftEnabled: state.loaded.enabled,
        notice: undefined,
      };
    case 'beginSave':
      return { ...state, saving: true, notice: undefined };
    case 'finishSave':
      if (action.outcome.outcome === 'saved') {
        const view = action.outcome.view;
        return {
          ...state,
          saving: false,
          loaded: view,
          draftContent: view.content,
          draftEnabled: view.enabled,
          notice: {
            tone: 'ok',
            text: view.enabled
              ? view.content.trim().length > 0
                ? '全局指令已保存，将在之后的所有新 Turn 中优先于工作目录根说明文件注入。'
                : '全局指令已清空，不会注入空块。'
              : '全局指令已保存（当前处于停用状态，不会注入新 Turn）。',
          },
        };
      }
      return {
        ...state,
        saving: false,
        notice: {
          tone: 'err',
          text: describeSaveRefusal(action.outcome.reason),
        },
      };
    case 'failSave':
      return {
        ...state,
        saving: false,
        notice: {
          tone: 'err',
          text: `保存全局指令失败：${String(action.error)}`,
        },
      };
  }
}

export type GlobalInstructionsProjection = {
  ready: boolean;
  dirty: boolean;
  overLimit: boolean;
  canSave: boolean;
  draftBytes: number;
  maxBytes: number;
  draftTokens: number;
  budgetLine: string;
  statusLine: string;
  secretWarning?: string;
  updatedAtText?: string;
};

export function projectGlobalInstructions(state: GlobalInstructionsState): GlobalInstructionsProjection {
  const maxBytes = state.loaded?.maxBytes ?? INSTRUCTION_BYTE_LIMIT;
  const draftBytes = utf8Bytes(state.draftContent);
  const draftTokens = estimateTokensFromBytes(draftBytes);
  const overLimit = draftBytes > maxBytes;
  const dirty = state.loaded
    ? state.draftContent !== state.loaded.content || state.draftEnabled !== state.loaded.enabled
    : false;
  const hasSavedContent = (state.loaded?.content.trim().length ?? 0) > 0;
  const secretWarning = state.loaded?.containsKnownSecret
    ? (state.loaded.secretWarning ??
      '已保存的全局指令命中当前已知秘密：发送新 Turn 时将拒绝注入并记为缺失，完整备份也会被拒绝；请修改或清空全局指令。')
    : undefined;

  let statusLine: string;
  if (!state.loaded) {
    statusLine = state.loading ? '正在读取全局指令…' : '尚未加载全局指令。';
  } else if (secretWarning) {
    statusLine = '已保存的全局指令命中当前已知秘密：新 Turn 不会注入，请修改或清空后保存。';
  } else if (!state.loaded.enabled) {
    statusLine = '已停用：不会注入任何项目的新 Turn。';
  } else if (!hasSavedContent) {
    statusLine = '已启用但正文为空：不会注入空块。';
  } else {
    statusLine = '已启用：跨所有项目生效，严格先于目标工作目录根说明文件注入（不受工作目录说明文件总开关关闭影响）。';
  }

  return {
    ready: state.loaded !== undefined,
    dirty,
    overLimit,
    canSave: state.loaded !== undefined && !state.saving && !overLimit && dirty,
    draftBytes,
    maxBytes,
    draftTokens,
    budgetLine: `${draftBytes.toLocaleString('en-US')} / ${maxBytes.toLocaleString('en-US')} 字节 · 约 ≈ ${draftTokens.toLocaleString('en-US')} tokens（预览估算）`,
    statusLine,
    secretWarning,
    updatedAtText:
      state.loaded?.updatedAt != null ? new Date(state.loaded.updatedAt).toLocaleString('zh-CN') : undefined,
  };
}

export function buildSaveGlobalInstructionsRequest(state: GlobalInstructionsState): SaveGlobalInstructions {
  return {
    content: state.draftContent,
    enabled: state.draftEnabled,
  };
}
