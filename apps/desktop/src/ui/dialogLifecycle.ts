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

export type DialogKeyDownEventLike = CancelEventLike & {
  key: string;
  defaultPrevented?: boolean;
  isComposing?: boolean;
  nativeEvent?: { isComposing?: boolean };
};

export function createDialogFocusState(): DialogFocusState {
  return { previousTrigger: null };
}

/** 读取当前文档内可聚焦的活动元素（供原生对话框捕获触发元素）。 */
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

/** 同步受控 `open` 状态到原生 `<dialog>`（`showModal()` / `close()`）并管理触发焦点归还；返回配套清理函数供 `useLayoutEffect` 严格模式重挂与卸载复用。 */
export function syncNativeDialog(
  dialog: NativeDialogLike | null,
  open: boolean,
  state: DialogFocusState,
  getActiveElement?: () => FocusableElementLike | null,
): () => void {
  if (!dialog) {
    if (!open) restoreDialogFocus(state);
    return () => {};
  }
  if (open) {
    if (!dialog.open) {
      state.previousTrigger = getActiveElement ? getActiveElement() : null;
      dialog.showModal();
    }
    return () => {
      if (dialog.open) dialog.close();
      restoreDialogFocus(state);
    };
  }
  if (dialog.open) dialog.close();
  restoreDialogFocus(state);
  return () => {};
}

/** 拦截原生 `<dialog>` 的 `Esc` 取消事件，由受控父组件关闭并按序归还焦点。 */
export function handleDialogCancel(event: CancelEventLike, onClose: () => void): void {
  event.preventDefault();
  onClose();
}

/** 拦截对话框内非输入法组合态下的 `Esc` 键，确保焦点位于输入框时仍按受控流程关闭并归还焦点。 */
export function handleDialogKeyDown(event: DialogKeyDownEventLike, onClose: () => void): boolean {
  if (event.key !== 'Escape' || event.defaultPrevented) return false;
  if (event.isComposing || event.nativeEvent?.isComposing) return false;
  handleDialogCancel(event, onClose);
  return true;
}
