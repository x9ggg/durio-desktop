// Run 列表的分页读取与选择（票 132）。列表按页从宿主读取；「某日期之前的全部」由宿主求出 Run 集合，不靠翻完全部页。
import type { RunPage, RunSelection, RunSummary } from '@durio/protocol';

/** 已显示的 Run、读下一页的位置与已读的页数。 */
export type RunList = { runs: RunSummary[]; next: number | null; pages: number };

export const EMPTY_RUN_LIST: RunList = { runs: [], next: null, pages: 0 };

/** 读一页：`after` 为 null 时读第一页。 */
export type ReadPage = (after: number | null) => Promise<RunPage>;

/** 宿主有变化时从头重读已显示的页数（至少一页）：新受理的 Run 排在最前，已显示的 Run 换成最新状态。 */
export async function rereadRunList(read: ReadPage, pages: number): Promise<RunList> {
  let list = EMPTY_RUN_LIST;
  do {
    list = await readNextPage(list, read);
  } while (list.pages < pages && list.next !== null);
  return list;
}

/** 再读一页接在后面；还没读过时读第一页，没有更早的 Run 时原样返回。 */
export async function readNextPage(list: RunList, read: ReadPage): Promise<RunList> {
  if (list.pages > 0 && list.next === null) return list;
  const page = await read(list.next);
  return { runs: [...list.runs, ...page.runs], next: page.next, pages: list.pages + 1 };
}

/** 列表滚到离底部一屏的五分之一以内（或内容不满一屏）时读下一页。 */
export function nearBottom(box: { scrollTop: number; clientHeight: number; scrollHeight: number }): boolean {
  return box.scrollTop + box.clientHeight * 1.2 >= box.scrollHeight;
}

/** 列表上的选法：逐个选中的 Run，或某日期（本地日期，`YYYY-MM-DD`）之前受理的全部 Run。 */
export type RunPick = { kind: 'runs'; ids: string[] } | { kind: 'before'; date: string };

export const NO_PICK: RunPick = { kind: 'runs', ids: [] };

/** 选中或取消一个 Run；按日期选择时改为只选这一个。 */
export function togglePick(pick: RunPick, runId: string): RunPick {
  if (pick.kind === 'before') return { kind: 'runs', ids: [runId] };
  const ids = pick.ids.includes(runId) ? pick.ids.filter((id) => id !== runId) : [...pick.ids, runId];
  return { kind: 'runs', ids };
}

/** 选择某日期之前的全部；清空日期即不选。 */
export function pickBefore(date: string): RunPick {
  return date === '' ? NO_PICK : { kind: 'before', date };
}

/** 本地日期零点的毫秒时刻。 */
function startOfDay(date: string): number {
  const [year, month, day] = date.split('-').map(Number);
  return new Date(year!, month! - 1, day).getTime();
}

/** 列表里这一行是否在选择之内（按日期选择时按受理时间判断）。 */
export function isPicked(pick: RunPick, run: RunSummary): boolean {
  return pick.kind === 'runs' ? pick.ids.includes(run.id) : run.acceptedAt < startOfDay(pick.date);
}

/** 交给宿主的选择；什么都没选时为 null。 */
export function selectionOf(pick: RunPick): RunSelection | null {
  if (pick.kind === 'before') return { kind: 'before', before: startOfDay(pick.date) };
  return pick.ids.length === 0 ? null : { kind: 'runs', runIds: pick.ids };
}

/** 选择的说明；按日期选择时 `count` 是宿主求出的个数，尚未答复时为 undefined。 */
export function pickLine(pick: RunPick, count: number | undefined): string {
  if (pick.kind === 'runs') return pick.ids.length === 0 ? '' : `已选 ${pick.ids.length} 个 Run`;
  const scope = `${pick.date} 之前的全部 Run`;
  return count === undefined ? `${scope}：正在统计…` : `${scope}：共 ${count} 个`;
}
