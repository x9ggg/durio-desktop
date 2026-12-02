import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import { IconButton } from './IconButton.tsx';
import type { IconName } from './icons.ts';

export type NoticeTone = 'info' | 'warn' | 'err' | 'ok';

const NOTICE_ICONS: Record<NoticeTone, IconName> = {
  info: 'info',
  warn: 'alert',
  err: 'x',
  ok: 'check',
};

export type NoticeProps = {
  tone?: NoticeTone;
  icon?: IconName;
  title?: ReactNode;
  children?: ReactNode;
  actions?: ReactNode;
  flat?: boolean;
  onClose?: () => void;
  closeLabel?: string;
  'aria-label'?: string;
  className?: string;
};

export function Notice({
  tone = 'info',
  icon,
  title,
  children,
  actions,
  flat = false,
  onClose,
  closeLabel = '关闭提示',
  'aria-label': ariaLabel,
  className,
}: NoticeProps) {
  const cls = cx('du-notice', `du-notice-${tone}`, flat && 'du-notice-flat', className);
  const body = (
    <>
      <span className="du-notice-ic">
        <Icon name={icon ?? NOTICE_ICONS[tone]} size={16} />
      </span>
      <div className="du-notice-t">
        {title && <div className="du-notice-h">{title}</div>}
        {children && <div>{children}</div>}
      </div>
      {actions && <div className="du-notice-a">{actions}</div>}
      {onClose && <IconButton icon="x" label={closeLabel} size="sm" onClick={onClose} />}
    </>
  );

  if (tone === 'warn' || tone === 'err') {
    return (
      <div className={cls} role="alert" aria-label={ariaLabel}>
        {body}
      </div>
    );
  }
  return (
    <div className={cls} role="status" aria-label={ariaLabel}>
      {body}
    </div>
  );
}
