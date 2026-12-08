# 183：设置页内嵌面板去套娃与 SettingRow 化、独立项目／历史页及全局弹窗对齐

ID: 183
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

父规格：[178：桌面前端内层组件、交互密度与设计稿全量精修对齐](178-desktop-ui-inner-components-and-design-alignment.md)（Wave 3，与 [181](181-chat-stream-folding-runbar-pop-and-single-bar-composer.md)、[182](182-filetree-pop-menu-editor-bars-and-terminal-drawer.md) 文件正交并行；**零后端／零协议／零 Schema／零新增 runtime 依赖改动**）。依据：[一轮原型](../prototypes/20-workbench-interaction/README.md)（`SettingsNav`、`SettingsSection`、`SettingRow`、`ResourceList`、`TextField`、`Select`、`Switch`、`Table`、`Dialog`）、[二轮原型](../prototypes/28-workbench-interaction/README.md)（备份恢复／启动与执行边界／损坏恢复／只读快捷键）与 2026-12-08 Q13.2 裁定。

## What to build

彻底消除独立设置页（`SettingsView`）与独立项目页／历史搜索页／全局模态框中的早期「卡片套卡片」与胶囊输入框视觉割裂：① 拆掉 `ModelServicePanel`、`PriceBookPanel`、`GlobalInstructionsPanel`、`ToolchainPanel`、`DataManagementPanel`、`GatewayPanel` 与 `StartupPanel` 外层的旧 `rounded-xl border p-5` 套娃框与散装原生输入框，全部重绘为 `SettingsSection`（`.du-sset` / `.du-sset-card`）+ `SettingRow`（`.du-srow`）/ `ResourceList`（`.du-reslist`）/ `TextField`（`.du-field-box`）/ `Select`（`.du-select`）/ `Switch`（`.du-switch`）/ `Table`（`.du-table`）；② 将独立项目页 `ProjectPage` 与独立历史搜索页 `HistorySearchPanel` 内层卡片、筛选栏与危险区全面对齐 `920px` `.du-page` 排版语言；③ 将 `CloneDialog`、`QuitPanel` 与 `StartupRecoveryPanel` 统一对齐设计稿 `.du-dialog` 模态弹窗与键值清单规范。

## Blocked by

- [180：TitleBar 五动作收敛、左侧 SessionNav 单行树与「归档项目」正名及扁平横幅](180-titlebar-session-nav-and-flat-banners.md)

## Scope & Implementation Contracts

- **文件所有权范围（与同波次 `181`、`182` 完全不交叠）**：`apps/desktop/src/settings/*`、`apps/desktop/src/ModelServicePanel.tsx`、`apps/desktop/src/PriceBookPanel.tsx`、`apps/desktop/src/GlobalInstructionsPanel.tsx`、`apps/desktop/src/ToolchainPanel.tsx`、`apps/desktop/src/DataManagementPanel.tsx`、`apps/desktop/src/GatewayPanel.tsx`、`apps/desktop/src/StartupPanel.tsx`、`apps/desktop/src/ProjectPage.tsx`、`apps/desktop/src/HistorySearchPanel.tsx`、`apps/desktop/src/CloneDialog.tsx`、`apps/desktop/src/QuitPanel.tsx`、`apps/desktop/src/StartupRecoveryPanel.tsx`（及对应 `*View.ts` 展示辅助与 `settings/settings.test.ts`、`settings/viewsAlignment.test.ts`、`projectIdentificationView.test.ts`）。
- **设置页 6 张内嵌面板去套娃与 `SettingRow` / `ResourceList` 化（Q13.2）**：
  - 严禁在 `SettingsSection`（`.du-sset-card`）内部再嵌套一层旧 `rounded-xl border border-line bg-raised p-5` 大卡片；每个设置子页直接由 1–N 个平级 `SettingsSection` 组成：
    1. **模型服务与价格表（`ModelServicePanel` + `PriceBookPanel`）**：当前选用的服务修订、钥匙串凭证可用性与启用状态采用 `SettingRow` / `ResourceList` + `StatusDot` + `Button`（`停用`、`撤销授权并停止相关 Run`、`删除配置`）展示；服务名称、上游端点地址、`model ID`、凭证引用名与凭证输入全部采用 `#179` 规范 `TextField`（`8px` `.du-field-box` + 等宽 `.du-field-mono`，杜绝胶囊圆角）；价格簿历史修订与新增单价表单拆为紧随其后的独立 `SettingsSection`（采用 `.du-table` + `TextField`/`Select`）。
    2. **全局指令（`GlobalInstructionsPanel`）**：启用开关采用 `SettingRow` + `Switch`（`.du-switch`），指令编辑区采用多行 `TextField`（`.du-field-multi`）+ 底部 UTF-8 字节与 `≈` token 估算栏，已知秘密拦截提示采用 `.du-notice-warn`/`.du-notice-err`；保留与项目说明文件／规则文件／工作目录权限规则的四项术语区分表。
    3. **工具链（`ToolchainPanel`）**：扫描发现的工具链资源与已登记只读路径采用 `ResourceList`（`.du-reslist` 图标框 + 等宽路径 + 准入状态 `Tag` + 右侧登记/移除控制）与顶部「重新扫描」操作行呈现。
    4. **数据与备份（`DataManagementPanel`）**：存储完整性检查、完整备份创建（附票 28 包含／不包含 `.du-kv2` 说明：不含系统凭证、Provider 私有状态与 Workspace 源码）及备份恢复预览（移旁保留＋撤权与清除账本重放统计）分别组织为清晰 `SettingsSection` + `SettingRow` + `.du-kv2` + `.du-notice`。
    5. **网关与启动诊断（`GatewayPanel` + `StartupPanel` + `DiagnosticsExport`）**：五步启动序列（单实例、数据目录与迁移、隔离自检、Gateway、工具链）采用设计稿 `.du-table` 诊断表＋`StatusDot` 呈现，Gateway 连接/重连与脱敏诊断包导出采用 `SettingRow` 承载。
    6. **外观与快捷键**：外观分组维持三态主题 `Segmented` 与 `#173` 同时运行上限（`1–4`）`Segmented`；只读快捷键分组采用 `SettingsSection` + `.du-srow` + `.du-kbd` 键帽展示。
