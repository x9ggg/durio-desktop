// 等宽字面量（命令、路径、终端输出）要按字符逐格显示。打包的 Geist Mono 1.7 默认开 liga，把 `--` 换成
// 一格宽、墨迹伸进前一格的 hyphen_hyphen.liga，于是 `a -- b` 看起来是 `a-- b`。node --test 没有 WebKit，
// 不能断言渲染；这里核对关掉连字的唯一决定点：--font-mono 选中的打包字体的 @font-face。渲染证据见
// .scratch/durio-macos-v1/deliveries/fix-mono-dash-2026-11-09/ 的 WKWebView 测量。
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const css = (name: string) => readFileSync(new URL(name, import.meta.url), 'utf8');

test('the bundled code font face switches off ligatures, so `--` keeps two cells on every monospace surface', () => {
  const mono = /--font-mono:\s*([^;]+);/.exec(css('./tokens.css'))?.[1];
  const family = /^\s*["']([^"']+)["']/.exec(mono ?? '')?.[1];
  assert.equal(family, 'Geist Mono', `--font-mono 的首选字体不是打包的 Geist Mono：${mono}`);
  const faces = [...css('./styles.css').matchAll(/@font-face\s*\{([^}]*)\}/g)]
    .map((match) => match[1] ?? '')
    .filter((body) => new RegExp(`font-family:\\s*["']${family}["']`).test(body));
  assert.equal(faces.length, 1, `styles.css 应有且只有一个 ${family} 的 @font-face`);
  assert.match(
    faces[0] ?? '',
    /font-feature-settings:\s*["']liga["']\s+(?:0|off)\s*;/,
    `${family} 的 @font-face 未关闭 liga，WebKit 会把 -- 画成一格的连字`,
  );
});
