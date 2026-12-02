import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type TagTone = 'default' | 'brand' | 'outline';

export type TagProps = {
  tone?: TagTone;
  mono?: boolean;
  icon?: IconName;
  title?: string;
  className?: string;
  children: ReactNode;
};

export function Tag({ tone = 'default', mono = false, icon, title, className, children }: TagProps) {
  return (
    <span
      className={cx('du-tag', tone !== 'default' && `du-tag-${tone}`, mono && 'du-tag-mono', className)}
      title={title}
    >
      {icon && <Icon name={icon} size={12} />}
      {children}
    </span>
  );
}
