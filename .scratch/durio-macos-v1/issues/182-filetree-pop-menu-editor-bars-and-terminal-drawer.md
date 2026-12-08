# 182：文件树按钮墙收纳与浮层菜单、编辑器顶栏合并／ConflictView 及终端抽屉单行化

ID: 182
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 180
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 3 并行子票，Blocked by 180，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 3，与 [181](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)、[183](183-settings-de-nesting-project-history-and-global-dialogs.md) 文件正交并行；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`FileTree`、`CodeEditor`、`ConflictView`、`QuickOpen`、`SearchResults`、`TerminalPanel`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)、[票 170](170-p2-execution-lifecycle-closing.md) 与 2026-12-08 Q12 裁定。

## What to build

将工作台右侧编辑分栏（`FilesPanel` + `EditorPanel` + `ConflictTools` + `QuickOpen`）与底部终端抽屉（`TerminalPanel`）全面去噪并对齐设计系统复合组件：① 移除 `FilesPanel` 顶部占 3 行的 8 个常驻平铺按钮墙，改为紧凑顶栏＋`28px` `.du-ft` 文件树行＋键盘与右键双可达的 `.du-pop` 浮层操作菜单，搜索与全局替换改用 `.du-sres`（`<del>`/`<ins>` 预览），`QuickOpen` 弹窗改用 `600px` `.du-qo`；② 移除 `EditorPanel` 标签栏上方冗余的「收起文件树 / × 收起编辑器」横条，对齐 `.du-ed-tabs`、`.du-ed-bar`（票 28 审阅/外部修改条）、`.du-cf`（`ConflictView`）与 `26px` `.du-ed-status` 状态栏，并将常驻 `HostGateDialog` / `CloseDialog` 对齐 `.du-dialog`；③ 将 `TerminalPanel` 左侧 `240px` 列表收成设计稿单行 `.du-term-s`，把 `#174/#176` 后台作业与开发服务器的授权长说明及挂起／恢复／按授权重启动作移至右栏 `.du-term-h` 顶栏与可折叠状态条。

## Blocked by

- [180：TitleBar 五动作收敛、左侧 SessionNav 单行树与「归档项目」正名及扁平横幅](180-titlebar-session-nav-and-flat-banners.md)

## Scope & Implementation Contracts

- **文件所有权范围（与同波次 `181`、`183` 完全不交叠）**：`apps/desktop/src/FilesPanel.tsx`、`apps/desktop/src/EditorPanel.tsx`、`apps/desktop/src/ConflictTools.tsx`、`apps/desktop/src/TerminalPanel.tsx`、`apps/desktop/src/editor/*`、`apps/desktop/src/terminal/*`、`apps/desktop/src/fileTreeView.ts`、`apps/desktop/src/terminalView.ts`、`apps/desktop/src/editor/panelContracts.test.ts`、`apps/desktop/src/terminalView.test.ts`（以及 `ShellLayout.tsx` 中文件树/编辑器分栏顶部的冗余横条移除，若横条位于 `ShellLayout.tsx` 则仅清理该编辑分栏内层顶条，不碰五页路由）。
- **文件树按钮墙收纳、`SearchResults` 与 `QuickOpen`（`FilesPanel.tsx`，Q12.1）**：
  - **紧凑顶栏（`.du-files-h`）**：仅保留 `文件` | `搜索` `Segmented` 切换、紧凑 `新建文件`／`新建文件夹`／`刷新` `IconButton`（及窄屏下收起文件树的 `IconButton`）；彻底删除原先常驻平铺的 8 按钮区。
  - **`.du-ft` 树行与 `.du-pop` 操作菜单**：文件树行采用 `28px` `.du-tree-row`（折叠箭头 + `folder`/`file` 图标 + 文件名 + `durio` 正在写入脉冲点 + 待审阅/嵌套仓库标记 + 右对齐等宽 Git 状态字母 `.du-ft-git`）；右键点击、行尾悬停/聚焦 `⋯` 按钮或键盘快捷菜单键打开 `#179` `.du-pop` 浮层菜单（`role="menu"`），完整承载 `新建文件`、`新建文件夹`、`重命名`、`移动到…`、`删除`／`移到废纸篓（N）`、`在访达中显示`、`复制路径`、`添加到上下文`（加入下一 Turn）以及多根下的 **`设为当前工作目录`**（保持 `workspaceManagementView.test.ts` 源码契约原样通过）；当 `⌘`/`⇧` 多选超过 1 项时，树顶仅浮现一条紧凑多选提示与批量操作入口。
  - **搜索与全局替换（`.du-sres`）**：搜索框采用 `.du-search` / `TextField`，命中列表改用设计稿 `.du-sres`（按文件折叠头 `.du-sres-f` + 命中计数胶囊 `.du-sres-n` + 等宽代码行 `.du-sres-i` 与行号 `.du-sres-ln`，替换预览用 `<del>` 与 `<ins>` 高亮展示替换前后差异，保留手动检查点与一键撤销最近替换）。
  - **`QuickOpen`（`.du-qo`）**：保持 `data-quick-open-dialog` 与原生 `<dialog>` 模态契约，界面结构全面切换为 `600px` `.du-qo`（`48px` `.du-qo-in` 搜索头含 `>` 命令／`#` 项目前缀徽标 `.du-qo-pre`、分组列表 `.du-qo-row` / `.du-qo-on`、底部 `.du-qo-f` `.du-kbd` 键盘提示栏）。
