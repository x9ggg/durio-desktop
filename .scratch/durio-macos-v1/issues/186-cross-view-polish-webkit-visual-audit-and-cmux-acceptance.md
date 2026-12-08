# 186：跨页命令落焦复核、Playwright WebKit 视觉／几何审计与 cmux 原生桌面验收

ID: 186
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 182, 183, 184, 185
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 5 收尾与双轨验收子票，Blocked by 182, 183, 184, 185，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 5 全规格收口、双轴评审整改与双轨视觉验收；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[票 169](169-webkit-layout-and-cmux-native-shell-acceptance.md)、[测试约定](../../../docs/agents/testing.md)、[子代理编排](../../../docs/agents/orchestration.md) 与 [本机环境](../../../docs/agents/environment.md)。

## What to build

在 Wave 1–4（[179](179-radius-isolation-composite-primitives-and-markdown.md)–[185](185-trace-observability-datatable-and-request-detail.md)）全部集成后，完成全仓残余散装调试样式清扫、23 条 `QuickOpen >` 命令跨页落焦与回焦终极复核，并执行严格分栏的**双轨视觉与几何验收**：① **轨道 A（Playwright WebKit 量化视觉与几何审计）**：在真实 WebKit 引擎下覆盖 4 视口、断点往返与 Custard/Husk 双主题，程序化核验圆角像素（杜绝胶囊失真）、单行树/无按钮墙、`.du-pop` 与 `.du-runbar-pop` 不越界、圆形 `.du-send`/`.du-send-stop` 切换、`RichText` Markdown 渲染与 XSS 零注入、`TraceView` `.du-dt`/`.du-rd` 及全部无障碍契约；② **轨道 B（cmux 原生 macOS `.app` 实机走查验收）**：在真实构建签名的 `durio.app` 上驱动走查全部页面与 `#170`–`#177` 生命周期交互、采集高清截图核验视觉还原度并闭环一切实测缺陷，出具完整交付与双轨验收报告。

## Blocked by

- [182：文件树按钮墙收纳与浮层菜单、编辑器顶栏合并／ConflictView 及终端抽屉单行化](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)
- [183：设置页内嵌面板去套娃与 SettingRow 化、独立项目／历史页及全局弹窗对齐](183-settings-de-nesting-project-history-and-global-dialogs.md)
- [184：右侧栏四标签页（改动／验证／过程／用量）与检查点时间轴组件级对齐](184-right-panel-four-tabs-design-system-alignment.md)
- [185：独立追踪页观测表格（StatTiles + DataTable）与右侧分段 RequestDetail 对齐](185-trace-observability-datatable-and-request-detail.md)

## Scope & Implementation Contracts

- **全仓视觉一致性清扫与 23 条命令落焦收口**：
  - 静态扫描 `apps/desktop/src/**/*.tsx`：清理合并缝隙中残留的旧调试卡片边框、未对齐圆角或硬编码非 Token 色值；核实产品 UI 中零「从列表里移除」（项目归档位）、零 `"对 Pi 说一句话"` 硬编码、零设置页套娃外框、零未实现 P3 占位项。
  - 逐条复核 `WORKBENCH_COMMAND_IDS` 全部 23 条工作台命令从任意五页（`workbench | settings | trace | project | history`）触发时的「切路由 → 展开目标分栏／内层 Tab／浮层 → DOM 就绪落焦 → `Esc` 精确归还触发元素焦点」闭环。
- **轨道 A — Playwright WebKit 量化视觉／几何／安全回归夹具（严禁用 Chromium 替代 WKWebView）**：
  - 在 `.scratch/checks/` 下扩展 Playwright WebKit 验收夹具（经 `pnpm check:evidence` 记录可复核回执，截图与 `measurements.json` 归档至 `~/Durio-artifacts/ui-design-178/webkit/` 并生成 `sha256.txt`），在 `900×640`、`1100×760`、`1280×820`、`1279↔1280` 往返及 `淡黄 · Custard` / `夜 · Husk` 双主题下强制断言：
    1. **圆角与控件几何精确度**：`TextField`（`.du-field-box`）、`Select`（`.du-select`）与 `.du-btn` 实测 `getComputedStyle(...).borderTopLeftRadius === '8px'`（杜绝 `12px`/`18px`/`999px` 胶囊回退）；标准卡片（`.du-sset-card`/`.du-cc`/`.du-vr`/`.du-dt-wrap`）为 `'12px'`；`.du-composer` 为 `'18px'`；`.du-send` 宽高精确 `32×32` 且圆角 `>= 999px`（正圆）。
    2. **高密度降噪与浮层边界**：`TitleBar` 右侧精确 5 个动作按钮；左侧活动项目行无常驻 4 按钮平铺行，点击 `⋯` 弹出的 `.du-pop` 菜单含 `归档项目` 且完整落在视口内；`FilesPanel` 无常驻 8 按钮平铺墙，`.du-pop` 菜单与 `600px` `.du-qo` 在 `900×640` 窄口下不越界、零整窗横滚（`scrollWidth <= clientWidth`）；`TerminalPanel` 左栏条目单行紧凑零多段溢出。
    3. **对话流、`RunBar` 与 `Composer` 联动**：`RichText` 正确渲染段落、列表、`.du-code`、`.du-codeblock` 一键复制，且注入 `<img src=x onerror=window.__xss=1>` / `<script>` 时 `window.__xss === undefined` 且 DOM 零 `<img>`/`<script>` 注入；`ToolGroup`/`TurnFold` 默认折叠常规已完成步骤而自动展开失败/重规划步骤；`FloatingRunBar` 主条单行 `<= 42px` 高，点击展开 `.du-runbar-pop` 上浮不越界；`ChatComposer` 单一底栏在活跃 Run 空输入下呈现 `.du-send-stop`、键入字符后切换为 `.du-send`。
    4. **独立页、右侧 4 Tab 与无障碍**：`SettingsView` 全部 7 分组零双层套娃卡片；`TraceView` 渲染 `.du-dt` 表格与 `440px` `.du-rd` 三分段详情（含 `durio:focus-tool-call` 自动切入 `上下文与工具` 分组落焦）；右侧栏 4 Tab 渲染 `.du-change`+`.du-cp`、`.du-vr`、`.du-steps`、`.du-stats`+`.du-ctx`；全页零无标签图标按钮、隐藏面板 `display: none` 且 80 次 `Tab` 零焦点泄漏、运行期 0 `pageerror` / 0 console error。
