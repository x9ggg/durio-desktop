import { cx } from './cx.ts';
import { ICON_PATHS, isFilledIcon, type IconName } from './icons.ts';

export type IconProps = {
  name: IconName;
  size?: number;
  strokeWidth?: number;
  className?: string;
};

export function Icon({ name, size = 16, strokeWidth = 1.6, className }: IconProps) {
  const filled = isFilledIcon(name);
  return (
    <svg
      className={cx('du-icon', className)}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? 'currentColor' : 'none'}
      stroke={filled ? 'none' : 'currentColor'}
      strokeWidth={filled ? undefined : strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={ICON_PATHS[name]} />
    </svg>
  );
}