- **独立项目页与独立历史搜索页对齐（`ProjectPage.tsx` + `HistorySearchPanel.tsx`，Q13.2）**：
  - `ProjectPage`：套用 `920px` `.du-page` 头部（`.du-page-h` 项目标题、工作目录数 `Tag`、监听状态 `StatusDot`、重命名与重新识别按钮）；`项目识别` 分节用 `.du-sset-card` + `.du-kv2` 呈现各工作目录语言/框架/包管理器/Git 远端与来源文件；`验证命令` 分节保留 `data-section="verification"` 单行跳转卡片（不挂第二套 `VerificationPanel`）；`说明文件与规则` 及 `工作目录管理`（含 **`设为当前目录`**、重新定位、添加目录与软移除）改用 `ResourceList`（`.du-reslist`）与 `Switch`；`危险区与彻底清除` 采用 `.du-sset-card` 红色警示描边与 `SettingRow`（守住 `projectIdentificationView.test.ts` 与 `workspaceManagementView.test.ts`）。
  - `HistorySearchPanel`：采用 `920px` `.du-page` + `.du-filters`（`.du-search` 搜索框 + 范围/实体 `Segmented` 或 `Select`）+ 高密度命中列表（带 `.du-hl` 关键词高亮片段、来源 `Tag` 与点击跨项目直达目标 Run）。
- **全局模态框 `.du-dialog` 统一收口（`CloneDialog.tsx`、`QuitPanel.tsx`、`StartupRecoveryPanel.tsx`，Q13.2）**：
  - `CloneDialog`：统一使用 `<Dialog>`（`.du-dialog`）+ `TextField`（仓库 URL、父目录、目标文件夹名）+ 实时进度 `.du-notice` 与取消清理反馈，保持 `Esc` 关闭精确归还触发焦点。
  - `QuitPanel`：统一使用 `.du-dialog` 排版呈现活跃 Run、`#172` 暂停态、`#173` 排队项、终端、`#176` 独立后台作业与未保存缓冲的退出协调清单（`.du-reslist-dense`）及操作底栏。
  - `StartupRecoveryPanel`：在无工作台满屏居中壳层内采用 `.du-dialog` / `.du-sset-card` 规范卡片，清晰区分 `#171` 磁盘空间不足启动阻止（重试／导出诊断，绝不暴露新建空库）与 `#152` 核心库损坏移旁三选一恢复（从完整备份恢复／从迁移前快照恢复／明确确认新建空库 + 诊断包导出）。

## Acceptance Criteria

- [ ] `crates/`、`packages/`、`apps/desktop/src-tauri/` 与 `apps/desktop/package.json` 零改动；`projectIdentificationView.test.ts`、`workspaceManagementView.test.ts`、`literalInput.test.ts` 全绿。
- [ ] `SettingsView` 全部 7 个分组均无「`.du-sset-card` 内再套旧 `rounded-xl border p-5` 卡片」的套娃结构，所有文本输入框均为 `8px` `.du-field-box`（零胶囊失真），模型服务保存/停用/撤权/删配、价格表新增、全局指令秘密拦截、工具链扫描登记、完整备份创建与恢复预览、启动五步表与诊断导出全部行为测试无回退通过。
- [ ] `ProjectPage` 与 `HistorySearchPanel` 对齐 `920px` `.du-page` 与 `ResourceList`/`.du-kv2`/`.du-filters` 结构，且项目页仍不挂载第二套 `VerificationPanel`。
- [ ] `CloneDialog`、`QuitPanel`（含暂停态与后台作业协调停止）、`StartupRecoveryPanel`（损坏三选一 vs 满盘阻止严格区分）全部采用 `.du-dialog` 规范并通过键盘 `Esc`／焦点与状态转换单测。
- [ ] 变更纯函数通过 `crapper --threshold 10`、`dryer --threshold 0.8` 0 重复、`mutator` 变异 `KILLED`，完整 `scripts/agent-checks/heavy.sh pnpm check` exit 0。

## Comments

- 2026-12-08：从[父规格 178](178-desktop-ui-inner-components-and-design-alignment.md)拆出（Wave 3 并行子票，Blocked by [180](180-titlebar-session-nav-and-flat-banners.md)），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
