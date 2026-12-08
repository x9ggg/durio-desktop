export type InlineNode =
  { kind: 'text'; text: string } | { kind: 'code'; text: string } | { kind: 'strong'; text: string };

export type RichTextBlock =
  | { kind: 'paragraph'; inlines: readonly InlineNode[] }
  | { kind: 'unordered-list'; items: readonly (readonly InlineNode[])[] }
  | { kind: 'ordered-list'; items: readonly (readonly InlineNode[])[] }
  | { kind: 'code-block'; language: string; code: string; closed: boolean };

const INLINE_TOKEN_RE = /(`[^`\n]+`|\*\*[^*\n]+?\*\*)/g;
const FENCE_OPEN_RE = /^[ ]{0,3}(`{3,})([^`]*)$/;
const FENCE_CLOSE_RE = /^[ ]{0,3}(`{3,})\s*$/;
const UNORDERED_ITEM_RE = /^[-*]\s+(.*)$/;
const ORDERED_ITEM_RE = /^\d+\.\s+(.*)$/;

/** 返回块级节点的稳定结构键前缀（用于流式增量渲染时原地更新 DOM）。 */
export function blockKeyPrefix(block: RichTextBlock): string {
  if (block.kind === 'code-block') return 'code';
  if (block.kind === 'paragraph') return 'p';
  return block.kind === 'unordered-list' ? 'ul' : 'ol';
}

export function parseInlineNodes(text: string): InlineNode[] {
  if (!text) return [];
  const nodes: InlineNode[] = [];
  let cursor = 0;

  for (const match of text.matchAll(INLINE_TOKEN_RE)) {
    const token = match[0];
    const start = match.index;
    if (start > cursor) {
      nodes.push({ kind: 'text', text: text.slice(cursor, start) });
    }
    if (token.startsWith('`')) {
      nodes.push({ kind: 'code', text: token.slice(1, -1) });
    } else {
      nodes.push({ kind: 'strong', text: token.slice(2, -2) });
    }
    cursor = start + token.length;
  }

  if (cursor < text.length) {
    nodes.push({ kind: 'text', text: text.slice(cursor) });
  }
  return nodes;
}

function readFenceBlock(lines: readonly string[], startIndex: number): { block: RichTextBlock; nextIndex: number } {
  const openMatch = FENCE_OPEN_RE.exec(lines[startIndex]!);
  const fenceLen = openMatch ? openMatch[1]!.length : 3;
  const info = openMatch ? openMatch[2]!.trim() : '';
  const language = info ? info.split(/\s+/)[0]! : '';
  const body: string[] = [];

  for (let i = startIndex + 1; i < lines.length; i += 1) {
    const closeMatch = FENCE_CLOSE_RE.exec(lines[i]!);
    if (closeMatch && closeMatch[1]!.length >= fenceLen) {
      return {
        block: { kind: 'code-block', language, code: body.join('\n'), closed: true },
        nextIndex: i + 1,
      };
    }
    body.push(lines[i]!);
  }

  return {
    block: { kind: 'code-block', language, code: body.join('\n'), closed: false },
    nextIndex: lines.length,
  };
}

function readListBlock(
  lines: readonly string[],
  startIndex: number,
  kind: 'unordered-list' | 'ordered-list',
): { block: RichTextBlock; nextIndex: number } {
  const matcher = kind === 'unordered-list' ? UNORDERED_ITEM_RE : ORDERED_ITEM_RE;
  const items: InlineNode[][] = [];
  let i = startIndex;

  while (i < lines.length) {
    const match = matcher.exec(lines[i]!);
    if (!match) break;
    items.push(parseInlineNodes(match[1]!));
    i += 1;
  }

  return { block: { kind, items }, nextIndex: i };
}

function isSpecialLine(line: string): boolean {
  return line.trim() === '' || FENCE_OPEN_RE.test(line) || UNORDERED_ITEM_RE.test(line) || ORDERED_ITEM_RE.test(line);
}

function readParagraphBlock(lines: readonly string[], startIndex: number): { block: RichTextBlock; nextIndex: number } {
  const collected: string[] = [];
  let i = startIndex;

  while (i < lines.length && !isSpecialLine(lines[i]!)) {
    collected.push(lines[i]!);
    i += 1;
  }

  return {
    block: { kind: 'paragraph', inlines: parseInlineNodes(collected.join('\n')) },
    nextIndex: i,
  };
}

export function parseRichTextBlocks(source: string): RichTextBlock[] {
  const normalized = source.replace(/\r\n?/g, '\n');
  if (normalized.trim() === '') return [];

  const lines = normalized.split('\n');
  const blocks: RichTextBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i]!;
    if (line.trim() === '') {
      i += 1;
      continue;
    }
    const step = FENCE_OPEN_RE.test(line)
      ? readFenceBlock(lines, i)
      : UNORDERED_ITEM_RE.test(line)
        ? readListBlock(lines, i, 'unordered-list')
        : ORDERED_ITEM_RE.test(line)
          ? readListBlock(lines, i, 'ordered-list')
          : readParagraphBlock(lines, i);
    blocks.push(step.block);
    i = step.nextIndex;
  }

  return blocks;
}
