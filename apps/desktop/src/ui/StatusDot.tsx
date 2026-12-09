import { cx } from './cx.ts';
import {
  STATUS_DOT_LABELS,
  TONE_TO_DOT,
  TONE_TO_NOTICE,
  type StatusDotState,
  type StatusTone,
} from './statusDotModel.ts';

export { STATUS_DOT_LABELS, TONE_TO_DOT, TONE_TO_NOTICE, type StatusDotState, type StatusTone };

export type StatusDotProps = {
  state: StatusDotState;
  /** 可读状态文案；默认与状态点配对呈现，确保不单靠颜色表达。 */
  label?: string;
  /** 仅在相邻文本已明确陈述状态时设为 false，但仍保留语义 aria-label。 */
  showLabel?: boolean;
  className?: string;
};

function dotClass(state: StatusDotState): string {
  if (state === 'waiting') return 'du-ring-dot';
  if (state === 'running') return 'du-dot du-dot-running';
  if (state === 'failed') return 'du-dot du-dot-failed';
  if (state === 'ok') return 'du-dot du-dot-ok';
  return 'du-dot du-dot-idle';
}

export function StatusDot({ state, label, showLabel = true, className }: StatusDotProps) {
  const text = label ?? STATUS_DOT_LABELS[state];
  if (!showLabel) {
    return <span className={cx(dotClass(state), className)} role="img" aria-label={text} title={text} />;
  }
  return (
    <span className={cx('du-status', className)}>
      <span className={dotClass(state)} aria-hidden="true" />
      <span>{text}</span>
    </span>
  );
}