- **编辑器顶栏合并、`ConflictView` 与常驻门禁对齐（`EditorPanel.tsx` + `ConflictTools.tsx`，Q12.2）**：
  - 移除编辑器标签栏上方额外的「收起文件树 / × 收起编辑器」整行横条（编辑器开关由 `TitleBar` `braces` 按钮与命令管道控制，标签栏右侧保留紧凑打开路径输入开关与必要时的文件树展开图标钮）。
  - 标签栏对齐 `.du-ed-tabs` / `.du-ed-tab` / `.du-ed-tab-on`（脏文件以 `.du-ed-mod` 圆点与无障碍文本标示，关闭钮 `.du-ed-x`）；第二行 `.du-ed-bar` 承载路径面包屑 `.du-ed-crumb`、仅在 `dirty` 时醒目的保存按钮（干净态不渲染刺眼大黄块）、以及票 28 审阅栏（文件级 `接受此文件` / `拒绝此文件` 与 `.du-ed-hunk` `上一处` / `下一处` 导航，绝不恢复逐 hunk 接受/拒绝）；外部修改冲突条与草稿恢复条统一采用紧凑 `.du-notice-flat`。
  - `ConflictTools.tsx` 重绘为设计稿 `.du-cf`（`ConflictView`：冲突路径与块计数头部、`上一个`/`下一个` 导航、操作底栏 `采用当前` / `采用传入` / `两边都保留` / `标记已解决` / `让 durio 解决`）。
  - 常驻 `EditorGlobalGates`（`HostGateDialog` 宿主写入等待三选与 `CloseDialog` 未保存关闭确认）统一套用 `.du-dialog` 视觉结构；保持单一 Monaco 实例、隐藏恢复 `layout()`、`durio-light`/`durio-dark` 热切换与 `26px` `.du-ed-status` 状态栏不变（同步 `editor/panelContracts.test.ts`）。
- **终端抽屉左栏单行化与 `#174/#176` 后台作业头部移右（`TerminalPanel.tsx` + `terminalView.ts`，Q12.3）**：
  - **左侧 `240px` 会话列表**：彻底移除在左栏每个条目里堆叠 8–9 行开发服务器/后台作业授权段落与多排大按钮的写法；按 Workspace 分组标题 `.du-nav-h` 下仅渲染 `32px` 单行 `.du-term-s` / `.du-term-s-on`（状态点：运行中脉冲／已挂起暂停图标／失败红点 + 单行省略命令短名 + 紧凑 `Tag` [`后台作业` / `跨项目`] + 右对齐等宽短元数据 `.du-term-sm` [`:端口` 或 `exit N`]）。
  - **右侧主区头部（`.du-term-h`）与可折叠作业详情条**：将当前选中终端或独立 **后台作业（Background Job）** 的完整命令、实例与进程组信息、开发服务器就绪 URL 与 `在浏览器中打开`、`保留为后台作业`、`挂起`/`恢复运行`（`#174` 进程挂起）、`按作业授权重启`（`#174` 1:N 实例）、`停止`、`清空`/`网格档位 80×24 | 120×32`、`收起终端` 按钮全部组织在右栏 `.du-term-h` 顶栏与按需展开的紧凑信息条中；启动新终端表单采用紧凑 `.du-field-box`/`.du-select`/`Switch` 单行工具栏；完整保留 `droppedNotice` / `onDropped:`（守住 `terminalView.test.ts`）与首次可见非零面积延迟 `term.open()` 保活契约。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动；`workspaceManagementView.test.ts` 与 `terminalView.test.ts` 通过。
- [ ] `FilesPanel` 顶部不再渲染 8 按钮平铺墙；通过右键与纯键盘触发 `.du-pop` 菜单均可执行新建、重命名、移动、删除/批量移废纸篓、访达显示、复制路径、添加到上下文及 `设为当前工作目录`，`Esc` 关闭菜单并精确回焦；搜索替换以 `.du-sres` `<del>`/`<ins>` 展示预览；`QuickOpen` 采用 `.du-qo` 布局且 23 条命令与 `#` 项目切换正常。
- [ ] `EditorPanel` 移除冗余顶条，干净文件不显示刺眼黄色保存大胶囊，Monaco 保活、`layout()`、双主题、`⌘Z`/`⇧⌘Z`、外部修改三选、常驻 `HostGateDialog`、`ConflictTools` `.du-cf` 及票 28 审阅操作全部无回退通过。
- [ ] `TerminalPanel` 左栏所有会话均为紧凑单行 `.du-term-s`（零多段长文挤压），右栏 `.du-term-h` 完整承载开发服务打开、后台作业保留/挂起/恢复/重启/停止与两档网格切换，窄口 `900×640` 下零按钮裁切。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 3 并行子票，Blocked by [180](180-titlebar-session-nav-and-flat-banners.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
