export type SegmentedNavOption = {
  readonly disabled?: boolean;
};

function findEnabledFrom(options: readonly SegmentedNavOption[], start: number, step: 1 | -1): number {
  const len = options.length;
  for (let offset = 0; offset < len; offset += 1) {
    const idx = (start + offset * step + len) % len;
    if (!options[idx]?.disabled) return idx;
  }
  return -1;
}

/** 分段控件（tablist / radiogroup）键盘方向键与 Home/End 导航，自动跳过禁用项。 */
export function nextSegmentedIndex(options: readonly SegmentedNavOption[], currentIndex: number, key: string): number {
  const len = options.length;
  if (len === 0) return -1;
  if (key === 'Home') return findEnabledFrom(options, 0, 1);
  if (key === 'End') return findEnabledFrom(options, len - 1, -1);
  if (key === 'ArrowRight' || key === 'ArrowDown') return findEnabledFrom(options, (currentIndex + 1) % len, 1);
  if (key === 'ArrowLeft' || key === 'ArrowUp') return findEnabledFrom(options, (currentIndex - 1 + len) % len, -1);
  return -1;
}
