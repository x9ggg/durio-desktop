import { useRef, type KeyboardEvent } from 'react';
import { cx } from './cx.ts';
import { nextSegmentedIndex } from './segmentedNav.ts';

export type SegmentedOption<T extends string> = {
  readonly value: T;
  readonly label: string;
  readonly count?: number;
  readonly disabled?: boolean;
};

export type SegmentedProps<T extends string> = {
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  label: string;
  role?: 'tablist' | 'group';
  stretch?: boolean;
  className?: string;
};

function SegmentedButton<T extends string>({
  isTab,
  selected,
  option,
  buttonRef,
  onSelect,
  onKeyDown,
}: {
  isTab: boolean;
  selected: boolean;
  option: SegmentedOption<T>;
  buttonRef: (el: HTMLButtonElement | null) => void;
  onSelect: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => void;
}) {
  const shared = {
    ref: buttonRef,
    type: 'button' as const,
    disabled: option.disabled,
    className: cx('du-seg-b', selected && 'du-seg-on'),
    onClick: onSelect,
    onKeyDown,
  };
  const content = (
    <>
      <span>{option.label}</span>
      {option.count !== undefined && <span className="du-seg-n">{option.count}</span>}
    </>
  );
  if (isTab) {
    return (
      <button {...shared} role="tab" aria-selected={selected}>
        {content}
      </button>
    );
  }
  return (
    <button {...shared} aria-pressed={selected}>
      {content}
    </button>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
  role = 'group',
  stretch = false,
  className,
}: SegmentedProps<T>) {
  const buttonRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const containerClass = cx('du-seg', stretch && 'du-seg-stretch', className);
  const isTab = role === 'tablist';

  function handleKeyDown(index: number, event: KeyboardEvent<HTMLButtonElement>) {
    const nextIndex = nextSegmentedIndex(options, index, event.key);
    if (nextIndex < 0) return;
    const option = options[nextIndex];
    if (!option) return;
    event.preventDefault();
    onChange(option.value);
    buttonRefs.current[nextIndex]?.focus();
  }

  const items = options.map((option, index) => (
    <SegmentedButton
      key={option.value}
      isTab={isTab}
      selected={option.value === value}
      option={option}
      buttonRef={(el) => {
        buttonRefs.current[index] = el;
      }}
      onSelect={() => onChange(option.value)}
      onKeyDown={(event) => handleKeyDown(index, event)}
    />
  ));

  if (isTab) {
    return (
      <div className={containerClass} role="tablist" aria-label={label}>
        {items}
      </div>
    );
  }
  return (
    <fieldset className={containerClass} aria-label={label}>
      {items}
    </fieldset>
  );
}
