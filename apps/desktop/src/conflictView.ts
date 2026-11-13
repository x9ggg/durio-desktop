/** 缓冲中的 Git 冲突块；偏移使用 JavaScript／Monaco 的 UTF-16 单位，结束位置不包含。 */
export type TextSpan = { start: number; end: number };
export type ConflictBlock = TextSpan & {
  line: number;
  source: string;
  current: TextSpan;
  incoming: TextSpan;
};

type Marker = TextSpan & { line: number; kind: string; width: number };

/** 只把独占一行的 Git 标记识别为标记；正常源码中的比较运算和缩进文本不在此列。 */
function markersIn(text: string): Marker[] {
  const markers: Marker[] = [];
  let start = 0;
  for (const [index, line] of text.split('\n').entries()) {
    const match = /^([<|=>])\1{6,}(?:[ \t].*)?$/.exec(line.replace(/\r$/, ''));
    const end = Math.min(start + line.length + 1, text.length);
    if (match) {
      const width = /^([<|=>])\1*/.exec(line)![0].length;
      markers.push({ start, end, line: index + 1, kind: match[1]!, width });
    }
    start = end;
  }
  return markers;
}

function blockFrom(text: string, markers: Marker[]): ConflictBlock | undefined {
  const shape = markers.map((marker) => marker.kind).join('');
  if (shape !== '<=>' && shape !== '<|=>') return undefined;
  const start = markers[0]!;
  if (markers.some((marker) => marker.width !== start.width)) return undefined;
  const separator = markers.at(-2)!;
  if (!/^=+[ \t]*(?:\r?\n)?$/.test(text.slice(separator.start, separator.end))) return undefined;
  const end = markers.at(-1)!;
  return {
    start: start.start,
    end: end.end,
    line: start.line,
    source: text.slice(start.start, end.end),
    current: { start: start.end, end: markers[1]!.start },
    incoming: { start: separator.end, end: end.start },
  };
}

/** 嵌套区整体拒绝，不把内层的看似完整片段当成可操作块。 */
function blocksFrom(text: string, markers: Marker[]): ConflictBlock[] {
  const blocks: ConflictBlock[] = [];
  let pending: Marker[] = [];
  let depth = 0;
  for (const marker of markers) {
    if (marker.kind === '<') depth++;
    if (depth === 0) continue;
    pending.push(marker);
    if (marker.kind !== '>') continue;
    depth--;
    if (depth !== 0) continue;
    const block = blockFrom(text, pending);
    if (block) blocks.push(block);
    pending = [];
  }
  return blocks;
}

export function conflictView(text: string): { blocks: ConflictBlock[]; count: string; hasMarkers: boolean } {
  const markers = markersIn(text);
  const blocks = blocksFrom(text, markers);
  return { blocks, count: `${blocks.length} 处冲突`, hasMarkers: markers.length > 0 };
}

export type ConflictChoice = 'current' | 'incoming' | 'both';
export function conflictHighlights(
  blocks: ConflictBlock[],
): Array<TextSpan & { side: 'current' | 'incoming'; label: string }> {
  return blocks.flatMap((block) => [
    { ...block.current, side: 'current', label: '当前更改' },
    { ...block.incoming, side: 'incoming', label: '传入更改' },
  ]);
}
export type ConflictBuffer = {
  key: string;
  generation: number;
  revision: number;
  editable: boolean;
  view: ReturnType<typeof conflictView>;
};
export const CONFLICT_CHOICES: Array<{ choice: ConflictChoice; label: string }> = [
  { choice: 'current', label: '采用当前' },
  { choice: 'incoming', label: '采用传入' },
  { choice: 'both', label: '两者都保留' },
];

/** 使用此刻缓冲重新确认块，旧按钮或已损坏标记不能删除别的文本。 */
export function conflictEdit(
  text: string,
  block: ConflictBlock,
  choice: ConflictChoice,
): (TextSpan & { text: string }) | undefined {
  const current = conflictView(text).blocks.find((item) => item.start === block.start && item.source === block.source);
  if (!current) return undefined;
  const ours = text.slice(current.current.start, current.current.end);
  const theirs = text.slice(current.incoming.start, current.incoming.end);
  return {
    start: current.start,
    end: current.end,
    text: { current: ours, incoming: theirs, both: ours + theirs }[choice],
  };
}

export function adjacentConflict(
  blocks: ConflictBlock[],
  offset: number,
  direction: 'previous' | 'next',
): ConflictBlock | undefined {
  if (direction === 'next') return blocks.find((block) => block.start > offset) ?? blocks[0];
  return blocks.findLast((block) => block.start < offset) ?? blocks.at(-1);
}
