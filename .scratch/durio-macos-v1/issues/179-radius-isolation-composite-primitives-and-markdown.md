# 179：Tailwind 圆角隔离、Durio 复合设计组件库与离线受控轻量 Markdown

ID: 179
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 1 子票，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 1；全规格样式隔离、复合组件与轻量 Markdown 底座，**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`durio-bundle.css`、`durio-bundle.js`、`durio-tokens.css`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

在保持 `tokens.css`、`package.json`、`index.html` 与全部后端／协议零改动的前提下，一次性夯实全应用视觉与原语底座：① 在 `apps/desktop/src/styles.css` 彻底解除 `tokens.css` `--radius-*` 对 Tailwind v4 默认 `rounded-*` 工具类的胶囊放大污染，并集中迁入 `durio-bundle.css` 剩余全部在用复合 `.du-*` 样式规则（使后续并行波次无需争抢 `styles.css`）；② 在 `apps/desktop/src/ui/` 自建 TS strict 复合原语组件（`Select`、`Popover`、`CodeBlock`、`Table`、`DataTable`、`KeyValueGrid`、`StepList`、`StatList`、`CheckpointList`、`ResourceList`、`EventLine`、`ContextRing`）并补齐缺失 SVG 图标；③ 升级 `RunsPanel.tsx` 共享的 `Facts` 与 `SendGate` 为设计系统原语；④ 交付零第三方依赖、严守离线 CSP 且零 HTML 注入风险的受控轻量 Markdown 与代码块渲染器 `RichText`。

## Blocked by

None (can start immediately)

## Scope & Implementation Contracts

- **Tailwind v4 `--radius-*` 隔离与 `.du-*` 复合样式集中落地（`apps/desktop/src/styles.css`）**：
  - 严禁修改 `apps/desktop/src/tokens.css`（保持 `font.test.ts` 原样通过）。
  - 在 `styles.css` 的 `@theme` / `@theme inline` 层显式将 Tailwind 圆角变量（`--radius-xs`、`--radius-sm`、`--radius-md`、`--radius-lg`、`--radius-xl`、`--radius-2xl`）绑定为标准紧凑像素值（`2px`/`4px`/`6px`/`8px`/`12px`/`16px`），同时定义专用 Durio 设计圆角别名（或直接在 `.du-*` 选择器中定死 `8px` 控件圆角、`12px` 卡片圆角、`18px` 气泡与 `Composer` 圆角、`999px` 开关/搜索框/圆形 `.du-send` 圆角），消除 `rounded-md`/`rounded-lg` 在 `26px–36px` 控件上的胶囊失真；保持 `GitCommitBox.test.ts` 的 `--color-*` 契约与 `.monaco-editor .conflict-current/.conflict-incoming` 有效。
  - 一次性从 `durio-bundle.css` 迁入并对齐 Custard/Husk 双主题下的全部复合 `.du-*` 样式类：`SessionNav`（`.du-nav*`、`.du-side-foot`、`.du-badge`）、`ToolCall`/`ToolGroup`/`TurnFold`（`.du-tool*`、`.du-group*`、`.du-fold*`、`.du-line*`、`.du-out`）、`ChangeCard`/`ChangeList`（`.du-cc*`、`.du-changes`、`.du-change*`）、`PermissionPrompt`（`.du-perm*`）、`VerifyReport`（`.du-vr*`）、`StepList`/`StatList`/`ContextBreakdown`（`.du-steps`、`.du-step*`、`.du-stats`、`.du-stat*`、`.du-bar*`、`.du-ctx*`）、`RunBar` 弹出层（`.du-runbar-pop`、`.du-runbar-q*`）、`Composer` 发送/停止圆钮（`.du-send`、`.du-send-stop`）、`Select`（`.du-select`）、`Popover`（`.du-pop*`、`.du-mp-row*`）、`Table`/`DataTable`（`.du-table`、`.du-dt*`）、`RequestDetail`（`.du-obs*`、`.du-rd*`、`.du-kv2*`、`.du-pm*`、`.du-wf*`）、`CodeBlock`（`.du-codeblock*`、`.du-code`）、`CheckpointList`（`.du-cp*`）、`CommitBox`（`.du-commit*`）、`ConflictView`（`.du-cf*`）、`QuickOpen`（`.du-qo*`）、`SearchResults`（`.du-sres*`）、`ResourceList`（`.du-reslist*`、`.du-res*`）与 `EventLine`（`.du-event*`），并补全 `:focus-visible` 与 `prefers-reduced-motion: reduce` 规则。
