import { useEffect, useId, useLayoutEffect, useRef, type ReactNode } from 'react';
import { Button } from './Button.tsx';
import { cx } from './cx.ts';
import {
  createDialogFocusState,
  handleDialogCancel,
  handleDialogKeyDown,
  readActiveFocusableElement,
  restoreDialogFocus,
  syncNativeDialog,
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
  role?: 'dialog' | 'alertdialog';
  maxWidth?: number;
  className?: string;
};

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
  role,
  maxWidth,
  className,
}: DialogProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const focusStateRef = useRef(createDialogFocusState());

  useLayoutEffect(() => {
    syncNativeDialog(dialogRef.current, open, focusStateRef.current, readActiveFocusableElement);
  }, [open]);

  useEffect(() => {
    const state = focusStateRef.current;
    return () => {
      restoreDialogFocus(state);
    };
  }, []);

  const dialogStyle = maxWidth ? { width: `min(${maxWidth}px, calc(100vw - 32px))` } : undefined;

  return (
    <dialog
      ref={dialogRef}
      role={role === 'alertdialog' ? 'alertdialog' : undefined}
      style={dialogStyle}
      className={cx('du-dialog', className)}
      aria-labelledby={titleId}
      onCancel={(event) => handleDialogCancel(event, onClose)}
      onKeyDown={(event) => handleDialogKeyDown(event, onClose)}
    >
      <h2 id={titleId} className="du-dialog-t">
        {title}
      </h2>
      <div className="du-dialog-b">{typeof children === 'string' ? <p>{children}</p> : children}</div>
      {footer === null ? null : footer !== undefined ? (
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
