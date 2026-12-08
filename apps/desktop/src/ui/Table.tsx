import type { ReactNode } from 'react';
import { cx } from './cx.ts';
import { assignStableKeys } from './stableKeys.ts';

export type TableColumn = {
  key: string;
  label: string;
  num?: boolean;
  width?: string;
};

export type TableProps = {
  columns: readonly TableColumn[];
  rows: readonly Record<string, ReactNode>[];
  caption?: string;
  className?: string;
};

export function Table({ columns, rows, caption, className }: TableProps) {
  const keyedRows = assignStableKeys(rows, (row) => columns.map((col) => String(row[col.key] ?? '')).join('\0'));

  return (
    <table className={cx('du-table', className)}>
      {caption && <caption className="du-vh">{caption}</caption>}
      <thead>
        <tr>
          {columns.map((col) => (
            <th
              key={col.key}
              scope="col"
              className={col.num ? 'du-num' : undefined}
              style={col.width ? { width: col.width } : undefined}
            >
              {col.label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {keyedRows.map(({ key, item: row }) => (
          <tr key={key}>
            {columns.map((col) => (
              <td key={col.key} className={col.num ? 'du-num' : undefined}>
                {row[col.key]}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
