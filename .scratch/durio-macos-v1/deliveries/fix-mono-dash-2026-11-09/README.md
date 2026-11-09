# 等宽字体 ` --` 显示粘连（76-final 票 64 原生步骤，候选 9c8d8c95）

## 结论

根因：打包的 Geist Mono 1.700 默认开 `liga`，把 `--` 换成单个 `hyphen_hyphen.liga`。这个字形只占一格（advance 600，与单个连字符相同），墨迹范围 x=-476..476，伸进前一格。所以 `a -- b` 中空格那一格被连字左半盖住，后面的文字整体左移一格，看起来就是 `a-- b`；`s--` 看起来像 `ṡ-`。存储字节和输出字节都是原样。

排除的候选：字体回退（WebKit 中 `document.fonts.check` 为 true，`hyphen` 由 Geist Mono 自己提供）；`letter-spacing`（未设置）；空白折叠（`a  b` 仍占 4 格）；`calt`（字体里没有这个特性）。

修复：在 `apps/desktop/src/styles.css` 的 Geist Mono `@font-face` 上加 `font-feature-settings: 'liga' 0`。凡是用这个字体的地方都会生效，包括 `font-mono`／`.code` 元素、输入框、xterm 和 Monaco（Monaco 默认 `fontLigatures: false`，本来就没受影响）。

## 证据

| 文件 | 内容 |
| --- | --- |
| `harfbuzz-shape.txt`（`harfbuzz-shape.py`） | 默认特性下 `--` 变成 `hyphen_hyphen.liga`；关掉 `liga` 后是两个 `hyphen` |
| `glyph-bounds.txt`（`glyph-bounds.py`） | 连字字形 advance 600，墨迹范围 -476..476 |
| `webkit-before.txt`／`webkit-after.txt`（`run-measure.sh`、`measure.swift`、`page.html`） | WKWebView 中逐字符的 range left（20px，每格 12px）。修复前 `a -- b` 为 `0,11,23,29,35,47`，两个连字符共占一格，最后一个字符落在第 4 格（应为第 5 格）；xterm DOM renderer 行同样如此。修复后每个字符各占一格（`…,23,35,47,59`） |

复现方法：`run-measure.sh <styles.css> <新工作目录>`。修复前的版本用 `git show 28b17475:apps/desktop/src/styles.css` 取得。

输入框的渲染没能用 `scrollWidth` 量出来，修复前后它都等于文字宽度加 22px，所以这一项没有采用。输入框只有原生截图作证（`76-final-2026-11-09/repair64/step2/7/8`），留给重签 A 的原生复核确认。

测试：`apps/desktop/src/font.test.ts` 只做静态核对，确认 `--font-mono` 的首选字体对应的唯一 `@font-face` 关掉了 `liga`。node 测试环境没有 WebKit，没法断言渲染结果；渲染层面的证明靠上面的 WKWebView 测量。RED、GREEN 和变异检查的记录在 `.scratch/checks/fix-mono-dash-20261109/`：

- `red`：修复前运行，TEST_FAILED，失败在预期的断言上。
- `green`：误在改动之前运行，TEST_FAILED，原样保留。
- `green-2`：修复后运行，PASS。
- `mutant-liga1`：把值改成 `'liga' 1`，测试失败，变异被杀死。
- `pnpm-check-1`：COMMAND_FAILED。测试文件触发 `noUncheckedIndexedAccess` 类型错误（`match[1]`／`faces[0]` 可能是 undefined）。改为 `?? ''` 后断言不变。
- `green-3`：用改好类型的测试文件重新运行，PASS。
- `pnpm-check-2`：修正后完整运行 `pnpm check`，COMMAND_FAILED。本树缺少 Codex sidecar，`scripts/tier-a` 的 20 项失败都是环境问题，不是业务失败。从 durio-p1-fix-r5-offline 做 APFS 克隆补齐 sidecar，`--verify-only` 通过。
- `hook-commit-05eea61a.log`：提交 05eea61a 时 pre-commit 运行完整 `pnpm check`，在 heavy.lock 下 PASS，exit 0。Rust 1122 通过、0 失败、26 忽略；desktop 424/424；scripts 142/142。

crapper 和 dryer 只分析 TS 函数，这次改动的产品代码只有 CSS，不适用；变异检查改为上面手工做的 `mutant-liga1`。

## 评审后追加（2026-11-09）

- 变异结论：用 `pnpm check:evidence compare` 对比 `green-2` 和 `mutant-liga1`，结果为 KILLED。配置在 `compare-liga1.json`，报告在 `compare-liga1-report.json`，killedBy 为原测试名，唯一的变更输入是 `apps/desktop/src/styles.css`。上面「变异被杀死」的判断以这份报告为依据。
- 测试改名为 `the Geist Mono @font-face that --font-mono selects declares font-feature-settings 'liga' 0`，只描述它实际核对的内容。元素级的 `'liga' 1` 不在核对范围内。`green-4` 用新名字运行，PASS。
- 改正 styles.css 的注释：Monaco 默认 `fontLigatures:false`，本来就没受影响，不是这次修复带来的变化。
