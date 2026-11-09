// 终端面板的文本输入必须原样交给宿主：macOS WKWebView 只在元素 spellcheck 为 false 时跳过
// 智能破折号／引号与自动更正（WebCore Editor::isSpellCheckingEnabledFor），否则 `--` 会被改成「—」。
// TerminalPanel.tsx 是 TSX，node --test 无法直接渲染，这里按源码核对每个文本输入的属性。
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const source = readFileSync(new URL('./TerminalPanel.tsx', import.meta.url), 'utf8');

test('every text field of the terminal panel opts out of macOS text substitution, so `--` is sent as typed', () => {
  const fields = [...source.matchAll(/<input\b[\s\S]*?\/>/g)]
    .map((match) => match[0])
    .filter((field) => !field.includes('type="checkbox"'));
  const labels = fields.map((field) => /aria-label="([^"]+)"/.exec(field)?.[1]);
  assert.deepEqual(labels, ['终端命令', '开发服务器端口', '标准输入']);
  for (const field of fields) {
    assert.ok(field.includes('spellCheck={false}'), `${field} 未关闭 spellcheck，WebKit 会把 -- 替换成破折号`);
    assert.ok(field.includes('autoCorrect="off"'), `${field} 未关闭 autocorrect`);
    assert.ok(field.includes('autoCapitalize="off"'), `${field} 未关闭 autocapitalize`);
  }
});
