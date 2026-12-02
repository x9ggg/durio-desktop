import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type EmptyStateProps = {
  icon?: IconName;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
  className?: string;
};

export function EmptyState({ icon, title, description, action, className }: EmptyStateProps) {
  return (
    <div className={cx('du-empty', className)}>
      {icon && (
        <span className="du-empty-ic">
          <Icon name={icon} size={22} />
        </span>
      )}
      <div className="du-empty-t">{title}</div>
      {description && <div className="du-empty-d">{description}</div>}
      {action && <div className="du-empty-a">{action}</div>}
    </div>
  );
}
