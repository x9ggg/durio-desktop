# Git 操作面：状态、Diff、Commit、Branch、冲突检测与辅助解决的产品行为

ID: 41
Type: grilling
Status: open
Assignee: none
Blocked by: none
Parent: 01
GitHub: none
GitHub last known: not-created
Sync: pending
Updated: 2026-11-01

地图：[durio macOS 初版：产品与架构规格决策地图](../map.md)。导入依据与状态含义见 [来源说明](../IMPORT.md)；同步动作见 [同步清单](../SYNC.md)。

前置：无（[文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md) 与 [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md) 均已解决）。分期：P2。

## Question

原始需求第 4 项 Git 列出 11 条能力：状态、Diff、Commit、Branch 创建／切换、Rollback、自动 Checkpoint、操作历史、Conflict 检测、Conflict 辅助解决、Agent 修改记录、修改前后版本对比。其中检查点、回退、Agent 修改记录与版本对比已由票 09 决定，Git 识别与初始化、多 Workspace 下的 Git 界面入口由票 22 决定；状态、Diff（工作区／暂存区／提交）、Commit、Branch 创建与切换、冲突检测与辅助解决的产品行为没有责任票。

本票决定（不超过 10 问）：Git 面板展示什么；用户与 Agent 各自能发起哪些 Git 操作及其审批归属；Commit 范围与提交信息来源；Branch 创建与切换时 dirty／untracked 内容与检查点的处理；冲突检测的触发时机与冲突辅助解决的产出形态（可审阅改动，沿票 09）；Agent 发起的 Git 操作如何记录并与 Trace 关联。不重开票 09／22 已决内容；所有对项目仓库的 `git` 命令仍在执行边界内运行、宿主读取只用不执行外部程序的库（票 25）。

相关上下文：

- [文件编辑、Inline Diff、代码检查点与回滚如何保护用户改动？](09-file-git-recovery.md)
- [项目打开、切换与基础编辑工作台应提供怎样的完整体验？](22-project-workbench.md)
- [macOS 初版采用哪条执行隔离路线及支持矩阵？](25-isolation-route.md)
- 原始需求第 4 项（见票 02 的覆盖清单）

## Comments

- 2026-11-01：由[初版范围与验收收口（对照原始需求）](40-scope-and-acceptance-consolidation.md) Q20 创建，补原始需求第 4 项的责任票；`GitHub: none`。留在前沿，待用户显式启动。
