import type { ButtonHTMLAttributes } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type IconButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'aria-label' | 'children'> & {
  icon: IconName;
  /** 纯图标按钮强制提供可读中文标签（同时绑定 aria-label 与默认 title）。 */
  label: string;
  size?: 'md' | 'sm';
  active?: boolean;
};

export function IconButton({
  icon,
  label,
  size = 'md',
  active,
  type = 'button',
  title,
  className,
  ...rest
}: IconButtonProps) {
  return (
    <button
      type={type}
      aria-label={label}
      title={title ?? label}
      aria-pressed={active === undefined ? undefined : active}
      className={cx('du-ib', size === 'sm' && 'du-ib-sm', active && 'du-ib-on', className)}
      {...rest}
    >
      <Icon name={icon} size={size === 'sm' ? 16 : 18} />
    </button>
  );
}
