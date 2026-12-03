# 162：Durio UI 原语库、图标、Tokens 与三态主题底座

ID: 162
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: none
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 1；全规格视觉与主题底座，零 Rust／协议／Schema／runtime 依赖改动）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`durio-tokens.css`、`durio-bundle.css`、`durio-bundle.js`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[票 20 Answer](20-workbench-prototype.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

在零新增 runtime npm 依赖、零修改既有 51 个 `*View.ts` 与零修改后端的约束下，为桌面前端建立完整的 Durio 视觉设计系统底座：补全 `tokens.css` 到 Tailwind v4 `@theme inline` 的语义变量映射与布局工具样式；在 `apps/desktop/src/ui/` 自建 1:1 对齐原型 20 视觉语言的 React 19 + TS 原语组件库与精简 SVG 图标表；落地纯前端三态主题系统（跟随系统／淡黄 · Custard／夜 · Husk），含首绘前同步应用、有效主题解析、系统配色变化监听及 Monaco／xterm 双主题工厂；将 `literalInput.test.ts` 升级为递归扫描 `src/**/*.tsx` 防止子目录新输入漏检，并在当前可见入口中率先采用新原语与主题基线以证明可用。

## Blocked by

None (can start immediately)

## Scope & Implementation Contracts

- **Tokens 与 Tailwind v4 样式桥接**：
  - 保留 `apps/desktop/src/tokens.css` 暖羊皮纸 Custard（`:root` / `[data-theme="light"]`）与夜色 Husk（`@media (prefers-color-scheme: dark)` / `[data-theme="dark"]`）色板、`--font-mono` 起始 `'Geist Mono'` 与 `styles.css` 单一 `@font-face` + `font-feature-settings: 'liga' 0`（守住 `font.test.ts`）。
  - 补全 `apps/desktop/src/styles.css` 的 `@theme inline` 语义映射：除既有 14 色外，补齐 `--bg-sidebar`、`--bg-hover`、`--bg-selected`、`--bg-diff-add`、`--bg-diff-del`、`--line-strong`、`--durio-edge`、`--durio-soft`、`--husk`、`--focus-ring`、`--logo-*`、`--chart-*`、`--syn-*`、`--shadow-composer`、`--shadow-pop`、`--shadow-window` 与布局尺寸常量；保持 `GitCommitBox.test.ts` 对 `styles.css` `--color-*` 校验与 `.monaco-editor .conflict-current/.conflict-incoming` 有效。
  - 为图标按钮、焦点环（`3px` 可见 focus-visible ring）与 `prefers-reduced-motion: reduce` 定义统一基线样式。
- **自建 `apps/desktop/src/ui/` Durio 原语与图标库**：
  - 复刻原型 20 `durio-bundle.js` 中本专项真实使用的组件原语（严格 TS strict，零 `any`，不引入 Radix/lucide/shadcn）：`Icon`（46 个精简单色 SVG 路径表，覆盖侧栏、顶栏、文件树、编辑器、Git、终端、运行控制、追踪、设置与状态）、`Mark`（durio 标志）、`Button`、`IconButton`、`SelectChip`、`Segmented`、`SearchField`、`TextField`、`Switch`、`Tag`、`StatusDot`（含待审批空心橙环 `.du-ring-dot` 与状态文案配合，不单靠颜色表达）、`Notice`、`Dialog`（基于原生 `<dialog>` + `showModal()` + `::backdrop` + `Esc` 取消并归还触发焦点）、`EmptyState`、`StatTile`。
  - 原语库内所有文本输入组件默认展开共享 `LITERAL`（`import { LITERAL } from '../literalInput.ts'`），避免 WebKit 将 `--` 替换为破折号；所有纯图标按钮类型上强制要求可读 `aria-label`（或 `title` + `aria-label`）。
- **纯前端三态主题控制器与编辑器／终端主题工厂**：
  - 新增纯 TS 主题模块（如 `apps/desktop/src/theme/theme.ts`）：定义 `ThemePreference = 'system' | 'light' | 'dark'` 与 `EffectiveTheme = 'light' | 'dark'`；持久化于 `localStorage`（读取或写入异常安全回退 `'system'`）；`'light'`／`'dark'` 写入 `<html data-theme="...">`，`'system'` 移除 `data-theme` 覆盖并监听 `matchMedia('(prefers-color-scheme: dark)')` 变化。
  - 在 `apps/desktop/src/main.tsx` 调用 `createRoot(...).render(...)` **之前同步**调用主题初始化，避免首屏闪烁且绝不往 `index.html` 注入内联 `<script>`（严守 `script-src 'self'` CSP）。
  - 提供可选宿主窗口外观同步钩子（在 Tauri 环境下按需调用 `getCurrentWindow().setTheme('light' | 'dark' | null)`，`'system'` 传 `null`；缺权限或非 Tauri 环境安全降级不抛未捕获异常，实际 capability 授权由票 163 补齐）。
  - 提供 Monaco 主题注册与切换工厂（`durio-light` / `durio-dark`，对齐 `tokens.css` 的 `--bg-*`、`--fg-*`、`--syn-*`、`--bg-diff-*`，保证 `defineTheme` 只注册一次、切换原位 `setTheme`）与 xterm `ITheme` 工厂（对齐 Custard/Husk 背景、前景、光标、选区与 ANSI 16 色）。
- **递归 `literalInput.test.ts` 守卫与首屏落地验证**：
  - 将 `apps/desktop/src/literalInput.test.ts` 从仅扫顶层 `src/*.tsx` 升级为递归扫描 `src/**/*.tsx`，并按文件相对路径解析确认所有使用 `{...LITERAL}` 的组件均引用同一份 `apps/desktop/src/literalInput.ts`；保持既有 4 项自然语言 `PROSE` 白名单精确匹配。
  - 在现有可见界面入口（如顶部栏或通用按钮／状态组件）率先启用 `src/ui/` 原语与首绘前主题初始化，确保无死代码、无未使用导出。

## Acceptance Criteria

- [x] `apps/desktop/package.json` 零新增 runtime 依赖；`crates/`、`packages/`、`apps/desktop/src-tauri/` 与既有 51 个 `*View.ts` 零改动。
- [x] `styles.css` 补全原型 20 语义 Token 桥接且 `font.test.ts`、`GitCommitBox.test.ts` 原样通过；`index.html` 零内联 `<script>`。
- [x] `apps/desktop/src/ui/` 原语库与图标组件类型完备、通过 `tsc` 与 Biome `lint:ts`，所有纯图标按钮强制携带可读 `aria-label`，原生 `<dialog>` 原语支持 `Esc` 取消与焦点返还。
- [x] 新增 Node 单元测试覆盖三态主题偏好读写、异常存储回退 `'system'`、有效主题随 `matchMedia` 变化、移除 `data-theme` 覆盖语义，以及 Monaco／xterm 双主题色板完整字段校验。
- [x] `literalInput.test.ts` 递归扫描 `src/**/*.tsx` 且对子目录中缺失 `{...LITERAL}` 的字面量输入可检出失败（经 RED/GREEN 验证），现有全部组件与新增 `src/ui/` 输入均通过。
- [x] 完整 `pnpm check` exit 0，既有 2,680 条用例零删除、零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 1，无前置阻塞），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 1 实现与合并（分支 `ticket/162-ui-primitives-theme` @ `d141c0647` [有序提交 `7e4a8a46d`／`8da784a74`／`d141c0647`]，合并提交 `4a470a455`，零后端／协议／Schema／runtime 依赖改动，待用户接受）：将 `literalInput.test.ts` 升级为递归 `src/**/*.tsx` 扫描与相对路径导入核查；落地 `apps/desktop/src/theme/` 纯前端三态主题底座、首绘前 `main.tsx` 同步初始化、Monaco／xterm 双主题工厂与 `styles.css` Tailwind v4 语义 Token 桥接；自建 `apps/desktop/src/ui/` 15 个 React 19 + TS strict Durio 原语与 46 个 SVG 图标并在 `App.tsx` 可见接入。证据目录 `.scratch/checks/162/`：`literal-recursive-{red,green}/receipt.json`、`theme-{red,green}/receipt.json`、`ui-{red,green}/receipt.json`、`mutant-theme-getstate/receipt.json`（`mutant-theme-getstate-compare.json` `KILLED`）与 `mutant-monaco-settheme/receipt.json`（`mutant-monaco-settheme-compare.json` `KILLED`）。质量度量：`crapper --threshold 10` 全过（32 个被测函数均 `< 10`，最高 `createThemeController = 9.0`；全部 TSX 组件 `CC <= 9`）；`dryer --threshold 0.8` 报 0 处重复；`mutator`（`monacoTheme.ts` 5/5、`dialogLifecycle.ts` 8/8、`theme.ts` 核心 24/24、`segmentedNav.ts` 非等价位点全杀，另 2 处手动 TS 对象字面量变异经 `pnpm check:evidence compare` 验证 `KILLED`）。`int/desktop-ui-shell-161` 合并树与 `d141c0647` 零差异，受禁边界 diff 为空，完整 `pnpm check` exit 0（**2,692 通过** [Desktop TS 858、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
