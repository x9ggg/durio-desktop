import { cx } from './cx.ts';

export type ContextRingProps = {
  ratio: number;
  label?: string;
  className?: string;
};

const RADIUS = 6;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

export function ContextRing({ ratio, label, className }: ContextRingProps) {
  const clamped = Math.max(0, Math.min(1, Number.isFinite(ratio) ? ratio : 0));
  const pct = Math.round(clamped * 100);
  const offset = CIRCUMFERENCE * (1 - clamped);
  const ariaLabel = label ?? `上下文已用 ${pct}%`;

  return (
    <span className={cx('du-ring', clamped >= 0.8 && 'du-ring-hot', className)} role="img" aria-label={ariaLabel}>
      <svg width={16} height={16} viewBox="0 0 16 16" aria-hidden="true">
        <circle className="du-ring-track" cx={8} cy={8} r={RADIUS} fill="none" strokeWidth={2} />
        <circle
          className="du-ring-fill"
          cx={8}
          cy={8}
          r={RADIUS}
          fill="none"
          strokeWidth={2}
          strokeDasharray={CIRCUMFERENCE}
          strokeDashoffset={offset}
          strokeLinecap="round"
          transform="rotate(-90 8 8)"
        />
      </svg>
      <span>{pct}%</span>
    </span>
  );
}
