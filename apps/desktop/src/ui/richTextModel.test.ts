import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { parseInlineNodes, parseRichTextBlocks } from './richTextModel.ts';

test('parseRichTextBlocks returns empty list for empty or whitespace-only input', () => {
  assert.deepEqual(parseRichTextBlocks(''), []);
  assert.deepEqual(parseRichTextBlocks('   \n\t\r\n  '), []);
});

test('parseRichTextBlocks splits paragraphs on blank lines and normalizes CRLF/CR', () => {
  const blocks = parseRichTextBlocks('第一段第一行\r\n第一段第二行\r\n\r\n第二段\r\r第三段');
  assert.deepEqual(blocks, [
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '第一段第一行\n第一段第二行' }] },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '第二段' }] },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '第三段' }] },
  ]);
});

test('parseRichTextBlocks parses unordered (- / *) and ordered (1.) lists and separates mixed blocks', () => {
  const source = ['说明段落', '- 第一项 **加粗**', '* 第二项 `code`', '1. 有序一', '2. 有序二', '', '结尾段落'].join(
    '\n',
  );

  assert.deepEqual(parseRichTextBlocks(source), [
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '说明段落' }] },
    {
      kind: 'unordered-list',
      items: [
        [
          { kind: 'text', text: '第一项 ' },
          { kind: 'strong', text: '加粗' },
        ],
        [
          { kind: 'text', text: '第二项 ' },
          { kind: 'code', text: 'code' },
        ],
      ],
    },
    {
      kind: 'ordered-list',
      items: [[{ kind: 'text', text: '有序一' }], [{ kind: 'text', text: '有序二' }]],
    },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '结尾段落' }] },
  ]);
});

test('parseInlineNodes prioritizes inline code over bold and preserves unclosed markers as plain text', () => {
  assert.deepEqual(parseInlineNodes('查看 `**not bold**` 与 **重点** 文本'), [
    { kind: 'text', text: '查看 ' },
    { kind: 'code', text: '**not bold**' },
    { kind: 'text', text: ' 与 ' },
    { kind: 'strong', text: '重点' },
    { kind: 'text', text: ' 文本' },
  ]);

  assert.deepEqual(parseInlineNodes('未闭合 `code 与 **bold 保持原文'), [
    { kind: 'text', text: '未闭合 `code 与 **bold 保持原文' },
  ]);
  assert.deepEqual(parseInlineNodes(''), []);
});

test('parseRichTextBlocks parses closed and streaming unclosed fenced code blocks verbatim', () => {
  const closed = ['前文', '```ts title=demo', '- not a list', '**not bold**', '```', '后文'].join('\n');
  assert.deepEqual(parseRichTextBlocks(closed), [
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '前文' }] },
    {
      kind: 'code-block',
      language: 'ts',
      code: '- not a list\n**not bold**',
      closed: true,
    },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '后文' }] },
  ]);

  const streaming = ['   ```bash', 'pnpm check', 'echo "streaming"'].join('\n');
  assert.deepEqual(parseRichTextBlocks(streaming), [
    {
      kind: 'code-block',
      language: 'bash',
      code: 'pnpm check\necho "streaming"',
      closed: false,
    },
  ]);

  const noLang = ['```', 'plain'].join('\n');
  assert.deepEqual(parseRichTextBlocks(noLang), [{ kind: 'code-block', language: '', code: 'plain', closed: false }]);
});

test('security regression: raw HTML tags and script/link payloads stay plain literal text and RichText forbids unsafe HTML', () => {
  const payload = [
    '<script>alert(1)</script>',
    '<img src=x onerror=alert(1)>',
    '<iframe src="javascript:alert(1)"></iframe>',
    '访问 https://evil.test 或 javascript:alert(1)',
  ].join('\n\n');

  const blocks = parseRichTextBlocks(payload);
  assert.deepEqual(blocks, [
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '<script>alert(1)</script>' }] },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '<img src=x onerror=alert(1)>' }] },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '<iframe src="javascript:alert(1)"></iframe>' }] },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '访问 https://evil.test 或 javascript:alert(1)' }] },
  ]);

  const richTextSource = readFileSync(new URL('./RichText.tsx', import.meta.url), 'utf8');
  assert.doesNotMatch(richTextSource, /\bdangerouslySetInnerHTML\b/, 'RichText must never use dangerouslySetInnerHTML');
  assert.doesNotMatch(richTextSource, /<a\b/i, 'RichText must not render anchor links');
  assert.doesNotMatch(richTextSource, /<img\b/i, 'RichText must not render images');
  assert.doesNotMatch(richTextSource, /<iframe\b/i, 'RichText must not render iframes');
  assert.doesNotMatch(richTextSource, /<script\b/i, 'RichText must not render scripts');
});
