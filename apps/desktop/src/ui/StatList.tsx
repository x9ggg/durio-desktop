import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { assignStableKeys } from './stableKeys.ts';

export type StatListItem =
  | { kind: 'sep'; id?: string }
  | {
      kind?: 'stat';
      id?: string;
      label: string;
      value: ReactNode;
      ratio?: number;
      hint?: ReactNode;
    };

export type StatListProps = {
  items: readonly StatListItem[];
  className?: string;
};

export function StatList({ items, className }: StatListProps) {
  const keyedItems = assignStableKeys(items, (item) =>
    item.kind === 'sep' ? (item.id ?? 'sep') : (item.id ?? item.label),
  );
  return (
    <div className={cx('du-stats', className)}>
      {keyedItems.map(({ key, item }) => {
        if (item.kind === 'sep') {
          return <hr key={key} className="du-stats-sep" />;
        }
        const clamped =
          item.ratio !== undefined && Number.isFinite(item.ratio) ? Math.max(0, Math.min(1, item.ratio)) : null;
        const pct = clamped === null ? null : Math.round(clamped * 100);
        return (
          <div key={key} className="du-stat">
            <div className="du-stat-r">
              <span className="du-stat-l">{item.label}</span>
              <span className="du-stat-v">{item.value}</span>
            </div>
            {clamped !== null && pct !== null && (
              <div
                className={cx('du-bar', clamped >= 0.8 && 'du-bar-hot')}
                role="img"
                aria-label={`${item.label} ${pct}%`}
              >
                <i style={{ width: `${pct}%` }} />
              </div>
            )}
            {item.hint && <div className="du-stat-hint">{item.hint}</div>}
          </div>
        );
      })}
    </div>
  );
}
