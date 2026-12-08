import {
  handleDialogKeyDown,
  readActiveFocusableElement,
  restoreDialogFocus,
  type DialogKeyDownEventLike,
  type FocusableElementLike,
} from './dialogLifecycle.ts';

export type MenuNavItem = {
  readonly kind?: 'item' | 'separator';
  readonly disabled?: boolean;
};

export type PopoverCloseReason = 'escape' | 'outside' | 'programmatic';

export type PopoverFocusState = {
  previousTrigger: FocusableElementLike | null;
  closeReason: PopoverCloseReason;
};

export type ContainsNodeLike<TNode = unknown> = {
  contains: (node: TNode) => boolean;
};

export function createPopoverFocusState(): PopoverFocusState {
  return { previousTrigger: null, closeReason: 'programmatic' };
}

function isNavigableItem(item: MenuNavItem | undefined): boolean {
  return Boolean(item) && item?.kind !== 'separator' && !item?.disabled;
}

function findMenuItemFrom(items: readonly MenuNavItem[], start: number, step: 1 | -1): number {
  const len = items.length;
  for (let offset = 0; offset < len; offset += 1) {
    const idx = (start + offset * step + len) % len;
    if (isNavigableItem(items[idx])) return idx;
  }
  return -1;
}

export function nextMenuIndex(items: readonly MenuNavItem[], currentIndex: number, key: string): number {
  const len = items.length;
  if (len === 0) return -1;
  if (key === 'Home') return findMenuItemFrom(items, 0, 1);
  if (key === 'End') return findMenuItemFrom(items, len - 1, -1);
  if (key === 'ArrowDown') {
    const start = currentIndex < 0 ? 0 : (currentIndex + 1) % len;
    return findMenuItemFrom(items, start, 1);
  }
  if (key === 'ArrowUp') {
    const start = currentIndex < 0 ? len - 1 : (currentIndex - 1 + len) % len;
    return findMenuItemFrom(items, start, -1);
  }
  return -1;
}

export function capturePopoverTrigger(
  state: PopoverFocusState,
  anchor?: FocusableElementLike | null,
  getActiveElement: () => FocusableElementLike | null = () => readActiveFocusableElement(),
): void {
  state.previousTrigger = anchor ?? getActiveElement();
  state.closeReason = 'programmatic';
}

export function markPopoverCloseReason(state: PopoverFocusState, reason: PopoverCloseReason): void {
  state.closeReason = reason;
}

export function shouldRestorePopoverFocus(reason: PopoverCloseReason, focusInsidePopover: boolean): boolean {
  if (reason === 'outside') return false;
  return reason === 'escape' || focusInsidePopover;
}

export function restorePopoverFocus(state: PopoverFocusState, focusInsidePopover = true): boolean {
  const allow = shouldRestorePopoverFocus(state.closeReason, focusInsidePopover);
  state.closeReason = 'programmatic';
  if (!allow) {
    state.previousTrigger = null;
    return false;
  }
  return restoreDialogFocus(state);
}

export function handlePopoverKeyDown(event: DialogKeyDownEventLike, onClose: () => void): boolean {
  return handleDialogKeyDown(event, onClose);
}

export function isOutsidePopover<TNode>(
  target: TNode | null | undefined,
  popover: ContainsNodeLike<TNode> | null,
  anchor?: ContainsNodeLike<TNode> | null,
): boolean {
  if (!target) return false;
  if (popover?.contains(target)) return false;
  if (anchor?.contains(target)) return false;
  return true;
}
