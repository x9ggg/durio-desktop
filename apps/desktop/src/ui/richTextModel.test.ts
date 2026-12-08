import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { blockKeyPrefix, parseInlineNodes, parseRichTextBlocks } from './richTextModel.ts';
import { assignStableKeys } from './stableKeys.ts';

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

test('REV-7: CommonMark backtick fence rules reject backticks in info string and require closing fence >= opening length', () => {
  // Single-line ```code``` has backticks in info string -> not a fenced code block.
  const singleLine = parseRichTextBlocks('```code```');
  assert.equal(singleLine.length, 1);
  assert.equal(singleLine[0]!.kind, 'paragraph');

  // 4-backtick fence wraps inner 3-backtick fence verbatim until matching >=4 closing fence.
  const nested = ['````md', '```ts', 'const x = 1;', '```', '````', '段落'].join('\n');
  assert.deepEqual(parseRichTextBlocks(nested), [
    {
      kind: 'code-block',
      language: 'md',
      code: '```ts\nconst x = 1;\n```',
      closed: true,
    },
    { kind: 'paragraph', inlines: [{ kind: 'text', text: '段落' }] },
  ]);

  // 5-backtick closing fence closes a 4-backtick opening fence.
  const longerClose = ['````', 'hello', '`````'].join('\n');
  assert.deepEqual(parseRichTextBlocks(longerClose), [
    { kind: 'code-block', language: '', code: 'hello', closed: true },
  ]);
});

test('REV-4: streaming updates keep structural RichText block keys stable without remounting', () => {
  const chunk1 = parseRichTextBlocks('说明\n\n```ts\nconst a = 1');
  const chunk2 = parseRichTextBlocks('说明（已追加）\n\n```ts\nconst a = 1;\nconst b = 2;\n```');
  const keys1 = assignStableKeys(chunk1, blockKeyPrefix).map((entry) => entry.key);
  const keys2 = assignStableKeys(chunk2, blockKeyPrefix).map((entry) => entry.key);
  assert.deepEqual(keys1, ['p-0', 'code-0']);
  assert.deepEqual(keys2, ['p-0', 'code-0']);

  const mixed = parseRichTextBlocks('段一\n\n- 项\n\n1. 有序\n\n段二');
  assert.deepEqual(
    assignStableKeys(mixed, blockKeyPrefix).map((entry) => entry.key),
    ['p-0', 'ul-0', 'ol-0', 'p-1'],
  );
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
