/** 按基础键顺序为条目分配稳定的去重 React key（`<base>-0`, `<base>-1`, ...）。 */
export function assignStableKeys<T>(
  items: readonly T[],
  getBase: (item: T) => string,
): Array<{ key: string; item: T }> {
  const counts = new Map<string, number>();
  return items.map((item) => {
    const base = getBase(item);
    const count = counts.get(base) ?? 0;
    counts.set(base, count + 1);
    return { key: `${base}-${count}`, item };
  });
}
