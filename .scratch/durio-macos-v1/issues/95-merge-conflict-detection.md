# 95：合并冲突的检测与呈现

ID: 95
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（本地实现、自动验收与提交已完成；待集成技术关闭和远端创建）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 仓库处于合并、变基等进行中的 Git 操作时，状态头如实显示；有合并冲突的文件单独成组并标明冲突类型，文件树上也能看到。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [x] 状态头显示进行中的 Git 操作类型（merge、rebase、cherry-pick、revert）与合并冲突文件数。
- [x] 「仓库未提交改动」多出「合并冲突」一组，每个文件标冲突类型：双方修改、一方删除一方修改、双方新增等。
- [x] 由 merge 与由 rebase 造成的合并冲突都能正确呈现；无冲突标记的冲突（二进制、一方删除一方修改）显示类型并注明需在终端或由 Agent 处理（P2 场景 10）。
- [x] 文件树对合并冲突文件使用独立标记，不与 M／A／U／D／R／C 重复。
- [x] 只呈现已发生的事实：不预测尚未进行的合并是否会冲突。
- [x] 进行中的 Git 操作结束后（由夹具以系统 git 完成或中止），状态头与分组在下次刷新时消失。

## Scope and verification

只检测与呈现。标记为已解决、继续、中止与 Agent 辅助在后续票。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 10。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-14（A1 实施，自主裁定）：文件树合并冲突使用 `X`，与既有 M／A／U／D／R／C 区分；仓库子目录的冲突数量与列表保持同一 Workspace 范围，操作类型仍属于该 Repository。冲突分组只呈现事实，不提供没有单一 index 基线的普通 Diff 动作；解决、继续、中止依旧交后续票。
- 2026-11-14（A1 实施协调）：进行中的 Git 操作复用票 92 的 `GitOperation` 与读取映射，92 当前未集成，交付前须取得其已提交来源并完成同步。二进制提示来自只读 blob 判定；删除／修改等非块级冲突明确引导终端或 Agent；分组同时说明无冲突标记的文件走该路径，不根据文件文本预测冲突。
- 2026-11-14（A1 自动验收）：已同步通过检查的 INT `17bed633badc6ed1aa1ce361ee83d89a99534ba8`，共享操作判定已接入；公开宿主27例与纯视图22例通过，17个变更产品函数CRAP均<10，当前50个唯一变异均有效KILLED。详见[交付记录](../deliveries/86-p2-git/95/README.md)。正常产品hook与merger合入关闭仍待完成，State保持open。
- 2026-11-14（合并注意）：与[票93](93-panel-git-operations-init-and-staging.md)约定普通暂存仅作用既有三组，`comparison: null` 的冲突组保持静态。标记已解决／继续／中止属于[票99](99-resolve-continue-and-abort.md)（96负责提交）。按86读取范围，子目录冲突列表为空不代表整个Repository已经解决；99的继续门控须核对整个Repository。真实outside冲突排除证据见交付。

## Delivery record

- 实现分支：`ticket/95-merge-conflict-detection`；产品提交：`4cf4e8076afef86008ce00e624d22ddf5e1a08b9`；已同步依赖INT `17bed633badc6ed1aa1ce361ee83d89a99534ba8`。
- 自动验收六项全部通过，证据与自主裁定见[交付记录](../deliveries/86-p2-git/95/README.md)。有效RED、27项宿主GREEN、22项视图GREEN、17函数CRAP<10、50项适用变异K（含12项透明Box布局修正后的明确复用）及原始失败全部保留。
- 正常完整`pnpm check`通过：desktop483、Gateway48、fixtures145；Rust 1190 passed／0 failed／26既有ignored。382项产品输入前后相同并匹配提交，详见[完整检查](../deliveries/86-p2-git/95/full-check.json)。
- 本票只证明P2场景10；未做原生UI或真实Provider，未推送、未合main、未写GitHub。State保持open；merger完成当前INT同步与受影响检查后再技术关闭并同步README／SYNC。
