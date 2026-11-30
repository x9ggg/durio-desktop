// 字面量输入必须原样交给宿主（见 literalInput.ts）。面板是 TSX，node --test 无法直接渲染，
// 这里按源码核对每个文本输入：除列明的自然语言输入外，都要展开 LITERAL 或关闭 spellcheck。
import { strict as assert } from 'node:assert';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { LITERAL } from './literalInput.ts';

const here = new URL('./', import.meta.url);
const panels = readdirSync(here)
  .filter((name) => name.endsWith('.tsx'))
  .map((name) => ({ name, source: readFileSync(new URL(name, here), 'utf8') }));

/** 自然语言输入：保留系统的拼写与替换。按文件和标签中一段独有文字认出。 */
const PROSE = [
  ['RunsPanel.tsx', 'placeholder="对 Pi 说一句话"'],
  ['VerificationPanel.tsx', '调整理由'],
  // biome-ignore lint/suspicious/noTemplateCurlyInString: asserts literal source-code pattern in VerificationPanel.tsx
  ['VerificationPanel.tsx', '${label}：${hint}'],
  ['RecoveryPanel.tsx', 'value={note}'],
] as const;

const textFields = panels.flatMap(({ name, source }) =>
  [...source.matchAll(/<(?:input|textarea)\b[\s\S]*?\/>/g)]
    .map((match) => ({ name, field: match[0] }))
    .filter(({ field }) => !/type="(?:checkbox|radio)"/.test(field)),
);
const isProse = ({ name, field }: { name: string; field: string }) =>
  PROSE.some(([file, mark]) => file === name && field.includes(mark));

test('LITERAL turns WebKit text checking off, which is what stops `--` becoming an em dash', () => {
  assert.deepEqual(LITERAL, { autoCapitalize: 'off', autoCorrect: 'off', spellCheck: false });
});

test('every literal text field (command, path, name, pattern) opts out of macOS text substitution; only prose keeps it', () => {
  for (const [file, mark] of PROSE) {
    assert.equal(
      textFields.filter((f) => f.name === file && f.field.includes(mark)).length,
      1,
      `${file} 找不到自然语言输入 ${mark}`,
    );
  }
  const unprotected = textFields
    .filter((f) => !isProse(f))
    .filter(({ field }) => !field.includes('{...LITERAL}') && !field.includes('spellCheck={false}'))
    .map(({ name, field }) => `${name}: ${/aria-label=(\S+)/.exec(field)?.[1] ?? field}`);
  assert.deepEqual(unprotected, [], '这些字面量输入未关闭 spellcheck，WebKit 会把 -- 替换成破折号');
  for (const { name, source } of panels.filter(({ source }) => source.includes('{...LITERAL}'))) {
    assert.ok(source.includes("import { LITERAL } from './literalInput.ts';"), `${name} 的 LITERAL 不是共享的那一份`);
  }
});
