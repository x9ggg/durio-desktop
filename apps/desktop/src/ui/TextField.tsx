import { useId, useState, type ReactNode, type Ref } from 'react';
import { LITERAL } from '../literalInput.ts';
import { cx } from './cx.ts';
import { IconButton } from './IconButton.tsx';

export type TextFieldProps = {
  id?: string;
  inputRef?: Ref<HTMLInputElement>;
  value: string;
  onChange: (value: string) => void;
  label?: string;
  hideLabel?: boolean;
  placeholder?: string;
  type?: 'text' | 'secret';
  multiline?: boolean;
  rows?: number;
  mono?: boolean;
  readOnly?: boolean;
  disabled?: boolean;
  error?: string;
  hint?: string;
  suffix?: ReactNode;
  className?: string;
  'aria-label'?: string;
};

type ControlProps = {
  id: string;
  inputRef?: Ref<HTMLInputElement>;
  value: string;
  onChange: (value: string) => void;
  multiline: boolean;
  rows: number;
  isSecret: boolean;
  revealed: boolean;
  mono: boolean;
  placeholder?: string;
  readOnly: boolean;
  disabled: boolean;
  ariaLabel?: string;
  invalid?: true;
};

function FieldControl(props: ControlProps) {
  const shared = {
    id: props.id,
    value: props.value,
    placeholder: props.placeholder,
    readOnly: props.readOnly,
    disabled: props.disabled,
    'aria-label': props.ariaLabel,
    'aria-invalid': props.invalid,
  };
  if (props.multiline) {
    return (
      <textarea
        {...shared}
        {...LITERAL}
        rows={props.rows}
        className={cx(props.mono && 'du-field-mono')}
        onChange={(event) => props.onChange(event.target.value)}
      />
    );
  }
  const inputType = props.isSecret && !props.revealed ? 'password' : 'text';
  return (
    <input
      ref={props.inputRef}
      {...shared}
      {...LITERAL}
      type={inputType}
      className={cx((props.mono || props.isSecret) && 'du-field-mono')}
      onChange={(event) => props.onChange(event.target.value)}
    />
  );
}

function SecretToggle({ revealed, onToggle }: { revealed: boolean; onToggle: () => void }) {
  return (
    <IconButton
      icon={revealed ? 'eye-off' : 'eye'}
      label={revealed ? '隐藏内容' : '显示内容'}
      size="sm"
      onClick={onToggle}
    />
  );
}

function FieldLabel({ id, label, hideLabel }: { id: string; label?: string; hideLabel: boolean }) {
  if (!label) return null;
  return (
    <label htmlFor={id} className={cx('du-field-l', hideLabel && 'du-vh')}>
      {label}
    </label>
  );
}

function FieldHelp({ error, hint }: { error?: string; hint?: string }) {
  if (!error && !hint) return null;
  return (
    <>
      {hint && <div className="du-field-h">{hint}</div>}
      {error && (
        <div role="alert" className="du-field-h du-fail">
          {error}
        </div>
      )}
    </>
  );
}

export function TextField(props: TextFieldProps) {
  const generatedId = useId();
  const id = props.id ?? generatedId;
  const [revealed, setRevealed] = useState(false);
  const multiline = Boolean(props.multiline);
  const isSecret = props.type === 'secret' && !multiline;
  const ariaLabel = props.label ? undefined : (props['aria-label'] ?? props.placeholder);

  return (
    <div className={cx('du-field', props.className)}>
      <FieldLabel id={id} label={props.label} hideLabel={Boolean(props.hideLabel)} />
      <div className={cx('du-field-box', multiline && 'du-field-multi', Boolean(props.error) && 'du-field-bad')}>
        <FieldControl
          id={id}
          inputRef={props.inputRef}
          value={props.value}
          onChange={props.onChange}
          multiline={multiline}
          rows={props.rows ?? 3}
          isSecret={isSecret}
          revealed={revealed}
          mono={Boolean(props.mono)}
          placeholder={props.placeholder}
          readOnly={Boolean(props.readOnly)}
          disabled={Boolean(props.disabled)}
          ariaLabel={ariaLabel}
          invalid={props.error ? true : undefined}
        />
        {isSecret && <SecretToggle revealed={revealed} onToggle={() => setRevealed((prev) => !prev)} />}
        {props.suffix}
      </div>
      <FieldHelp error={props.error} hint={props.hint} />
    </div>
  );
}
