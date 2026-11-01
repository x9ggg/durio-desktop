# Issue tracker: Local Markdown（暂代 GitHub）

当前任务与规格以本仓库 `.scratch/` 中的 Markdown 为工作来源。GitHub 账号暂不可用；用户已授权先在本地维护，恢复后同步到 https://github.com/nineofoursyrup/durio-desktop/issues。

现有规划入口：`.scratch/durio-macos-v1/README.md`。决策地图、逐票问题与答案、依赖和同步清单均由该入口链接。单次任务无需因 GitHub 不可用而停止，也不必先重试远端。

## 本地约定

- 一个工作主题使用 `.scratch/<feature>/`。普通规格用 `spec.md`；实现票一票一文件，放在 `issues/<NN>-<slug>.md`。
- 保留已导入票的稳定本地 `ID:` 和 `GitHub:` 映射。新票取下一个本地编号，`GitHub: none`；本地新编号不预占 GitHub Issue 编号。
- 读取或更新票据前，先看该主题入口及对应票；用户给出 GitHub 链接时，优先按 `GitHub:` 映射找到本地文件。
- 问题保存在 `## Question`，答案保存在 `## Answer`，后续讨论追加到 `## Comments`。详细决议只维护在对应票中，总览和地图仅链接与概述。
- 本地状态与远端最后已知状态分别记录。旧快照、关闭命令成功和最终回读是不同证据；未同步不得标成 GitHub 已更新。
- 更新本地内容后，同时维护该票的 `Sync:` 和主题 `SYNC.md`。导入快照是历史依据，不因内容过旧而覆盖后续本地修改。
- 实现票的分诊在 `Status:` 中使用 `docs/agents/triage-labels.md` 的五个标准角色。Wayfinder 决策票使用下述专用状态与类型，不混用分诊角色。

技能要求“发布到任务系统”时，创建或更新本地 Markdown；要求“获取相关任务”时，读取对应文件。无需 GitHub 可达。

## Wayfinding operations

- **Map**：`.scratch/<effort>/map.md`，保存 Destination、Notes、Decisions so far、Not yet specified 和 Out of scope；开放票从 `issues/` 获取。
- **Child ticket**：`issues/<NN>-<slug>.md`，`Type:` 为 `research`、`prototype`、`grilling` 或 `task`。
- **状态**：`Status: open`、`claimed` 或 `resolved`。`Assignee:` 记录当前执行者；旧远端负责人不自动视为当前本地认领。
- **Blocking**：`Blocked by: NN, NN`；无前置为 `none`。只有所有前置文件均为 `resolved` 才解除阻塞。
- **Frontier**：按本地编号排序，选择 open、无未解决前置且未认领的票。README 的表格便于浏览，实际以逐票元数据为准。
- **Claim**：工作前将票设为 `claimed`，填写 `Assignee:` 并保存。当前本地模式无需远端认领。
- **Resolve**：将结论写入 `## Answer`，设置 `resolved`、清除当前认领，在地图追加一句结论及本地票链接，并登记待同步动作。
- **HITL**：grilling／prototype 等需要用户参与的决议沿用 `wayfinder` 要求；迁移记录或完成资料研究不等于替用户完成选型。

当前地图沿用原 GitHub 子票编号，后续新票接续本地编号。研究资产可以保留在隔离工作树，票中记录完整 context pointer 和未提交／未推送状态，不冒充已公开的远端文件。

## 恢复 GitHub 同步

按主题的 `SYNC.md` 执行：先回读最新远端状态、评论和关系，与导入来源及本地变更比较，再逐项合并。已存在的票按映射更新；本地新票创建成功后记录真实 GitHub 编号和 URL。

先同步票据正文／决议及原生父子、依赖关系，再更新地图索引；每项回读成功后才标记已同步。重复执行时复用已有评论和映射，保留并发修改。同步授权不包括代码提交、推送或应用发布。

GitHub 操作使用 `gh`，显式指定 `--repo nineofoursyrup/durio-desktop`；多行正文通过 `--body-file` 传入。恢复访问后完成同步，再将此文件的默认工作来源切回 GitHub，并在本地留下只读归档说明。

## Pull requests as a triage surface

**PRs as a request surface: no.**
