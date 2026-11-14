# 94：提交历史

ID: 94
Type: task
Status: ready-for-agent
State: open
Assignee: implementer-94-a1
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（实施与自主裁定待发布；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以浏览当前分支的提交历史，点开任一提交查看它改动的文件及其 diff。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [x] Git 面板提供当前分支的只读提交列表，每条显示短 SHA、标题、作者与时间。
- [x] 列表分页加载；提交很多的仓库也能打开并继续翻页。
- [x] 点开提交显示文件清单；每个文件的 diff 标题标明比较对象为该提交对其第一父提交，根提交按全新增显示。
- [x] 合并提交按对第一父提交显示，并标明它是合并提交。
- [x] 游离 HEAD 时列表从当前提交开始；空仓库显示「还没有提交」。
- [x] 读取失败显示原因。

## Scope and verification

无图谱、blame、搜索与跨分支比较。durio 标记在票 100。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③。领域依据：[票 41](41-git-operations-surface.md#answer) Q2。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14 自主裁定：从 INT `c665fb5669e56d5ffc9e404f7a846e61784f7304` 建立 `ticket/94-commit-history`，按当前 HEAD 可达历史展示（包含合并双方历史），文件与 Diff 沿票 22 的当前 Workspace 范围并排除嵌套仓库。跨范围重命名在各自范围表现为新增／删除；第一父提交与根提交的比较语义不变。
- 2026-11-14 自主裁定：每页 50 条，游标携带原 HEAD 与偏移；翻页时 HEAD 改变则拒绝续页并提示刷新，避免混合两份历史。完整 SHA 用于读取，短 SHA 8 位及显式 UTC 时间用于显示；异常时间显示原始 Unix 秒。没有图谱、搜索、跨分支比较或 Git 写操作。
- 2026-11-14 实施证据入口：[94 交付](../deliveries/86-p2-git/94/README.md)。有效 RED／GREEN 与原始失败均保留；工作尚在度量与提交核验阶段，State 保持 open，不代表 P2 整行通过或 GitHub 已同步。

- 2026-11-14 自动切片验收已逐项通过；9 组有效 RED、31 个宿主模块用例、纯视图回归、41 个函数 CRAP <10、33 工具＋10 语义候选有效 K 完整。历史失败与无效记录保留，未做原生 UI 或真实 Provider。State 保持 open，待正常提交与 merger 的整合检查后技术关闭。

## Delivery record

- 2026-11-14：实现分支 `ticket/94-commit-history`，产品提交 `0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`。六项自动验收、9 组有效 RED、31 宿主／45 视图聚焦、41 函数 CRAP <10、33 工具＋10 语义有效 K 与正常完整 `pnpm check` 通过；详见 [94 交付](../deliveries/86-p2-git/94/README.md)。
- 13 个变更产品文件的提交前后与提交对象指纹一致。历史存活已由增强夹具杀死；17 个无回执工具标签均为 INVALID，全部原件保留。
- State 保持 open，等待 fresh merger 将当前 INT 的票 95 接口变化同步并完成受影响检查，再按本轮授权技术关闭；尚未并入 INT／main、未推送、未写 GitHub，未做原生 UI／真实 Provider。父票与 P2 场景结果未改。
