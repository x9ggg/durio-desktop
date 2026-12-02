import type { InputHTMLAttributes } from 'react';
import { LITERAL } from '../literalInput.ts';
import { cx } from './cx.ts';
import { Icon } from './Icon.tsx';
import { IconButton } from './IconButton.tsx';

export type SearchFieldProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'onChange'> & {
  value: string;
  onChange: (value: string) => void;
  label?: string;
  onClear?: () => void;
};

export function SearchField({
  value,
  onChange,
  label,
  placeholder = '搜索',
  onClear,
  className,
  ...rest
}: SearchFieldProps) {
  const ariaLabel = label ?? placeholder;
  return (
    <label className={cx('du-search', className)}>
      <Icon name="search" size={16} />
      <input
        type="search"
        {...LITERAL}
        value={value}
        placeholder={placeholder}
        aria-label={ariaLabel}
        onChange={(event) => onChange(event.target.value)}
        {...rest}
      />
      {value && onClear && <IconButton icon="x" label="清空搜索" size="sm" onClick={onClear} />}
    </label>
  );
}
