import { Fragment, type ReactNode } from 'react';
import { cx } from './cx.ts';
import { computeSelectionState, isDataTableActivateKey } from './dataTableNav.ts';
import { Icon } from './Icon.tsx';

export type DataTableColumn<T> = {
  key: string;
  label: string;
  num?: boolean;
  width?: string;
  render: (row: T) => ReactNode;
};

export type DataTableRow = {
  id: string;
  snippet?: ReactNode;
};

export type DataTableProps<T extends DataTableRow> = {
  columns: readonly DataTableColumn<T>[];
  rows: readonly T[];
  selectedId?: string | null;
  onSelect?: (row: T) => void;
  checkedIds?: ReadonlySet<string>;
  onToggleCheck?: (id: string, checked: boolean) => void;
  onToggleAll?: (checked: boolean) => void;
  sortKey?: string;
  sortDir?: 'asc' | 'desc';
  empty?: ReactNode;
  label?: string;
  className?: string;
};

export function DataTable<T extends DataTableRow>({
  columns,
  rows,
  selectedId = null,
  onSelect,
  checkedIds,
  onToggleCheck,
  onToggleAll,
  sortKey,
  sortDir = 'desc',
  empty,
  label,
  className,
}: DataTableProps<T>) {
  const showCheck = Boolean(checkedIds && onToggleCheck);
  const rowIds = rows.map((row) => row.id);
  const { allChecked } = checkedIds ? computeSelectionState(rowIds, checkedIds) : { allChecked: false };
  const colSpan = columns.length + (showCheck ? 1 : 0);

  if (rows.length === 0 && empty) {
    return <div className={cx('du-dt-wrap', className)}>{empty}</div>;
  }

  return (
    <div className={cx('du-dt-wrap', className)}>
      <table className="du-dt" aria-label={label}>
        <thead>
          <tr>
            {showCheck && (
              <th scope="col" className="du-dt-ck">
                {onToggleAll && (
                  <input
                    type="checkbox"
                    aria-label="全选"
                    checked={allChecked}
                    onChange={(event) => onToggleAll(event.target.checked)}
                  />
                )}
              </th>
            )}
            {columns.map((col) => (
              <th
                key={col.key}
                scope="col"
                className={col.num ? 'du-num' : undefined}
                style={col.width ? { width: col.width } : undefined}
              >
                {col.label}
                {sortKey === col.key && (
                  <Icon name="chevron-down" size={12} className={sortDir === 'asc' ? 'du-flip' : undefined} />
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const selected = selectedId === row.id;
            const hasSnippet = Boolean(row.snippet);
            return (
              <Fragment key={row.id}>
                <tr
                  tabIndex={onSelect ? 0 : undefined}
                  aria-selected={onSelect ? selected : undefined}
                  className={cx(selected && 'du-dt-on', hasSnippet && 'du-dt-has-snip')}
                  onClick={() => onSelect?.(row)}
                  onKeyDown={(event) => {
                    if (!onSelect || !isDataTableActivateKey(event)) return;
                    event.preventDefault();
                    onSelect(row);
                  }}
                >
                  {showCheck && (
                    <td className="du-dt-ck">
                      <input
                        type="checkbox"
                        aria-label={`选择 ${row.id}`}
                        checked={checkedIds?.has(row.id) ?? false}
                        onClick={(event) => event.stopPropagation()}
                        onKeyDown={(event) => event.stopPropagation()}
                        onChange={(event) => onToggleCheck?.(row.id, event.target.checked)}
                      />
                    </td>
                  )}
                  {columns.map((col) => (
                    <td key={col.key} className={col.num ? 'du-num' : undefined}>
                      {col.render(row)}
                    </td>
                  ))}
                </tr>
                {hasSnippet && (
                  <tr className={cx('du-dt-snip', selected && 'du-dt-on')} onClick={() => onSelect?.(row)}>
                    <td colSpan={colSpan}>{row.snippet}</td>
                  </tr>
                )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
