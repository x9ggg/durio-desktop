export const EVENT_EDIT_HISTORY = 'durio-edit-history';

export type EditHistoryAction = 'undo' | 'redo';

export type EditHistoryDispatchResult = 'monaco' | 'dom' | 'none';

export type EditHistoryMonacoEditor = {
  hasTextFocus: () => boolean;
  trigger: (source: string | null | undefined, handlerId: string, payload: unknown) => void;
};

export type EditHistoryMonacoDiffEditor = {
  getModifiedEditor: () => EditHistoryMonacoEditor;
};

export type EditHistoryMonacoRegistry = {
  getEditors: () => readonly EditHistoryMonacoEditor[];
  getDiffEditors: () => readonly EditHistoryMonacoDiffEditor[];
};

export type EditHistoryElement = {
  readonly tagName?: string;
  readonly type?: string;
  readonly isContentEditable?: boolean;
  readonly readOnly?: boolean;
  readonly disabled?: boolean;
  closest?: (selector: string) => unknown;
};

export type EditHistoryEnv = {
  readonly monaco: EditHistoryMonacoRegistry;
  readonly activeElement: EditHistoryElement | null | undefined;
  readonly execCommand: (action: EditHistoryAction) => boolean;
};

export type EditHistoryListener = (onPayload: (payload: unknown) => void) => Promise<() => void>;

const NON_TEXT_INPUT_TYPES = new Set([
  'button',
  'checkbox',
  'color',
  'file',
  'hidden',
  'image',
  'radio',
  'range',
  'reset',
  'submit',
]);

const EXCLUDED_NATIVE_SELECTOR =
  '.xterm-helper-textarea, .monaco-editor .inputarea, .monaco-editor .native-edit-context';

export function isEditHistoryAction(value: unknown): value is EditHistoryAction {
  return value === 'undo' || value === 'redo';
}

export function parseEditHistoryAction(payload: unknown): EditHistoryAction | undefined {
  if (typeof payload !== 'object' || payload === null) return undefined;
  const action = (payload as { action?: unknown }).action;
  return isEditHistoryAction(action) ? action : undefined;
}

function isEditableInput(element: EditHistoryElement): boolean {
  return !element.type || !NON_TEXT_INPUT_TYPES.has(element.type.toLowerCase());
}

function isBlockedNativeElement(element: EditHistoryElement): boolean {
  if (element.disabled || element.readOnly) return true;
  return Boolean(element.closest?.(EXCLUDED_NATIVE_SELECTOR));
}

function isEditableTag(element: EditHistoryElement): boolean {
  const tag = element.tagName?.toUpperCase();
  if (tag === 'TEXTAREA') return true;
  return tag === 'INPUT' && isEditableInput(element);
}

function isEditableNativeElement(element: EditHistoryElement | null | undefined): boolean {
  if (!element || isBlockedNativeElement(element)) return false;
  return Boolean(element.isContentEditable) || isEditableTag(element);
}

function findFocusedMonacoEditor(registry: EditHistoryMonacoRegistry): EditHistoryMonacoEditor | undefined {
  const normal = registry.getEditors().find((editor) => editor.hasTextFocus());
  if (normal) return normal;
  return registry
    .getDiffEditors()
    .map((diff) => diff.getModifiedEditor())
    .find((editor) => editor.hasTextFocus());
}

/**
 * 原生 Edit 菜单 undo/redo 路由：
 * 1) 优先投递给当前具备文本焦点的普通 Monaco 或 Diff modified 编辑器；
 * 2) 否则若焦点在非 xterm/Monaco 隐藏输入节点的原生可编辑控件上，调用 `execCommand(action)`；
 * 3) 其余场景空操作，避免误触发隐藏文本框的浏览器撤销栈。
 */
export function dispatchEditHistoryAction(action: EditHistoryAction, env: EditHistoryEnv): EditHistoryDispatchResult {
  const monacoEditor = findFocusedMonacoEditor(env.monaco);
  if (monacoEditor) {
    monacoEditor.trigger('menu', action, null);
    return 'monaco';
  }
  if (isEditableNativeElement(env.activeElement)) {
    env.execCommand(action);
    return 'dom';
  }
  return 'none';
}

/** 订阅原生编辑历史事件，处理卸载竞态并忽略格式非法的载荷。 */
export function followEditHistoryMenu(subscribe: EditHistoryListener, env: EditHistoryEnv): () => void {
  let active = true;
  let unlisten: (() => void) | undefined;
  void subscribe((payload) => {
    if (!active) return;
    const action = parseEditHistoryAction(payload);
    if (action) dispatchEditHistoryAction(action, env);
  }).then(
    (stop) => {
      if (active) unlisten = stop;
      else stop();
    },
    () => {},
  );
  return () => {
    active = false;
    unlisten?.();
    unlisten = undefined;
  };
}
