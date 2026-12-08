import { Fragment, type ReactNode } from 'react';
import { cx } from './cx.ts';

export type KeyValueEntry = readonly [string, ReactNode];

export type KeyValueGridProps = {
  entries: readonly KeyValueEntry[];
  sans?: boolean;
  className?: string;
};

export function KeyValueGrid({ entries, sans = false, className }: KeyValueGridProps) {
  return (
    <dl className={cx('du-kv2', sans && 'du-kv2-sans', className)}>
      {entries.map(([term, value]) => (
        <Fragment key={term}>
          <dt>{term}</dt>
          <dd>{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}
