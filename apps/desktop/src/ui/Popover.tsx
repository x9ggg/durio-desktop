import { useEffect, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';
import {
  capturePopoverTrigger,
  createPopoverFocusState,
  handlePopoverKeyDown,
  isOutsidePopover,
  nextMenuIndex,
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
    capturePopoverTrigger(focusStateRef.current, anchorRef?.current ?? null);
    return () => {
      restorePopoverFocus(focusStateRef.current);
    };
  }, [open, anchorRef]);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: MouseEvent) => {
      const target = event.target instanceof Node ? event.target : null;
      if (isOutsidePopover(target, popRef.current, anchorRef?.current ?? null)) {
        onClose();
      }
    };
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      handlePopoverKeyDown(event, onClose);
    };
    document.addEventListener('mousedown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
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

  useLayoutEffect(() => {
    if (!open) return;
    const first = nextMenuIndex(items, -1, 'ArrowDown');
    if (first >= 0) itemRefs.current[first]?.focus();
  }, [open, items]);

  const handleMenuKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (handlePopoverKeyDown(event, onClose)) return;
    const activeEl = typeof document !== 'undefined' ? document.activeElement : null;
    const currentIndex = itemRefs.current.findIndex((el) => el === activeEl);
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
            itemRefs.current[idx] = null;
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
