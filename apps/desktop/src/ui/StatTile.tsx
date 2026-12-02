import type { ReactNode } from 'react';
import { cx } from './cx.ts';

export type StatTileProps = {
  label: string;
  value: ReactNode;
  detail?: ReactNode;
  className?: string;
};

export function StatTile({ label, value, detail, className }: StatTileProps) {
  return (
    <div className={cx('du-tile', className)}>
      <div className="du-tile-l">{label}</div>
      <div className="du-tile-v">{value}</div>
      {detail && <div className="du-tile-s">{detail}</div>}
    </div>
  );
}

export type StatTileGroupProps = {
  columns: number;
  children: ReactNode;
  className?: string;
};

export function StatTileGroup({ columns, children, className }: StatTileGroupProps) {
  return (
    <div
      className={cx('du-tiles', className)}
      style={{ gridTemplateColumns: `repeat(${Math.max(1, columns)}, minmax(0, 1fr))` }}
    >
      {children}
    </div>
  );
}