- **扩展 `apps/desktop/src/ui/` 复合组件库与图标表（React 19 + TS strict，零 `any`）**：
  - 核对并补齐 `apps/desktop/src/ui/icons.ts`：确保 `braces`、`commit`、`merge`、`sparkle`、`book`、`more`（水平三点菜单图标）等设计稿 SVG 路径齐备。
  - 新增并导出可复用复合原语（所有含字面量输入的控件默认带 `{...LITERAL}`）：
    - `Select`（`.du-select` 包装原生 `<select>` + 右侧 `chevron-down` 图标，保留原生 AX 与 cmux 像素点击兼容，强制可读 `aria-label`）；
    - `Popover` / `ActionMenu`（`.du-pop` 浮层容器与 `.du-mp-row` `role="menu"`/`role="menuitem"` 列表，支持上下方向键、`Home`/`End`、`Esc` 关闭并精确归还触发按钮焦点、点击外部关闭）；
    - `CodeBlock`（`.du-codeblock` 含头部语言/标题栏、一键复制 `IconButton` 与 `<pre>` 滚动区）；
    - `Table`（`.du-table`）与 `DataTable`（`.du-dt-wrap` + `.du-dt`，支持可选勾选列、行点击与键盘 `Enter`/`Space` 选择、`.du-dt-on` 高亮、数值列 `.du-num` `tabular-nums` 及可选摘要副行）；
    - `KeyValueGrid`（`.du-kv2` `<dl>` 双列键值表，支持等宽与常规字体模式）；
    - `StepList`（`.du-steps`）、`StatList`（`.du-stats` 含比率条与分隔线）、`CheckpointList`（`.du-cp` 时间轴条目）、`ResourceList`（`.du-reslist` 含展开子区与右侧控制位）、`EventLine`（`.du-event`）与 `ContextRing`（`.du-ring`）。
  - 同步升级 `apps/desktop/src/RunsPanel.tsx` 中的共享 `Facts`（内部委托 `.du-kv2`）与 `SendGate`（采用 `.du-notice` / `Button` 规范样式，保留全部 `role="alertdialog"`、`aria-label="未保存的文件"` 与三选回调契约），使全仓现有引用点当即受益且无死代码。
- **离线受控轻量 Markdown 渲染器（`apps/desktop/src/ui/RichText.tsx` + `richTextModel.ts`，Q6 选项 A）**：
  - 编写纯函数解析器 `parseRichTextBlocks(source: string)`：仅解析空行段落、无序列表（`- ` / `* `）、有序列表（`1. `）、围栏代码块（` ```lang ... ``` `，流式未闭合围栏平稳按代码块渲染）以及行内 `**加粗**` 与 `` `code` ``（`.du-code`）。
  - **安全铁律**：100% 通过 React 元素与纯文本节点输出，严禁使用 `dangerouslySetInnerHTML`，严禁把 `<script>`/`<img onerror>`/`<iframe>`/原始 HTML 标签或 `javascript:`/`http(s):` 自动渲染为可执行/外链节点（原始 HTML 字符必须按字面量文本原样可见）。
  - `RichText` 组件支持围栏代码块经 `CodeBlock` 独立一键复制，以及可选的整段原始文本一键复制动作。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/`、`apps/desktop/package.json`、`apps/desktop/index.html` 与 `apps/desktop/src/tokens.css` 零改动；`font.test.ts`、`GitCommitBox.test.ts`、`literalInput.test.ts` 原样通过。
- [ ] `styles.css` 完成 Tailwind `--radius-*` 与 Durio `.du-*` 圆角解耦，样式断言测试验证 Tailwind `rounded-md`/`rounded-lg` 不再指向 `12px`/`18px`，而 `.du-btn`/`.du-field-box`/`.du-select` 保持 `var(--radius-sm)`（`8px`）、卡片 `12px`、`.du-composer` `18px`、`.du-send` `999px`。
- [ ] 新增 `ui` 单元测试全面覆盖 `Popover`/`ActionMenu` 键盘导航与 `Esc` 回焦、`DataTable` 选择与键盘激活、`Select`/`StatList`/`StepList`/`CheckpointList`/`ResourceList`/`CodeBlock` 渲染结构与无障碍属性，以及 `RunsPanel.tsx` `Facts`/`SendGate` 升级后的兼容性。
- [ ] 新增 `richTextModel.test.ts` 覆盖段落、有序/无序列表、行内代码、加粗、闭合与流式未闭合三反引号代码块、嵌套边界，以及 `<script>`/`<img src=x onerror=...>`/原始 HTML 标签 100% 原样转义为纯文本的安全回归测试。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异验证 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0（既有 2,979 条通过用例零回退）。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 1，无前置阻塞），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
