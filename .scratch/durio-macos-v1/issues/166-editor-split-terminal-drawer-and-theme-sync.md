# 166：分栏文件树／Monaco 编辑器／状态栏、终端抽屉与双主题同步

ID: 166
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-04 用户接受）
Assignee: none
Blocked by: 163
Parent: 161
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-04 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 171db2df6
Updated: 2026-12-04（用户接受并快进合入 main）

父规格：[161：桌面前端 UI 壳层与设计稿对齐](161-desktop-ui-shell-alignment.md)（Wave 3，与 [164](164-shared-run-host-and-project-session-tree.md)、[167](167-standalone-settings-project-and-history-views.md) 并行；零 Rust／协议／Schema 变更）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`FileTree`、`CodeEditor`、`SearchResults`、`TerminalPanel`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)（文件级审阅、外部修改三选一、监听只读状态）、[票 22 Answer](22-project-workbench.md#answer)、[票 28 Answer](28-workbench-prototype-round-2.md#answer) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

将原 `App.tsx` 中竖向堆叠的 `FilesPanel`、`EditorPanel`（固定 `420px` 高）与 `TerminalPanel` 收拢为对齐原型 20／28 的两个可折叠工作台分栏：**右侧分栏文件树（`236px`）＋自适应满高 Monaco 编辑器（`minmax(0, 1.25fr)`）与底部状态栏**，以及**底部可折叠限高终端抽屉**；修复 `EditorPanel` 隐藏恢复后的首帧尺寸重排与 `TerminalPanel` 隐藏容器提前 `term.open()` 隐患，并把票 162 的 Custard／Husk 双主题热切换接入 Monaco（含普通编辑器与 Diff 编辑器）与 xterm。

## Blocked by

- [163：macOS Overlay 满屏壳层、五页路由与常驻门禁](163-macos-overlay-shell-routing-and-global-gates.md)

## Scope & Implementation Contracts

- **分栏文件树与搜索替换（`236px`，保留 `FilesPanel.tsx` 宿主）**：
  - 承接 `FilesPanel` 全部既有能力：多根工作目录树、懒加载、Git 状态字母徽标与嵌套仓库标识、右键菜单、`⌘`/`⇧` 多选批量移动与移到废纸篓、同根拖放与无鼠标「移动到…」目录选择、「设为当前工作目录」（保留 `workspaceManagementView.test.ts` 断言）、添加到上下文，以及内层双 Tab「文件树」／「搜索与替换」（含全局替换与撤销替换两段式预览／执行／暂缓提示）。
  - 在 `900px` 窄窗口下支持文件树独立折叠或临时展开，避免压扁编辑器与对话流。
  - 保留 `QuickOpenDialog` 的 `data-quick-open-dialog="true"` 与 `⌘P`／`⌘⇧P` 快捷键分发契约；通过 QuickOpen 打开文件时自动展开编辑器分栏。
- **自适应满高 Monaco 编辑器与状态栏（`minmax(0, 1.25fr)`，保留 `EditorPanel.tsx` 宿主）**：
  - 彻底移除 `EditorPanel.tsx:671` 的固定 `h-[420px]`，由壳层赋予可计算剩余高度与 `flex-1 min-h-0 min-w-0`，使普通编辑器与并排外部修改 `Compare` Diff 编辑器均自然填满可用高度。
  - **顶栏、审阅与原型 28 修订对齐**：顶部标签条保留按项目隔离、脏点、只读/已删除标示与关闭按钮；路径面包屑栏展示所属 Workspace 与相对路径；外部修改三选一（保留并比较／用磁盘版本替换／另存为）、草稿恢复条与合并冲突 `ConflictTools` 全部保留且视觉对齐 `src/ui/`；文件审阅严格遵循原型 28（文件级接受/拒绝，不出现原型 20 的逐 hunk 接受/拒绝按钮）。
  - **底部编辑器状态栏**：展示当前光标行列（如可用）、编码、行尾（`LF`/`CRLF`，点击调用既有 `editor.toggleEol`）、语言模式、本地诊断计数（点击展开/聚焦诊断列表或跳验证）及只读外部修改监听状态（`syncView`，严守原型 28 不改回开关）。
  - **实例保活、尺寸恢复与热切换主题**：
    - 路由切换、主题切换与窗口断点变化绝不更换 `MonacoView` `key`，确保不重建编辑器实例、不丢未保存草稿、不清空撤销栈与选区；
    - 当编辑器分栏从 `hidden` 恢复可见且容器实测宽高均大于 0 后，主动对原 Monaco 实例（普通与 diff）调用一次 `layout()`，防止隐藏期间缩放窗口导致首帧尺寸过期；
    - 接入票 162 的 `durio-light`／`durio-dark` 主题，随有效主题原位 `setTheme`（含 `DiffView`）。
- **底部可折叠终端抽屉（保留 `TerminalPanel.tsx` 宿主）**：
  - 承接 `TerminalPanel` 全部能力：按 Workspace 分组的终端列表、跨项目活跃终端提示与定位、PTY 与管道 stdin 输入、Dev Server 检测与浏览器打开、后台作业保留与停止、`droppedNotice` 与 `onDropped:`（守住 `terminalView.test.ts` 静态断言）。
  - 对齐原型 20 双栏终端抽屉排版（限高独立滚动，如 `280–300px`，左侧 `240px` 终端会话列表＋右侧命令栏与输出视口，支持折叠/展开与重启/停止/清空按钮）。
  - **延迟 `term.open()` 与固定两档网格契约**：
    - 延续 `TerminalPanel.tsx:48` 与 `terminalView.ts:531` 既有两档固定网格（`80×24`／`120×32`）配合限高可滚动视口，本轮不引入无 `@xterm/addon-fit` 的脆弱自算字宽动态 PTY resize；
    - 严格遵守 xterm 官方 `open()` 契约：仅当抽屉处于可见状态且终端父容器具备非零宽高时才首次执行 `term.open(container)`；一旦 `open` 后，抽屉折叠或切换路由均以 `hidden` 保活，同一 `instanceId` 绝不重复订阅 `EVENT_TERMINAL_OUTPUT` 或重放输出；
    - 接入票 162 的 Custard／Husk xterm 调色板，原位更新 `term.options.theme`（去除写死 `bg-black`），同时保留本地 `Geist Mono` 与 `liga: 0`。

## Acceptance Criteria

- [x] `EditorPanel.tsx` 不再写死 `h-[420px]`；隐藏编辑器期间缩放窗口再展开时，Monaco 普通与 Diff 实例首帧尺寸准确且不丢草稿、撤销栈与选区；底部状态栏正确展示行尾（可切换）、语言、诊断计数与只读监听状态。
- [x] `TerminalPanel.tsx` 在抽屉折叠状态下启动或新建终端时不触发零尺寸 `term.open()`；首次展开可见后正常 `open`，后续折叠/切页/再展开期间后台持续输出无丢失、无重复行；两档（`80×24`／`120×32`）在限高抽屉内可完整滚看；`terminalView.test.ts` 原样通过。
- [x] 在 Custard（亮）与 Husk（暗）间切换主题时，Monaco 普通/Diff 编辑器与 xterm 原位热更新配色且不重建实例、不丢内容。
- [x] `FilesPanel.tsx` 在 `236px` 分栏与 `900px` 窄口临时折叠模式下保留全部多选、拖放/无鼠标移动、全局替换撤销、Git 字母与「设为当前工作目录」（`workspaceManagementView.test.ts` 原样通过）。
- [x] 既有 51 个 `*View.ts` 与后端零改动，完整 `pnpm check` exit 0，既有 2,680 条用例零回退。

## Comments

- 2026-12-02：从[父规格 161](161-desktop-ui-shell-alignment.md)拆出（Wave 3，Blocked by `163`，与 `164`/`167` 并行），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-03，Wave 3 实现、合并与壳层接线（分支 `ticket/166-editor-split-terminal-drawer-theme` @ `49108bd12` [有序提交 `638be6f73`／`9ad80a9f6`／`49108bd12`]，合并提交 `a8c46f605`，Wave 3 统一接线提交 `ba140b9c1`，零后端／协议／Schema／runtime 依赖改动，待用户接受）：新增 `apps/desktop/src/editor/`（`editorLifecycle.ts`、`monacoHost.ts`、`editorTerminal.css`）与 `apps/desktop/src/terminal/terminalLifecycle.ts`；将 `EditorPanel.tsx` 移除固定 `h-[420px]`/`h-[320px]` 升级为自适应满高、路径面包屑、底部状态栏（可切 LF/CRLF、可展开诊断与验证跳转、只读监听状态）、稳定 `MonacoView` 身份与隐藏恢复 `layout()` 及 Custard/Husk 热切换；`DiffView.tsx` 接入双主题与尺寸恢复并守住原型 28 仅 hunk 导航；`FilesPanel.tsx` 对齐 `236px` 分栏与窄口折叠；`TerminalPanel.tsx` 升级双栏抽屉、可见非零延迟 `term.open()` 与隐藏保活、固定 `80×24`/`120×32` 及 Custard/Husk xterm 配色；并在 `App.tsx`／`styles.css` 去除外层 padding 包装与外层滚动条、接通 `visible`/`isCompact`/`onCollapse`/`onOpenVerification`。证据目录 `.scratch/checks/166/`：`editor-lifecycle-{red,green,baseline}/receipt.json`、`terminal-lifecycle-{red,green,baseline}/receipt.json`、`panel-contracts-{red,green}/receipt.json`、手动变异 `mutant-terminal-reappear/receipt.json`（`report-mutant-terminal-reappear.json` `KILLED`）与 `mutant-editor-reset/receipt.json`（`report-mutant-editor-reset.json` `KILLED`）。质量度量：`crapper --threshold 10` 全过（20/20 函数 100.0% 覆盖，最高 CRAP 9.0）；`dryer --threshold 0.8` 报 0 处重复；`mutator --timeout-factor 3` 击杀 `terminalLifecycle.ts` 17/18（仅余 1 处防御性可选链）与 `editorLifecycle.ts` 全部逻辑位点，另 2 处手动变异经 `pnpm check:evidence compare` 验证 `KILLED`。`int/desktop-ui-shell-161` 接线后完整 `pnpm check` exit 0（**2,742 通过** [Desktop TS 908、Gateway TS 65、Fixtures 155、Rust workspace 1,614]／0 失败／26 ignored），受禁边界 diff 为空（`apps/desktop/src-tauri/` 仅改动票 163 的 2 份 JSON）。保持 `Status: ready-for-agent`、`State: open（已实现于 int/desktop-ui-shell-161，待用户接受）`；未推送、未写 GitHub。
- 2026-12-04，本地接受与结案：用户按选项 1 整批接受规格 `161`（`162`–`169`，最终产品候选 `464d03847`），本票正式置为本地 `closed`／`completed` 并随 `int/desktop-ui-shell-161` 快进合入 `main`；未推送、未写 GitHub。
