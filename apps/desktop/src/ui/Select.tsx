import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';

export type SelectOption = {
  value: string;
  label: string;
  disabled?: boolean;
};

export type SelectProps = {
  label: string;
  value: string;
  options: readonly (string | SelectOption)[];
  onChange: (value: string) => void;
  disabled?: boolean;
  id?: string;
  className?: string;
};

export function Select({ label, value, options, onChange, disabled = false, id, className }: SelectProps) {
  return (
    <span className={cx('du-select', className)}>
      <select
        id={id}
        aria-label={label}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      >
        {options.map((opt) => {
          const item = typeof opt === 'string' ? { value: opt, label: opt, disabled: false } : opt;
          return (
            <option key={item.value} value={item.value} disabled={item.disabled}>
              {item.label}
            </option>
          );
        })}
      </select>
      <Icon name="chevron-down" size={14} />
    </span>
  );
}
