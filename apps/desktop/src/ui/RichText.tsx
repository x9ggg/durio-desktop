import { Fragment, useMemo } from 'react';
import { CodeBlock, useCopyFeedback } from './CodeBlock.tsx';
import { cx } from './cx.ts';
import { IconButton } from './IconButton.tsx';
import { blockKeyPrefix, parseRichTextBlocks, type InlineNode, type RichTextBlock } from './richTextModel.ts';
import { assignStableKeys } from './stableKeys.ts';

export type RichTextProps = {
  text: string;
  className?: string;
  showCopyAll?: boolean;
  copyAllLabel?: string;
  onCopyAll?: (text: string) => void;
};

function renderInlines(nodes: readonly InlineNode[]) {
  return assignStableKeys(nodes, (node) => node.kind).map(({ key, item }) => {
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

function renderBlock(block: RichTextBlock, key: string) {
  if (block.kind === 'code-block') {
    return <CodeBlock key={key} code={block.code} label={block.language || '代码'} />;
  }
  if (block.kind === 'unordered-list') {
    return (
      <ul key={key}>
        {assignStableKeys(block.items, () => 'li').map(({ key: liKey, item }) => (
          <li key={liKey}>{renderInlines(item)}</li>
        ))}
      </ul>
    );
  }
  if (block.kind === 'ordered-list') {
    return (
      <ol key={key}>
        {assignStableKeys(block.items, () => 'li').map(({ key: liKey, item }) => (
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
      {assignStableKeys(blocks, blockKeyPrefix).map(({ key, item }) => renderBlock(item, key))}
    </div>
  );
}
