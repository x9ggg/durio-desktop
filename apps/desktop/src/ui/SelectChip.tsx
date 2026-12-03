import type { ButtonHTMLAttributes } from 'react';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import type { IconName } from './icons.ts';

export type SelectChipProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> & {
  icon?: IconName;
  label?: string;
  value?: string;
};

export function SelectChip({
  icon,
  label,
  value,
  type = 'button',
  className,
  'aria-haspopup': ariaHasPopup = 'listbox',
  ...rest
}: SelectChipProps) {
  return (
    <button type={type} aria-haspopup={ariaHasPopup} className={cx('du-chip', className)} {...rest}>
      {icon && <Icon name={icon} size={15} />}
      {label && <span className="du-chip-l">{label}</span>}
      {value && <span className="du-chip-v">{value}</span>}
      <Icon name="chevron-down" size={14} />
    </button>
  );
}
