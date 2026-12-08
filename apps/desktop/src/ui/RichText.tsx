import { Fragment, useMemo } from 'react';
import { CodeBlock, useCopyFeedback } from './CodeBlock.tsx';
import { cx } from './cx.ts';
import { IconButton } from './IconButton.tsx';
import { parseRichTextBlocks, type InlineNode, type RichTextBlock } from './richTextModel.ts';

export type RichTextProps = {
  text: string;
  className?: string;
  showCopyAll?: boolean;
  copyAllLabel?: string;
  onCopyAll?: (text: string) => void;
};

function makeKeyed<T>(items: readonly T[], baseKey: (item: T) => string): Array<{ key: string; item: T }> {
  const counts = new Map<string, number>();
  return items.map((item) => {
    const base = baseKey(item);
    const seen = (counts.get(base) ?? 0) + 1;
    counts.set(base, seen);
    return { key: `${base}#${seen}`, item };
  });
}

function inlineSignature(nodes: readonly InlineNode[]): string {
  return nodes.map((n) => `${n.kind}:${n.text}`).join('|');
}

function renderInlines(nodes: readonly InlineNode[]) {
  return makeKeyed(nodes, (node) => `${node.kind}:${node.text}`).map(({ key, item }) => {
    if (item.kind === 'code') {
      return (
        <code key={key} className="du-code">
          {item.text}
        </code>
      );
    }
    if (item.kind === 'strong') {
      return <strong key={key}>{item.text}</strong>;
    }
    return <Fragment key={key}>{item.text}</Fragment>;
  });
}

function blockSignature(block: RichTextBlock): string {
  if (block.kind === 'code-block') return `code:${block.language}:${block.code}`;
  if (block.kind === 'paragraph') return `p:${inlineSignature(block.inlines)}`;
  return `${block.kind}:${block.items.map(inlineSignature).join('\n')}`;
}

function renderBlock(block: RichTextBlock, key: string) {
  if (block.kind === 'code-block') {
    return <CodeBlock key={key} code={block.code} label={block.language || '代码'} />;
  }
  if (block.kind === 'unordered-list') {
    return (
      <ul key={key}>
        {makeKeyed(block.items, inlineSignature).map(({ key: liKey, item }) => (
          <li key={liKey}>{renderInlines(item)}</li>
        ))}
      </ul>
    );
  }
  if (block.kind === 'ordered-list') {
    return (
      <ol key={key}>
        {makeKeyed(block.items, inlineSignature).map(({ key: liKey, item }) => (
          <li key={liKey}>{renderInlines(item)}</li>
        ))}
      </ol>
    );
  }
  return <p key={key}>{renderInlines(block.inlines)}</p>;
}

export function RichText({
  text,
  className,
  showCopyAll = false,
  copyAllLabel = '复制原文',
  onCopyAll,
}: RichTextProps) {
  const blocks = useMemo(() => parseRichTextBlocks(text), [text]);
  const { copied, copy } = useCopyFeedback(onCopyAll);

  if (blocks.length === 0) return null;

  return (
    <div className={cx('du-richtext', className)}>
      {showCopyAll && (
        <div className="du-richtext-bar">
          <IconButton
            icon={copied ? 'check' : 'copy'}
            label={copied ? '已复制' : copyAllLabel}
            size="sm"
            onClick={() => copy(text)}
          />
        </div>
      )}
      {makeKeyed(blocks, blockSignature).map(({ key, item }) => renderBlock(item, key))}
    </div>
  );
}
