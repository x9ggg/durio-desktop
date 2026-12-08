# 180：TitleBar 五动作收敛、左侧 SessionNav 单行树与「归档项目」正名及扁平横幅

ID: 180
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 179
Parent: 178
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 从父规格 178 拆出为 Wave 2 子票，Blocked by 179，ready-for-agent，尚未批准实施）
Implementation baseline: 531fddd38
Updated: 2026-12-08

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 2，承接 [179](179-radius-isolation-composite-primitives-and-markdown.md) 复合原语底座；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`TitleBar`、`SessionNav`、`.du-notice-flat`）、[GLOSSARY.md](../../../GLOSSARY.md) 与 2026-12-08 Q4／Q5／Q7 裁定。

## What to build

将工作台外圈导航（`TitleBar`、全局顶栏下横幅 `GlobalBanners` 与左侧栏 `ProjectSidebar`）精准对齐设计稿高密度静音布局：① 精简 `TitleBar` 右侧工具栏为 5 个纯粹工作台动作（移除与侧栏重复的页面导航图标，编辑器图标改为 `braces`）；② 将核心库损坏、开发模式与 `#171` 磁盘满门禁横幅统一改为顶栏下通栏扁平 `.du-notice-flat`；③ 按设计稿 `SessionNav` 重构 `ProjectSidebar`，去掉每个项目下常驻平铺的 4 个胶囊按钮与双行路径块，改为 `34px` 单行项目行＋`.du-pop` 悬停/聚焦/右键菜单（并将项目归档操作按 [GLOSSARY.md](../../../GLOSSARY.md) 统一正名为「归档项目」）、缩进单行会话行（状态点／待处理空心橙环）与紧凑图标底栏（`追踪` 带待处理 `.du-badge` 圆环）。

## Blocked by

- [179：Tailwind 圆角隔离、Durio 复合设计组件库与离线受控轻量 Markdown](179-radius-isolation-composite-primitives-and-markdown.md)

## Scope & Implementation Contracts

- **文件所有权范围**：`apps/desktop/src/shell/TitleBar.tsx`、`apps/desktop/src/shell/GlobalBanners.tsx`、`apps/desktop/src/shell/shellConfig.test.ts`、`apps/desktop/src/ProjectSidebar.tsx`、`apps/desktop/src/runs/runs.css`、`apps/desktop/src/runs/sidebarFooter.ts`、`apps/desktop/src/projectView.ts`、`apps/desktop/src/projectView.test.ts`、`apps/desktop/src/runs/sidebarAndHost.test.ts`（及 `App.tsx` 中向 `TitleBar`/`ProjectSidebar` 传参的极薄接线）。
- **顶栏 5 动作收敛（`TitleBar.tsx`，Q7.1）**：
  - 右侧工具栏仅保留 5 个工作台级 `IconButton`：`新建会话`（`compose`）、`快速打开`（`search`，打开 `QuickOpen` 或历史检索入口，保持快捷键与无障碍标签清晰）、`切换终端抽屉`（`terminal`）、`切换编辑器分栏`（图标改为 `braces`）、`切换右侧栏`（`panel-right`）。
  - 移除顶栏右侧重复的 `项目页`、`追踪视图`、`设置` 按钮与分隔竖线；保留左侧 `78px` 红绿灯安全避让区、`sidebar` 展开/收起按钮、非 `workbench` 路由下的 `arrow-left`「返回工作台」按钮以及仅空白/标题区 `data-tauri-drag-region` 契约，同票更新 `shellConfig.test.ts`。
- **顶栏下全宽扁平通知槽（`GlobalBanners.tsx`，Q5.2）**：
  - `DevelopmentBanner`（仍严格受 `import.meta.env.DEV` 门控）、`StoreCorruptionBanner` 与 `#171` `StorageFullBanner` 全部切换为 `.du-notice.du-notice-flat` 扁平通栏样式（底部分隔线、无外圈圆角卡片边距、不挤压红绿灯），完整保留受影响卷明细、「重新检测」与「重启进入恢复」按钮及可读中文 `aria-label`。
