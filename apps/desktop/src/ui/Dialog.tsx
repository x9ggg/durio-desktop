import { useEffect, useId, useRef, type ReactNode } from 'react';
import { Button } from './Button.tsx';
import { cx } from './cx.ts';
import {
  createDialogFocusState,
  handleDialogCancel,
  restoreDialogFocus,
  syncNativeDialog,
  type FocusableElementLike,
} from './dialogLifecycle.ts';

export type DialogProps = {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  cancelLabel?: string;
  confirmLabel?: string;
  onConfirm?: () => void;
  danger?: boolean;
  className?: string;
};

function readActiveFocusable(): FocusableElementLike | null {
  if (typeof document === 'undefined') return null;
  const active = document.activeElement;
  if (active && typeof (active as HTMLElement).focus === 'function') {
    return active as HTMLElement;
  }
  return null;
}

export function Dialog({
  open,
  title,
  onClose,
  children,
  footer,
  cancelLabel = '取消',
  confirmLabel,
  onConfirm,
  danger = false,
  className,
}: DialogProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const focusStateRef = useRef(createDialogFocusState());

  useEffect(() => {
    syncNativeDialog(dialogRef.current, open, focusStateRef.current, readActiveFocusable);
  }, [open]);

  useEffect(() => {
    const state = focusStateRef.current;
    return () => {
      restoreDialogFocus(state);
    };
  }, []);

  return (
    <dialog
      ref={dialogRef}
      className={cx('du-dialog', className)}
      aria-labelledby={titleId}
      onCancel={(event) => handleDialogCancel(event, onClose)}
    >
      <h2 id={titleId} className="du-dialog-t">
        {title}
      </h2>
      <div className="du-dialog-b">{typeof children === 'string' ? <p>{children}</p> : children}</div>
      {footer !== undefined ? (
        <div className="du-dialog-f">{footer}</div>
      ) : (
        <div className="du-dialog-f">
          <Button variant="ghost" onClick={onClose}>
            {cancelLabel}
          </Button>
          {confirmLabel && onConfirm && (
            <Button variant={danger ? 'danger' : 'primary'} onClick={onConfirm}>
              {confirmLabel}
            </Button>
          )}
        </div>
      )}
    </dialog>
  );
}
