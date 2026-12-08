import type { ReactNode } from 'react';
import { cx } from './cx.ts';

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
  const seenKeys = new Map<string, number>();
  const keyedRows = rows.map((row) => {
    const base = columns.map((col) => String(row[col.key] ?? '')).join('\0');
    const count = (seenKeys.get(base) ?? 0) + 1;
    seenKeys.set(base, count);
    return { key: `${base}#${count}`, row };
  });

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
        {keyedRows.map(({ key, row }) => (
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
