import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';
import {
  capturePopoverTrigger,
  createPopoverFocusState,
  handlePopoverKeyDown,
  isOutsidePopover,
  markPopoverCloseReason,
  nextMenuIndex,
  recordPopoverFocusIn,
  recordPopoverFocusOut,
  restorePopoverFocus,
} from './popoverNav.ts';

export type PopoverProps = {
  open: boolean;
  onClose: () => void;
  label: string;
  anchorRef?: RefObject<HTMLElement | null>;
  role?: 'dialog' | 'menu' | 'listbox';
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  className?: string;
  children: ReactNode;
};

export function Popover({
  open,
  onClose,
  label,
  anchorRef,
  role = 'dialog',
  onKeyDown,
  className,
  children,
}: PopoverProps) {
  const popRef = useRef<HTMLDivElement>(null);
  const focusStateRef = useRef(createPopoverFocusState());

  useLayoutEffect(() => {
    if (!open) return;
    const popEl = popRef.current;
    const focusState = focusStateRef.current;
    capturePopoverTrigger(focusState, anchorRef?.current ?? null);

    const onFocusIn = () => recordPopoverFocusIn(focusState);
    const onFocusOut = (event: FocusEvent) => {
      const related = event.relatedTarget instanceof Node ? event.relatedTarget : null;
      recordPopoverFocusOut(focusState, related, popEl);
    };

    if (popEl) {
      const initialActive = typeof document !== 'undefined' ? document.activeElement : null;
      if (initialActive && popEl.contains(initialActive)) {
        recordPopoverFocusIn(focusState);
      }
      popEl.addEventListener('focusin', onFocusIn);
      popEl.addEventListener('focusout', onFocusOut);
    }

    return () => {
      if (popEl) {
        popEl.removeEventListener('focusin', onFocusIn);
        popEl.removeEventListener('focusout', onFocusOut);
      }
      const doc = typeof document !== 'undefined' ? document : null;
      restorePopoverFocus(focusState, {
        activeElement: doc?.activeElement ?? null,
        body: doc?.body ?? null,
        documentElement: doc?.documentElement ?? null,
        popoverElement: popEl,
      });
    };
  }, [open, anchorRef]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: MouseEvent) => {
      const target = event.target instanceof Node ? event.target : null;
      if (isOutsidePopover(target, popRef.current, anchorRef?.current ?? null)) {
        markPopoverCloseReason(focusStateRef.current, 'outside');
        onClose();
      }
    };
    const onDocKeyDown = (event: globalThis.KeyboardEvent) => {
      handlePopoverKeyDown(event, () => {
        markPopoverCloseReason(focusStateRef.current, 'escape');
        onClose();
      });
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onDocKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onDocKeyDown);
    };
  }, [open, onClose, anchorRef]);

  if (!open) return null;

  const cls = cx('du-pop', className);
  if (role === 'menu') {
    return (
      <div ref={popRef} className={cls} role="menu" aria-label={label} onKeyDown={onKeyDown}>
        {children}
      </div>
    );
  }
  if (role === 'listbox') {
    return (
      <div ref={popRef} className={cls} role="listbox" aria-label={label} onKeyDown={onKeyDown}>
        {children}
      </div>
    );
  }
  return (
    <div ref={popRef} className={cls} role="dialog" aria-label={label} onKeyDown={onKeyDown}>
      {children}
    </div>
  );
}

export type ActionMenuItem =
  | {
      kind?: 'item';
      id: string;
      label: string;
      icon?: IconName;
      meta?: string;
      selected?: boolean;
      disabled?: boolean;
      danger?: boolean;
      onSelect: () => void;
    }
  | {
      kind: 'separator';
      id: string;
    };

export type ActionMenuProps = {
  open: boolean;
  onClose: () => void;
  label: string;
  items: readonly ActionMenuItem[];
  anchorRef?: RefObject<HTMLElement | null>;
  className?: string;
};

export function ActionMenu({ open, onClose, label, items, anchorRef, className }: ActionMenuProps) {
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const itemsRef = useRef(items);

  useLayoutEffect(() => {
    itemsRef.current = items;
    itemRefs.current.length = items.length;
    for (let i = 0; i < items.length; i += 1) {
      if (items[i]?.kind === 'separator') {
        itemRefs.current[i] = null;
      }
    }
  }, [items]);

  useLayoutEffect(() => {
    if (!open) return;
    const first = nextMenuIndex(itemsRef.current, -1, 'ArrowDown');
    if (first >= 0) itemRefs.current[first]?.focus();
  }, [open]);

  const handleMenuKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const activeEl = typeof document !== 'undefined' ? (document.activeElement as HTMLButtonElement | null) : null;
    const currentIndex = activeEl ? itemRefs.current.indexOf(activeEl) : -1;
    const nextIdx = nextMenuIndex(items, currentIndex, event.key);
    if (nextIdx >= 0) {
      event.preventDefault();
      itemRefs.current[nextIdx]?.focus();
    }
  };

  return (
    <Popover
      open={open}
      onClose={onClose}
      label={label}
      anchorRef={anchorRef}
      role="menu"
      onKeyDown={handleMenuKeyDown}
      className={className}
    >
      <div className="du-pop-b">
        {items.map((item, idx) => {
          if (item.kind === 'separator') {
            return <hr key={item.id} className="du-pop-sep" />;
          }
          return (
            <button
              key={item.id}
              ref={(el) => {
                itemRefs.current[idx] = el;
              }}
              type="button"
              role="menuitem"
              disabled={item.disabled}
              className={cx('du-mp-row', item.selected && 'du-mp-on', item.danger && 'du-mp-danger')}
              onClick={() => {
                if (item.disabled) return;
                item.onSelect();
                onClose();
              }}
            >
              {item.icon && <Icon name={item.icon} size={14} />}
              <span className="du-mp-n">{item.label}</span>
              {item.meta && <span className="du-mp-m">{item.meta}</span>}
              {item.selected !== undefined && (
                <span className="du-mp-ck">{item.selected && <Icon name="check" size={14} />}</span>
              )}
            </button>
          );
        })}
      </div>
    </Popover>
  );
}
