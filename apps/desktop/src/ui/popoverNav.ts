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
  hadFocusInside: boolean;
};

export type ContainsNodeLike<TNode = unknown> = {
  contains: (node: TNode) => boolean;
};

export type PopoverFocusContext<TNode = unknown> = {
  activeElement?: TNode | null;
  body?: TNode | null;
  documentElement?: TNode | null;
  popoverElement?: ContainsNodeLike<TNode> | null;
};

export function createPopoverFocusState(): PopoverFocusState {
  return { previousTrigger: null, closeReason: 'programmatic', hadFocusInside: false };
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
  state.hadFocusInside = false;
}

export function markPopoverCloseReason(state: PopoverFocusState, reason: PopoverCloseReason): void {
  state.closeReason = reason;
}

export function recordPopoverFocusIn(state: PopoverFocusState): void {
  state.hadFocusInside = true;
}

export function recordPopoverFocusOut<TNode>(
  state: PopoverFocusState,
  relatedTarget: TNode | null | undefined,
  popover: ContainsNodeLike<TNode> | null,
): void {
  if (!relatedTarget) return;
  if (popover?.contains(relatedTarget)) return;
  state.hadFocusInside = false;
}

export function isActiveFocusOutsidePopover<TNode>(context: PopoverFocusContext<TNode>): boolean {
  const active = context.activeElement;
  if (!active) return false;
  if (active === context.body || active === context.documentElement) return false;
  if (context.popoverElement?.contains(active)) return false;
  return true;
}

export function shouldRestorePopoverFocus<TNode>(
  reason: PopoverCloseReason,
  hadFocusInside: boolean,
  context: PopoverFocusContext<TNode> = {},
): boolean {
  if (reason === 'outside') return false;
  if (reason === 'escape') return true;
  if (!hadFocusInside) return false;
  return !isActiveFocusOutsidePopover(context);
}

export function restorePopoverFocus<TNode>(
  state: PopoverFocusState,
  context: PopoverFocusContext<TNode> = {},
): boolean {
  const allow = shouldRestorePopoverFocus(state.closeReason, state.hadFocusInside, context);
  state.closeReason = 'programmatic';
  state.hadFocusInside = false;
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
