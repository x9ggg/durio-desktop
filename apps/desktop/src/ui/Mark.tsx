import { useId } from 'react';
import { cx } from './cx.ts';

const PIE = {
  crust:
    'M32 6.4 A4.98 4.98 0 0 1 40.76 7.94 A4.98 4.98 0 0 1 48.46 12.39 A4.98 4.98 0 0 1 54.17 19.2 A4.98 4.98 0 0 1 57.21 27.55 A4.98 4.98 0 0 1 57.21 36.45 A4.98 4.98 0 0 1 54.17 44.8 A4.98 4.98 0 0 1 48.46 51.61 A4.98 4.98 0 0 1 40.76 56.06 A4.98 4.98 0 0 1 32 57.6 A4.98 4.98 0 0 1 23.24 56.06 A4.98 4.98 0 0 1 15.54 51.61 A4.98 4.98 0 0 1 9.83 44.8 A4.98 4.98 0 0 1 6.79 36.45 A4.98 4.98 0 0 1 6.79 27.55 A4.98 4.98 0 0 1 9.83 19.2 A4.98 4.98 0 0 1 15.54 12.39 A4.98 4.98 0 0 1 23.24 7.94 A4.98 4.98 0 0 1 32 6.4Z',
  body: 'M32 32L70.04 19.64A40 40 0 1 1 32 -8Z',
  slice: 'M32 32L32 -8A40 40 0 0 1 70.04 19.64Z',
  lines: 'M32 32L43.17 47.37 M32 32L20.83 47.37 M32 32L13.93 26.13',
  lift: 'translate(2.12 -2.91)',
} as const;

export type MarkProps = {
  size?: number;
  label?: string;
  className?: string;
};

function PieLayers() {
  return (
    <>
      <path className="du-mark-crust" d={PIE.crust} />
      <circle className="du-mark-fill" cx={32} cy={32} r={19.5} strokeWidth={1.2} />
    </>
  );
}

export function Mark({ size = 32, label = 'durio', className }: MarkProps) {
  const uid = useId();
  const bodyClip = `${uid}-body`;
  const sliceClip = `${uid}-slice`;
  return (
    <svg
      className={cx('du-mark', className)}
      width={size}
      height={size}
      viewBox="0 0 64 64"
      role="img"
      aria-label={label}
    >
      <defs>
        <clipPath id={bodyClip}>
          <path d={PIE.body} />
        </clipPath>
        <clipPath id={sliceClip}>
          <path d={PIE.slice} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${bodyClip})`}>
        <PieLayers />
        <path className="du-mark-line" d={PIE.lines} fill="none" strokeWidth={1.4} strokeLinecap="round" />
      </g>
      <g transform={PIE.lift} clipPath={`url(#${sliceClip})`}>
        <PieLayers />
      </g>
    </svg>
  );
}