- **轨道 B — cmux 原生 macOS `.app` 实机视觉与交互验收**：
  - 通过 `scripts/agent-checks/heavy.sh` 构建并 ad-hoc deep-seal 真实 `durio.app`（注明非 Tier A Apple Development），在隔离短路径 `HOME` 下以 `open -n --env HOME=...` 启动，遵循 `docs/agents/orchestration.md` 界面快照约定在 cmux 下实机驱动核验并截图：
    - **S0/S1 顶栏、扁平横幅与单行 `SessionNav`**：原生红绿灯避让、5 图标顶栏、空白拖窗、侧栏单行项目行 `⋯` `.du-pop` 菜单（核验「归档项目」确认框、重命名、置顶、项目页跳转）、单行会话列表与紧凑底栏；
    - **S2 双主题（Custard / Husk）实机质感**：设置页外观切换（无套娃卡片、输入框 `8px` 圆角），核查主工作台、Monaco、xterm、表格与弹窗在双主题下的视觉统一；
    - **S3 对话流 `RichText`、`ToolGroup`、单行 `RunBar` 上浮队列与圆形 `.du-send`**：发起含代码块/列表回复与多工具步的合成 Run，核验轻量 Markdown 代码块复制、`ToolGroup`/`TurnFold` 折叠与 `.du-tool-body` 干净输出、活跃期空输入 `.du-send-stop` 与输入文字切 `.du-send` 提交追问、并发满时 `.du-runbar-pop` 上浮队列调序/取消；
    - **S4 右侧 4 Tab、文件树 `.du-pop`、编辑器与终端后台作业**：核验右侧 `改动`（`.du-change` + `.du-cp` 检查点时间轴 + 仓库 Git `.du-commit`）、`验证`（`.du-vr`）、`过程`（`.du-steps`）、`用量`（`.du-stats`）；展开文件树（`.du-pop` 菜单、`.du-sres` 替换预览、`600px` `.du-qo`）与编辑器（无冗余顶条、`⌘Z`/`⇧⌘Z` 保活）及终端抽屉（左栏单行 `.du-term-s`、右栏头部后台作业保留/挂起/恢复/停止）；
    - **S5 独立追踪页 `DataTable` + `RequestDetail`、项目页、历史页与干净退出**：从对话流或 Git 操作记录跳入追踪页核验 `.du-dt` 表格、双工作目录筛选、`.du-rd` 三分段切换与内容清理确认 `.du-dialog`；核验项目页、历史搜索页及 `⌘Q` `QuitPanel` `.du-dialog` 干净退出（零残留进程与 socket）。
  - 任何在轨道 A 或轨道 B 检出的视觉错位、文字裁切、圆角异常或焦点缺陷必须就地 TDD 闭环并复跑双轴 `code-review`（0 Blocking / 0 hard violations）。
  - 产出完整交付与双轨验收报告 `.scratch/durio-macos-v1/deliveries/178-desktop-ui-design-alignment/README.md`（WebKit 桩证据与 cmux 原生证据严格分栏登记，外部产物附完整 SHA-256 清单）。

## Acceptance Criteria

- [ ] 累计边界核查 `git diff 531fddd38...HEAD -- crates/ packages/ apps/desktop/src-tauri/ apps/desktop/package.json apps/desktop/index.html apps/desktop/src/tokens.css` 为空（`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19` 零变动）。
- [ ] 独立双轴 `code-review`（Standards 轴 + Spec 轴）终审均为 **0 Blocking / 0 hard violations**。
- [ ] 轨道 A（Playwright WebKit 多视口＋双主题量化视觉/几何/安全审计）全组 **PASS（0 缺陷）**，回执存于 `.scratch/checks/186/`，截图与测量清单存于 `~/Durio-artifacts/ui-design-178/webkit/` 且 `shasum -a 256 -c` 100% 通过。
- [ ] 轨道 B（cmux 原生 macOS `durio.app` S0–S5 实机视觉与交互走查）全项 **PASS**（或如实披露受阻未验证项并交用户裁定），截图与校验清单存于 `~/Durio-artifacts/ui-design-178/native/` 且 `shasum -a 256 -c` 100% 通过。
- [ ] 最终候选绑定确切产品 SHA 运行完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0，既有 2,979 条通过用例零删减、零回退，交付报告齐备可供用户检视接受。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 5 终审与双轨验收子票，Blocked by [182](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md)、[183](183-settings-de-nesting-project-history-and-global-dialogs.md)、[184](184-right-panel-four-tabs-design-system-alignment.md)、[185](185-trace-observability-datatable-and-request-detail.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
