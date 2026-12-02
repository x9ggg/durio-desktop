import { cx } from './cx.ts';

export type StatusDotState = 'running' | 'waiting' | 'failed' | 'ok' | 'idle';

export const STATUS_DOT_LABELS: Record<StatusDotState, string> = {
  running: '运行中',
  waiting: '待审批',
  failed: '失败',
  ok: '正常',
  idle: '空闲',
};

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
