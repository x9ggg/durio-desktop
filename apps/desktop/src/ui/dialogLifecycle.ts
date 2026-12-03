export type FocusableElementLike = {
  isConnected?: boolean;
  focus: () => void;
};

export type NativeDialogLike = {
  readonly open: boolean;
  showModal: () => void;
  close: () => void;
};

export type DialogFocusState = {
  previousTrigger: FocusableElementLike | null;
};

export type CancelEventLike = {
  preventDefault: () => void;
};

export function createDialogFocusState(): DialogFocusState {
  return { previousTrigger: null };
}

/** 读取当前文档内可聚焦的活动元素（供原生与受控对话框共用同一触发点捕获判定）。 */
export function readActiveFocusableElement(doc?: { activeElement: unknown } | null): FocusableElementLike | null {
  const source = doc !== undefined ? doc : typeof document === 'undefined' ? null : document;
  const active = source?.activeElement;
  if (active && typeof (active as FocusableElementLike).focus === 'function') {
    return active as FocusableElementLike;
  }
  return null;
}

/** 关闭对话框后将焦点归还给打开前处于连接状态的触发元素，并清空引用。 */
export function restoreDialogFocus(state: DialogFocusState): boolean {
  const trigger = state.previousTrigger;
  state.previousTrigger = null;
  if (!trigger || trigger.isConnected === false) return false;
  trigger.focus();
  return true;
}

/** 同步受控非原生对话框（`role="dialog"`）的打开前焦点捕获与关闭后焦点归还。 */
export function syncControlledDialogFocus(
  wasOpen: boolean,
  open: boolean,
  state: DialogFocusState,
  getActiveElement: () => FocusableElementLike | null = readActiveFocusableElement,
): boolean {
  if (open && !wasOpen) {
    state.previousTrigger = getActiveElement();
    return true;
  }
  if (!open && wasOpen) {
    restoreDialogFocus(state);
    return false;
  }
  return wasOpen;
}

/** 同步受控 `open` 状态到原生 `<dialog>`（`showModal()` / `close()`）并管理触发焦点归还。 */
export function syncNativeDialog(
  dialog: NativeDialogLike | null,
  open: boolean,
  state: DialogFocusState,
  getActiveElement?: () => FocusableElementLike | null,
): void {
  if (!dialog) return;
  if (open) {
    if (!dialog.open) {
      state.previousTrigger = getActiveElement ? getActiveElement() : null;
      dialog.showModal();
    }
    return;
  }
  if (dialog.open) dialog.close();
  restoreDialogFocus(state);
}

/** 拦截原生 `<dialog>` 的 `Esc` 取消事件，由受控父组件关闭并按序归还焦点。 */
export function handleDialogCancel(event: CancelEventLike, onClose: () => void): void {
  event.preventDefault();
  onClose();
}
