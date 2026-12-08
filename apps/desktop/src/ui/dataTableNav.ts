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

export type EventTargetLike = {
  tagName?: string;
  closest?: (selector: string) => unknown;
};

const INTERACTIVE_TAGS = new Set(['BUTTON', 'A', 'INPUT', 'SELECT', 'TEXTAREA']);
const INTERACTIVE_SELECTOR = 'button, a, input, select, textarea';

export function isInteractiveCellTarget(target: EventTargetLike | null | undefined): boolean {
  if (!target) return false;
  if (typeof target.closest === 'function') {
    return Boolean(target.closest(INTERACTIVE_SELECTOR));
  }
  return typeof target.tagName === 'string' && INTERACTIVE_TAGS.has(target.tagName.toUpperCase());
}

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