- **左侧 `SessionNav` 单行树与「归档项目」术语正名（`ProjectSidebar.tsx` + `runs/runs.css` + `projectView.ts`，Q7.2）**：
  - **分组头**：精简为设计稿 `.du-nav-h.du-nav-h-row`（左侧 `项目`，右侧紧凑 `#` 快速切换、`克隆仓库`、`+` 打开文件夹 `IconButton`，均带明确中文 `aria-label` 与 `title`）。
  - **活动项目单行化**：每个项目渲染为 `34px` 单行 `.du-nav-row.du-nav-proj`（`chevron-down`/`chevron-right` + 置顶 `star` / 普通 `folder` 图标 + 单行省略项目名 + 折叠态运行/待确认圆点或目录不可用短警示标，完整工作目录路径摘要放入 `title` 悬停提示而不再常驻占第二行）；移除每个项目下方常驻平铺的 4 个按钮行，改为行尾悬停/键盘聚焦可见的 `⋯`（`more`）`IconButton` 及行右键菜单，弹出 `#179` 的 `.du-pop` `ActionMenu`，提供 `打开项目页`、`置顶`／`取消置顶`、`重命名`（触发原位单行 `TextField` 重命名，支持 `Enter` 提交、`Esc` 取消）、**`归档项目`**（严禁再写「从列表里移除」；点击后沿用既有 `ArchiveConfirmDialog` 活跃资源确认与归档流程）。
  - **当前项目会话子区单行化**：保留独立滚动容器（防长列表挤走其余项目与底栏）、顶部 `+ 新会话` 行与底部基于 `hasMore` 的 `.du-nav-more`「加载更早记录」；每条会话改为单行缩进 `.du-nav-row.du-nav-in`（`padding-left: 34px`，左侧 `20px` 绝对定位 `6px` 状态点或待审批/停止未决/异常 `8px` `.du-ring-dot` 空心橙环 + 单行标题；轮次数与状态说明放入 `title` 与 `aria-label`，不再拆成双行卡片；严守零 N+1 请求与 `contentClearedAt !== null` 标题同步清空契约）。
  - **已归档折叠区与紧凑底栏**：保留「已归档的项目与会话」折叠区（复用 `loadArchivedProjectRuns` / `archivedRunRow`，守住 `projectView.test.ts`）并以紧凑单行条目呈现恢复项目与活跃资源停止入口；侧栏底栏 `.du-side-foot` 改为设计稿紧凑 `IconButton` 栏（`设置` [`settings`]、`追踪` [`chart`/`activity`，当当前项目已加载状态存在待审批或停止未决时外包 `.du-badge` 显示 `.du-ring-dot` 空心橙环提示]、`历史搜索` [`search`]）+ 右侧 `.du-side-ver` 等宽版本号，零横向溢出。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动。
- [ ] `TitleBar` 右侧精确渲染 5 个工作台动作 `IconButton`（编辑器切换使用 `braces` 图标），非工作台路由可通过左侧返回按钮与侧栏回工作台；`GlobalBanners` 全部横幅采用 `.du-notice-flat` 且保留全部门禁交互。
- [ ] `ProjectSidebar` 活动项目与会话均收敛为单行 `SessionNav` 结构，不再常驻平铺 4 个项目操作按钮；键盘 `Tab` + `Enter` 打开 `⋯` `.du-pop` 菜单与右键菜单均可完整触发 `打开项目页`、`置顶/取消置顶`、`重命名` 与 **`归档项目`**，按 `Esc` 关闭菜单并精确归还焦点；全仓产品 UI 中不再出现把项目归档称作「从列表里移除」的文案。
- [ ] 侧栏会话归并、新会话空白态不丢草稿、`hasMore` 100-Run 翻页、A→B 切项目迟到回包隔离、内容清理后侧栏标题抹除、已归档区按项目读取（`projectView.test.ts`）与底栏 3 入口路由切换及 `.du-badge` 待处理指示全部有单元测试覆盖并绿灯通过。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 2，Blocked by [179](179-radius-isolation-composite-primitives-and-markdown.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
