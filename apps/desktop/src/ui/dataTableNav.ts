export type DataTableKeyEventLike = {
  key: string;
  altKey?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
};

export type SelectionSummary = {
  allChecked: boolean;
  someChecked: boolean;
};

export function isDataTableActivateKey(event: DataTableKeyEventLike): boolean {
  if (event.altKey || event.ctrlKey || event.metaKey) return false;
  return event.key === 'Enter' || event.key === ' ';
}

export function computeSelectionState(rowIds: readonly string[], checkedIds: ReadonlySet<string>): SelectionSummary {
  if (rowIds.length === 0) {
    return { allChecked: false, someChecked: false };
  }
  let count = 0;
  for (const id of rowIds) {
    if (checkedIds.has(id)) count += 1;
  }
  return {
    allChecked: count === rowIds.length,
    someChecked: count > 0,
  };
}

export function toggleRowChecked(checkedIds: ReadonlySet<string>, id: string, checked: boolean): Set<string> {
  const next = new Set(checkedIds);
  if (checked) {
    next.add(id);
  } else {
    next.delete(id);
  }
  return next;
}

export function toggleAllChecked(rowIds: readonly string[], checked: boolean): Set<string> {
  return checked ? new Set(rowIds) : new Set();
}
