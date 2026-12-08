import { Fragment, type MouseEvent, type ReactNode } from 'react';
import { cx } from './cx.ts';
import {
  computeSelectionState,
  isDataTableActivateKey,
  isInteractiveCellTarget,
  type EventTargetLike,
} from './dataTableNav.ts';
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

type HeaderProps<T extends DataTableRow> = {
  columns: readonly DataTableColumn<T>[];
  showCheck: boolean;
  allChecked: boolean;
  indeterminate: boolean;
  onToggleAll?: (checked: boolean) => void;
  sortKey?: string;
  sortDir: 'asc' | 'desc';
};

function DataTableHeader<T extends DataTableRow>({
  columns,
  showCheck,
  allChecked,
  indeterminate,
  onToggleAll,
  sortKey,
  sortDir,
}: HeaderProps<T>) {
  return (
    <thead>
      <tr>
        {showCheck && (
          <th scope="col" className="du-dt-ck">
            {onToggleAll && (
              <input
                ref={(el) => {
                  if (el) el.indeterminate = indeterminate;
                }}
                type="checkbox"
                aria-label="全选"
                checked={allChecked}
                onChange={(event) => onToggleAll(event.target.checked)}
              />
            )}
          </th>
        )}
        {columns.map((col) => {
          const isSorted = sortKey === col.key;
          return (
            <th
              key={col.key}
              scope="col"
              aria-sort={isSorted ? (sortDir === 'asc' ? 'ascending' : 'descending') : undefined}
              className={col.num ? 'du-num' : undefined}
              style={col.width ? { width: col.width } : undefined}
            >
              {col.label}
              {isSorted && <Icon name="chevron-down" size={12} className={sortDir === 'asc' ? 'du-flip' : undefined} />}
            </th>
          );
        })}
      </tr>
    </thead>
  );
}

type BodyRowProps<T extends DataTableRow> = {
  row: T;
  columns: readonly DataTableColumn<T>[];
  colSpan: number;
  selected: boolean;
  showCheck: boolean;
  checked: boolean;
  onSelect?: (row: T) => void;
  onToggleCheck?: (id: string, checked: boolean) => void;
};

function DataTableBodyRow<T extends DataTableRow>({
  row,
  columns,
  colSpan,
  selected,
  showCheck,
  checked,
  onSelect,
  onToggleCheck,
}: BodyRowProps<T>) {
  const hasSnippet = Boolean(row.snippet);
  const handleRowClick = (event: MouseEvent<HTMLTableRowElement>) => {
    if (!onSelect || isInteractiveCellTarget(event.target as EventTargetLike)) return;
    onSelect(row);
  };
  return (
    <Fragment>
      <tr
        tabIndex={onSelect ? 0 : undefined}
        aria-selected={onSelect ? selected : undefined}
        className={cx(selected && 'du-dt-on', hasSnippet && 'du-dt-has-snip')}
        onClick={handleRowClick}
        onKeyDown={(event) => {
          if (!onSelect || isInteractiveCellTarget(event.target as EventTargetLike) || !isDataTableActivateKey(event)) {
            return;
          }
          event.preventDefault();
          onSelect(row);
        }}
      >
        {showCheck && (
          <td className="du-dt-ck">
            <input
              type="checkbox"
              aria-label={`选择 ${row.id}`}
              checked={checked}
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
        <tr className={cx('du-dt-snip', selected && 'du-dt-on')} onClick={handleRowClick}>
          <td colSpan={colSpan}>{row.snippet}</td>
        </tr>
      )}
    </Fragment>
  );
}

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
  const { allChecked, someChecked } = checkedIds
    ? computeSelectionState(rowIds, checkedIds)
    : { allChecked: false, someChecked: false };
  const colSpan = columns.length + (showCheck ? 1 : 0);

  if (rows.length === 0 && empty) {
    return <div className={cx('du-dt-wrap', className)}>{empty}</div>;
  }

  return (
    <div className={cx('du-dt-wrap', className)}>
      <table className="du-dt" aria-label={label}>
        <DataTableHeader
          columns={columns}
          showCheck={showCheck}
          allChecked={allChecked}
          indeterminate={someChecked && !allChecked}
          onToggleAll={onToggleAll}
          sortKey={sortKey}
          sortDir={sortDir}
        />
        <tbody>
          {rows.map((row) => (
            <DataTableBodyRow
              key={row.id}
              row={row}
              columns={columns}
              colSpan={colSpan}
              selected={selectedId === row.id}
              showCheck={showCheck}
              checked={checkedIds?.has(row.id) ?? false}
              onSelect={onSelect}
              onToggleCheck={onToggleCheck}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
}
