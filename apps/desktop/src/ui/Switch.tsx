import { cx } from './cx.ts';

export type SwitchProps = {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
  className?: string;
};

export function Switch({ checked, onChange, label, disabled = false, className }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className={cx('du-switch', checked && 'du-switch-on', className)}
      onClick={() => onChange(!checked)}
    >
      <span className="du-switch-k" aria-hidden="true" />
    </button>
  );
}
