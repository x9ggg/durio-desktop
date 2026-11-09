# 59：撤销授权与停止进程树

ID: 59
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 最终候选 `78ce373d` 逐项核对后本地关闭）
Assignee: none
Blocked by: 57
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，保留原关闭、重开、修复与复审历史；未同步远端）
Updated: 2026-11-09（最终候选逐项核对后本地关闭）
Implementation commits: a3c82d38, 63d9c8a5, 7164ee38；修复 8187b0ac；Gateway 与共享调用者修复 e1c985de；合并 c8280db7（并入 codex/p1-remaining 408f7630，含票 58 交叉修复）；记录见最后一个 docs 提交；剩余覆盖与阴性自检修复 cd2aa44；2026-11-07 终端生命周期修复产品 `aca3edff`

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 撤销立即阻止新派发，停止核对后代与实例身份；未决结果继续占用资源，不误报已停止。

**Blocked by:** [57：处理越界审批与保存规则](57-scoped-approvals.md)。

## Acceptance criteria

- [ ] 停止或收窄／撤销授权在与最终工具派发、模型发送一致的边界生效；迟到批准与旧规则不能在失效后释放新动作。
- [ ] 按有效宽限先协作、再升级强制终止，覆盖准备、握手与在途执行；停止请求事实和实际退出／信号分别保存。
- [ ] 核对声明范围内后代、后台 writer 和孤儿的真实状态；组长退出、发送信号或 socket 断开不单独证明所有所需进程已退出。
- [ ] PID 复用、身份不明或收束结果不确定时不误杀无关进程，显示停止未决并保持 Workspace／资源占用，直到事实可核对。
- [ ] 从真实停止与撤销入口验证停止先于派发、派发先于停止、握手失败、迟到结果和缺口写入失败；已发生副作用保留真实结果。

## Scope and verification

只收束已登记的执行责任范围；不将未知进程状态写成成功，不新增隔离路线或预算门槛。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t59/Durio-desktop`，分支 `codex/p1-59-revoke-and-stop-tree`，基线 `0cf5d3d3`。设计、迁移、协议、证据、指标与限制详见[交付 README](../deliveries/59-revoke-and-stop-tree/README.md)。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。

**提交：** `a3c82d38`（平台收束接缝、监督器 Stop／Started／收束结果、宿主停止与撤销、中继最终发送判定、迁移、界面；`gateway::terminate` 与登录 shell 超时统一）、`63d9c8a5`（空列表以 killpg(0) 确认、拆分收束阶段、去重）、`c8280db7`（合并集成分支：票 58；本票迁移排在第 21 条；票 58×59 交叉修复与用例）、`7164ee38`（CRAP 拆分、删去冗余的暂停移除、补杀变异）。

### 验收逐项

| 验收条目                                                                                       | 结论                               | 证据                                                                                                                                                                                                                                                                                                                                          |
| ---------------------------------------------------------------------------------------------- | ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 停止或收窄／撤销与最终工具派发、模型发送一致生效；迟到批准与旧规则不释放新动作               | 已证明（自动）                     | 派发前／后两种顺序、派发交错接缝、中继判定前／后两种顺序、撤销批准（在途被停、授权形成后未派发被拒、迟到批准 Refused）、删除规则（版本加一、下一 Run 重新询问）：`run_manager::tests::stop::*`、`store::approvals::tests::*`。`checks/red-host-stop`→`green-host-stop-2`，`red-host-units-2`→`green-host-units-2`；手工变异 m1、m2、m3 KILLED |
| 2 按有效宽限先协作再强制，覆盖准备、握手与在途；停止请求事实与实际退出／信号分别保存           | 已证明（自动）                     | 平台、监督器、宿主三层用例（协作退出保留真实 exit 5；忽略 SIGTERM 的 writer 宽限后强杀；握手期间停止立即生效）；`stop_request`／`host_stop`／`stop_requested` 与 `state` 分列。`red-platform-2`→`green-platform-2`，`red-supervisor`→`green-supervisor`；m5 KILLED                                                                            |
| 3 核对声明范围内后代、后台 writer 和孤儿；组长退出、信号、socket 断开不单独证明                | 已证明（自动；范围为命令的进程组） | 组长僵尸保留到收束、空列表 killpg(0) 确认（手工变异 KILLED）、监督器丢失后宿主按身份核对孤儿、fork 风暴（Gateway、登录 shell）                                                                                                                                                                                                                |
| 4 PID 复用、身份不明或结果不确定时不误杀，显示停止未决并保持 Workspace／资源占用               | 已证明（自动）                     | 同 pid 异启动时刻不发信号（真实进程）；孤儿不被杀、`unsettled_processes`=1、另一 Run 的命令等写入归属，孤儿消失后核对释放（m6、m8 KILLED）；界面停止未决                                                                                                                                                                                      |
| 5 真实入口验证停止先于派发、派发先于停止、握手失败、迟到结果和缺口写入失败；副作用保留真实结果 | 已证明（自动）                     | 入口 `stop_run`／`revoke_approval`／`remove_workspace_rule`；握手失败、Provider 不确认（宿主结束、重复 Repeated、结束后 Ended）、停止请求写不进核心库（照样生效、缺口显示、报错）、中继判定后停止仍记真实结果（`red-relay-after-decision`→`green-relay-after-decision`）；另一 Run 的命令不受影响（m7 KILLED）                                |
| 与票 58 交叉（协调者 2026-11-04 追加）                                                         | 已证明（自动）                     | 合并后先写失败用例：已暂停 Run 被停止——派发点扣住的调用与已记下、扣住的结果都随停止答复，Provider 自己确认停止，暂停结束；暂停中批准后撤销——扣住的调用立即拒绝、暂停保持。`red-pause-cross-2`→`green-pause-cross`；m4b-round2 KILLED                                                                                                          |

界面（`runView`／`approvalView`）：`red-ui-ts`→`green-ui-ts`；TS mutator 余 2 个等价变异。

### 检查与指标

四个代码提交的 pre-commit `pnpm check` 均 PASS（失败的尝试原样保留，见 README）。crapper：本票触及的函数 Rust、TS（组件纳入）全部 < 10；仍 ≥ 10 的 `main.rs` `on_run_event`／`setup`／`forward_status` 为既有、未改。dryer：只剩既有 `store/tools.rs` 0.91。mutator 与手工变异结论见 README。

### 给并行票与后续票的接口

- 判定集中：`RunManager::halted`（派发锁内）＝ Provider 取消 → `not_running`（用户停止 → 缺口 → 已结束，`run_manager/pause.rs`）→ 已撤销来源。票 58 的 `pause_holds` 同经 `not_running`；`dispatch` 顺序不变。
- 停止：`RunManager::stop_run(&Arc<Self>, run_id) -> StopAnswer{Stopping|Repeated|Ended}`；在派发锁内记 `gate.stops`、停止在途命令（`ToolLife::stop(why)`，先协作、`STOP_GRACE` 后强制）、关中继端点；之后 AbortRun、`PROVIDER_STOP_GRACE` 后宿主结束 Run、写停止请求。Run 结束／Gateway 断开的收束经 `release(run_id, run, why)`。
- 撤销：`revoke_approval(id) -> ApprovalAnswer`、`remove_workspace_rule(rule_id) -> WorkspaceRules`；来源键 `source_key`，`ToolLife.sources` 在授权形成时与撤销时记下。
- 进程：`durio_platform::stop_group(platform, group, Leader::{Owned|Recorded(identity)}, StopPlan) -> GroupStop`、`running_members`；监督器帧 `Started`／`Finished{exit: Option, collection}`，命令 `Stop{grace_ms}`；宿主 `ExecOutcome::{Finished, Lost}` 带 `collection` 与 `process`；`supervisor::collect_orphan`。收束未确认时 `hold_until_settled` 保持写入归属。
- 63（恢复）：恢复前须看 `RunSummary.unsettled_processes`／ToolCall `collection` 为 Pending 时写入者未收束。64（终端）：交互进程的停止复用 `Stop{grace_ms}` 与 `stop_group`；`ProcessCollection` 可直接用于终端实例。70（发送边界）：模型发送的最终判定在 `relay.rs` `begin`（端点表锁内），停用／撤权可在同一处加判定。72：身份不明的收束未决（`unsettled` 列表）重启后由崩溃核对处理。

### 未覆盖、偏差与继续条件

- 未做原生界面观察（父规格责任 2／4 的证据形式为「自动」；需要时用 `deliveries/50-edit-and-save/scripts/desktop-check.sh` 在隔离数据区观察停止按钮、停止未决与撤销按钮）。无待授权项。
- TDD 偏差、首次失败、既有测试期望的改变与限制见 README「偏差、首次失败与限制」；合并提交说明里「stop_run 也移除暂停」一句已由 `7164ee38` 删去（冗余机制）。

### 更正（2026-11-04，协调者核对后）

README 限制里「停止后暂停记录保持到 Run 结束、界面仍显示暂停」判为确定缺陷（验收第 4 项、父规格责任 2、票 58 第 2 项），已在宿主侧修复：停止在派发锁内结束暂停，停止请求与暂停结束（新结束方式 `stopped`）同一事务写入；视图因此显示正在停止、收束后已按请求停止，对已停止的暂停继续答复需要重建。选宿主侧是为了只在 `stop_run` 一处决定、不留互相矛盾的持久记录；为此本票迁移按原样重建票 58 的 `run_pause`／`run_control`（加 `stopped`）。RED `checks/red-stop-ends-pause` → GREEN `checks/green-stop-ends-pause-2`；mutator 改动行 4/4 KILLED，手工变异 m9（停止不结束暂停记录）KILLED；改动函数 CRAP ≤ 9。详见 README「更正」。

## Closeout record（2026-11-04，本地关闭）

- 整合：本票分支先并入 `408f7630`（含 58，`c8280db7`），补 58×59 交叉用例；协调者核对后退回修复「停止后界面仍显示暂停」（`13d1c63b`：停止请求与以 `stopped` 结束暂停同一事务，RED `checks/red-stop-ends-pause` → GREEN `checks/green-stop-ends-pause-2`）；再经合并 `4711f51a` 并入含 60 的集成分支，快进至 `b3ee51c4`，迁移最终第 22 条（重建 58 的 `run_pause`／`run_control` 以加 `stopped`），协议版本保持 6。合并提交 pre-commit `pnpm check` PASS（`checks/merge-2/pre-commit.txt`）；合并新增 RunSummary 逐列读回与第 21→22 条升级保留暂停／控制记录两条用例，各以手工变异确认会失败。
- 协调者核对：验收 1–5 与 58 交叉项均有宿主、平台、监督器与界面视图自动证据及手工变异；父规格「责任 2」「责任 4」「跨模块 2」证据形式为自动，未做原生观察不另列缺口。
- 交接：[票 63](63-checkpoint-restore.md) 恢复前看 `unsettled_processes` 或 ToolCall collection 是否 Pending；[票 64](64-interactive-terminal.md) 交互进程停止复用 `Stop` 与 `stop_group`；[票 70](70-model-send-policy.md) 停用／撤权判定加在中继 `begin` 的端点锁内；[票 72](72-crash-reconciliation.md) 身份不明、永久占用 Workspace 的命令在重启后核对。
- 保留：两处修复先于用例、fork 风暴用例 RED 后改 `kill -9`、暂停中撤销用例依赖 500 ms 间隔等 TDD 偏差；首次失败（中继在 Provider 断开时丢失已发请求记录、成员列表漏掉 fork 中的子进程）；两条既有用例期望随行为变化（取消 137/9→143/15、Gateway 断开记真实结局）；mutator 剩余存活判为等价（理由在 README）；**偏差**：删除 3 个 mutator 用法出错留下的空日志。合并时首次全量 `cargo test --workspace` 在负载约 128 下 durio-supervisor 2 个用例超时（`checks/merge-2/cargo-workspace-run-1.txt`），单独重跑 18/18、第 2 次全量全绿；覆盖率运行中 `when_the_host_cannot_record_run_status…` 在负载约 108 偶发失败一次（`crapper-rust-4-flaky-coverage-run.txt`）——两者交协调者的偶发失败诊断，若查出产品缺陷将追加事实并按需重开。限制：收束不覆盖 `setsid` 脱离进程组的进程。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：回归修复交接（协调者登记）：macOS 上单次 `killpg(SIGKILL)` 可能漏掉同一时刻正在 fork 的子进程（内核探针与现场见 `deliveries/p1-fix-supervisor-stop-flake/`）；执行监督器已改为重复 killpg 直至 ESRCH／仅剩僵尸，并在 kill_all 后等全部命令任务结束。`gateway.rs` 的 `terminate` 与 `toolchain.rs` 登录 shell 超时路径仍只发一次 kill（Gateway 漏掉时报 `Lingering`，不误报已收束），由本票的停止进程树统一处理。
- 2026-11-04：票 57 交接（协调者登记）：撤销加在 `effective` 的过滤和派发锁内的 halted；规则删除要让 `workspace_rule_set.version` 加一。
- 2026-11-04：前置 57 已关闭，认领实施；本票分支 `codex/p1-59-revoke-and-stop-tree`。未推送、未写 GitHub。
- 2026-11-04：协调者通知票 58 已整合；按通知把 `codex/p1-remaining`（`408f7630`）并入本票分支（合并 `c8280db7`，本票迁移为第 21 条），先写失败用例再实现停止／撤销与暂停的交叉（RED `red-pause-cross-2`）。
- 2026-11-04：实施完成，代码提交 `a3c82d38`、`63d9c8a5`、`c8280db7`（合并）、`7164ee38`，记录与证据见 Delivery record；State 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-04：按协调者核对意见修复「停止后界面仍显示暂停」：停止与暂停结束同一事务、同一派发锁（结束方式 `stopped`，迁移 21 重建 `run_pause`／`run_control`）；先写失败用例，见 Delivery record「更正」。未再并入集成分支，未推送。
- 2026-11-04：merger 把 `codex/p1-remaining`（`7eddac4b`，含票 60）并入本票分支，合并 `4711f51a`；本票迁移移到票 60 之后，最终为第 22 条（`-- 票 59：`）；`PROTOCOL_VERSION` 保持 6（本票未改 Gateway 控制协议）。合并中改动、新增用例与检查输出见合并提交说明与 `deliveries/59-revoke-and-stop-tree/checks/merge-2/`。未推送、未写 GitHub。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。
- 2026-11-04：**重开**（协调者）：负载偶发诊断（`deliveries/p1-fix-load-flakes/`）确认本票 `a3c82d38` 引入产品缺陷——组长收到信号进入内核退出阶段时 `proc_pidinfo` 已查不到，但 `waitid` 尚未报告退出；监督器在此窗口判定组已收束、以不等待方式检查组长得 `exit None`，宿主记为 `Unknown {命令进程在收束期限内没有退出}`，即停止后真实退出被报成未知。修复 `85a3a812`（`collect` 在组已收束、组长尚未可回收时再等最多 `KILL_WAIT`），RED `checks/red-supervisor-leader-exit` → GREEN `checks/green-supervisor-leader-exit`，监督器测试负载下 4/20 → 0/40。同提交修两处本票测试缺陷（`a_background_writer…` 未等 trap 建立、`a_stop_reaches…` 未等后台进程消失）。原 Closeout record 与证据保留；修复并入集成分支后再核对关闭。
- 2026-11-04：merger 把修复分支 `codex/p1-fix-load-flakes`（含 `85a3a812`）与集成分支 `6d8cfe2e` 合并为 `12428e66`，无冲突；合并树上 `cargo test --workspace` 与 `pnpm check` 都通过，证据见 `deliveries/p1-fix-load-flakes/checks/merge-1/`；集成分支已快进到修复分支。State 未改，等协调者核对。未推送、未写 GitHub。
- 2026-11-04：协调者核对回归修复后**再次关闭**（closed／completed，清除认领）：`85a3a812` 经合并 `12428e66` 并入集成分支（`00ff0dfd`），合并树 `cargo test --workspace` 全部 0 失败（durio-supervisor 19 通过）、`pnpm check` PASS（`deliveries/p1-fix-load-flakes/checks/merge-1/`）。修复具备有效 RED／GREEN 与负载对比（4/20 → 0/40）；`gateway.rs` `terminate` 与 `toolchain.rs` `cut_off` 有同一窗口但不回报组长退出状态，未改。偏差：诊断 agent 以 `--amend --no-verify` 把 hook 输出补进自建未推送的记录提交（hook 已在修补前运行一次）。仍未定根因的偶发 `a_command_reads_and_writes_only_where_its_grant_allows` 与 `a_cancel_received_while_the_supervisor_fails_its_handshake_stays_on_the_call` 由协调者继续跟踪，若查出本票缺陷将再追加事实并重开。
- 2026-11-04：**第二次重开**（协调者）：第二轮偶发诊断（`deliveries/p1-fix-flakes-2/`）确认本票 `a3c82d38` 引入的轻度产品缺陷——`authorize_tool` 以不带 `biased` 的 `tokio::select!` 同时等监督器握手与 `until_halted`，取消与监督器退出同一轮询可见时随机选支，约一半概率把未执行原因记为「握手前退出」而非取消（命令未执行、`stop_requested` 正确），违背本票「等握手期间收到的取消立即生效」。修复 `c93ea168`（`biased`，停止分支在前），RED `checks/red-cancel-handshake/` → GREEN `checks/green-cancel-handshake/`，自然复现 7/503 → 0/258、机制放大 24/40 → 0/40，交换分支变异 KILLED。同提交修票 55 测试缺陷（新脚本首次 exec 的 syspolicyd 登记延迟，先在边界外执行一次）。原关闭记录保留；修复并入后再核对关闭。
- 2026-11-04：merger 把修复分支 `codex/p1-fix-flakes-2`（含 `c93ea168`）与集成分支 `38a88554` 合并为 `5e6f79db`，无冲突；合并树上 `cargo test --workspace` 0 失败、pre-commit `pnpm check` PASS，证据见 `deliveries/p1-fix-flakes-2/checks/merge-1/`；票 64 新路径未发现同类无 `biased` 的握手×停止 `select!`。State 未改，等协调者核对。未推送、未写 GitHub。
- 2026-11-04：协调者核对第二处回归修复后**再次关闭**（closed／completed，清除认领）：`c93ea168` 经合并 `5e6f79db` 并入集成分支（`5c0f6882`），合并提交 pre-commit `pnpm check` PASS，合并树 `cargo test --workspace` 0 失败（`deliveries/p1-fix-flakes-2/checks/merge-1/`）。merger 核对票 64 新路径无同类「握手 × 停止」无 `biased` 的 `select!`；另记两点交最终评审判断：监督器 `collect` 中组长退出与停止请求同时可见时 `requested` 随机（两事件同时发生，实际退出状态照实记录）；终端实例 `begin()` 握手期间到达的停止答复「不在运行」，实例随后进入运行。

- 2026-11-06：协调者在固定产品 `0280ecfd` 的隔离副本复用了 `Stubborn` 平台夹具。首次成员列表短暂为空，探测返回 PermissionDenied，随后列表中仍有运行成员 43；没有发出任何信号，真实 `stop_group` 却返回 `Collected { forced: false }`。新测试预期未确认，RED 实际命中此断言；证据见 `deliveries/p1-coordinator/group-probe-59/`。这是产品逻辑的合成复现，没有向真实进程发信号。另需判定原 sweep 的四个存活、两处编译失败和一处超时。处理临时僵尸时须区分已知退出与无法确认，避免误放行 Workspace 或误杀其他进程。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：前置 57 已关闭，按 [首次 RED](../deliveries/p1-coordinator/group-probe-59/README.md) 和修正口径 sweep 新认领；检查实际权限拒绝与仅剩已退出成员的区别。

## Repair record（2026-11-06，保持 open，待协调者整合）

分支 `codex/p1-fix-59-sweep`；起点 `fa42f7f84f08097c69e219026a9c002cb1751423`。代码提交 `8187b0ac692c7c18e59d65b032d7d50c5d5fffec`；无远端或主线操作。完整记录、行动日志、原始输出及固定 XNU 来源见 [本轮交付](../deliveries/59-revoke-and-stop-tree/repair-2026-11-06/README.md)。

| 验收项                               | 本轮结论与证据                                                                                                                                                                                                                                                                                                                                    |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 停止／撤销与派发／发送一致         | 沿用原 Delivery 真实入口证据；未改 RunManager／relay 的生效边界，最终 hook 回归通过。历史 relay 超时位点现以假上游单用例手工 compare KILLED，原超时不作有效杀死                                                                                                                                                                                   |
| 2 协作、强制与实际退出分别记录       | 合成模拟时钟确认精确宽限／强制截止；EINTR 重试；强杀前观察失败 forced=false、确实尝试 Kill 后才为 true。监督器真实内核退出窗口 RED→GREEN，独立等待2秒上限与已观察 exit 不重复等待有合成证据                                                                                                                                                       |
| 3 不以空列表、组长或信号证明所有退出 | 首次正式 RED 保存旧 stop_group 误报 Collected 而 43 仍活；现在拒绝／缺失观测保留未决。仅两次相同身份集合且逐成员显式同组 zombie 才证明正常收束；实际 macOS / SDK 27.2 受控实验和原生用例通过                                                                                                                                                      |
| 4 结果未知不误杀，保持写入占用       | EPERM/EACCES 与 ESRCH 分开；成员消失、移组、新活成员、身份变化、其他错误均不误放行。Recorded 在协作或强制前未核实身份都不发信号。Owned 重核在回收 leader 前，仅确认两层事实后收束；有 exit 仍有活成员／不可观察则保留 Pending。宿主 hold_until_settled／终端 settled 的 Err→继续占用契约核对，原孤儿 writer 阻塞 Workspace 用例在最终 hook 中通过 |
| 5 真实入口与迟到／缺口行为           | 沿用原 Delivery，本次最终 pnpm check 包含既有停止、撤销、握手、迟到和缺口回归；新增监督器等待与重核调用的手工删除变异均由真实原生入口断言 KILLED                                                                                                                                                                                                  |

四个冻结存活均已处理：精确 grace/kill 边界、旧 OR/AND 观察逻辑、EINTR 重试有有效手工 KILLED；原 gateway 两个布尔模式变异为编译 INVALID，非 KILLED；原 relay 超时保留为无效，另有新的有效 KILLED。新 group 扫描里的两个布尔模式变异也明确归类为编译 INVALID。没有新存活需要其他票裁定。指标：触及产品函数 CRAP 最高9，原生改动测试函数 CRAP2；dryer0.8无重复。变异使用独立绝对 target、单 worker、60×，未对 fork 风暴运行 mutator。

首次最终 hook 的监督器退出窗口失败与定向 RED 均保留；修复后第二次最终 hook [pnpm check](../deliveries/59-revoke-and-stop-tree/repair-2026-11-06/checks/pre-commit-2.txt)通过，实际提交树与暂存输入核对一致。覆盖率原生夹具改为正常 hang_up，以保留插桩退出数据。hook后本树 cwd 下 PPID=1 清单为空，无清理信号。

新增迁移0条，Gateway／ProcessCollection协议不变。Rust平台接口新增 exited_member、confirm_owned_group；Unconfirmed新增实际 forced 事实，调用者以 .. 匹配保持兼容，监督器单元构造补字段。潜在合入冲突集中在 crates/platform 与 crates/supervisor；未改总览、SYNC、其他票或父票47。未运行真实模型、真实 Keychain、签名或TCC动作，未触碰默认应用数据区；无待授权动作。State保持open，Assignee保持，最终关闭由协调者整合核对后处理。

## Repair integration（2026-11-06，保持 open）

票树 `codex/p1-fix-59-sweep` 从干净的 `d6be880c810e7c285518d64765b4343c0ac5f08e` 吸收干净集成树 `codex/p1-remaining` 的 `172844f0757b70095f4bab4a9370d22961241dc1`，无冲突，合并提交 `b97881e54e4bedaff74b6218b60667e87cf1d416`。合并后的 15 份双方产品文件逐字节符合各自来源；总览、SYNC 和其他票据继承集成版本，未另行编辑。无新增迁移或协议改动。

核对协调者首次隔离 RED、实施者正式 RED、原生 zombie 与监督器退出窗口原始回执及产物哈希；十份手工 compare 重新得到 KILLED，首次 grace compare 保持 INVALID。历史编译 INVALID、超时与首次 hook 失败均保留，未追认为有效杀死。未变的合成平台／监督器等待基线按源码哈希复用。

合并树原生 zombie 2/2、监督器真实退出 1/1 通过；宿主停止生命周期 19 通过、1 个既有人工 probe 忽略，含暂停交叉、撤销、缺口与孤儿 writer 保持写入占用。正常 pre-commit 的 `pnpm check` PASS：desktop 701 通过／16 ignored、平台 lib 32 通过、监督器原生 28 通过，其余 workspace 检查零失败。已验证的暂存树与实际合并提交树一致；hook 后本树 PPID=1／cwd 清单为空，未发送额外清理信号。原始输出、回执、逐项核对和限制见[整合记录](../deliveries/59-revoke-and-stop-tree/repair-2026-11-06/checks/merge-1/RESULT.md)。

组长真实退出与整组收束继续分别记录；不能观察、身份不明或仍有成员时保留 Pending／Workspace 占用。进程组外 `setsid` 的范围限制保留；本次未做原生界面、真实模型、Keychain、默认应用数据、签名或 TCC 操作。未推送、未合主线、未写 GitHub；本票保持 open，等待协调者整合核对，不以本次合并宣告接受或关闭。

- 2026-11-06：修复 `8187b0ac` 在 `b97881e5` 合入，集成证据 `ded0cc42`。权限拒绝时保留未决；自有组长退出状态与组收束分开确认，真正尝试过的强杀单独记录。Merger 核对原 RED、10 份手工 compare、原生 zombie 2/2、监督器真实 exit 1/1 及合并 hook（desktop 701/16 ignored）。未变异产品的已知误报已修复；仍需按修正口径补全尚未有效执行的 `run_manager.rs` 等归属位点，保持 open。详见[合并结果](../deliveries/59-revoke-and-stop-tree/repair-2026-11-06/checks/merge-1/RESULT.md)。

- 2026-11-06：票 62 在含 `ded0cc42` 平台修复的完整 hook 中新增一次实际失败：`gateway::tests::terminate_kills_only_a_group_that_ignores_terminate` 应得到 `(OnTerminate, AfterKill)`，实际为 `(OnTerminate, Unconfirmed(PermissionDenied))`。监督器分支已用保留组长身份的最终只读核对；Gateway 的 `terminate` 在 `stop_group` 后直接映射 Unconfirmed。该处可能缺少相同核对，须以有终止条件的夹具或确定性观测验证；不能把真实权限不确定改报成功。首个失败原始材料在票 62 独立树 `deliveries/62-version-bound-review/sweep-fix-2026-11-06/checks/code-hook-attempt1.txt`。

## Gateway consumer repair（2026-11-06，独立交付，保持 open）

本轮从 `2008826c8cc9a8f31c3c93ea4af99d26175279eb` 建独立分支 `codex/p1-fix-gateway-collection`，修改 Gateway 与共享 terminate 的监督器调用者、必要夹具、本票及[本轮交付目录](../deliveries/59-revoke-and-stop-tree/gateway-exit-fix-2026-11-06/RESULT.md)。未使用或改动票 62 的未提交代码；票 59 其他尚未有效执行的位点仍待协调者核对。

两个正式 RED 均经真实 `terminate` 与有就绪握手、12 秒硬截止及到期失败标记的真实 child：一次信号后成员观察拒绝时，真实 SIGTERM／SIGKILL 退出被报成两个 Unconfirmed；已回收／不匹配 child 仍向另一个本测试 child 的组号发 TERM。现收束前核对 Child 对象及 waitid 所有权；PermissionDenied 后独立最多两秒等待，再复用平台只读确认；无法核实或仍存活时继续未决，实际强杀事实不丢失。

真实 Gateway 入口分别覆盖握手前主动退出与握手后 socket／退出竞争，组长在收束前保持未回收；就绪且忽略 TERM 的有限寿命后代必须在自然到期前收回。固定 sleep 等 trap 与无界循环已从被触及的终止夹具移除，失败后经文件正常释放，不以自然到期冒充收束。

局部证据对应验收 2–4；没有据此新增整个票 59、票 62 或 P1 通过结论。检查、指标、变异、首次无效运行与限制见交付记录。只读核对票 72 后发现它仍有握手前及通道关闭后的 `child.wait()`；整合时应接本轮非回收观察／收束后读状态，本树没有提前合 72。

无新增迁移或协议变更；不访问默认应用数据区，不开原生 app，不调用真实模型、Keychain、签名或 TCC。未推送、未合主线、未写 GitHub、未加虚假 coauthor；State 保持 open，认领保留，整合接受交回协调者。

- 2026-11-06：首个完整 hook 有一次服务启动结果非 exit 0，但原断言未保存 start 具体值；带完整状态／输出的定向与 725 项并发范围均得到 Exited 0、实际 ready，历史原因仍未定。terminate 共享调用审计另确认监督器两处提前回收；cleanup 自然 exit 7 的正式 RED 得到 Unconfirmed(NotFound)，修正后及两个 caller 的回退变异均通过核对。原失败和诊断均在本轮交付目录，保持 open，不据复跑追认失败已解释。

- 2026-11-06：Gateway 独立代码提交 `e1c985dee03639f87eac8db78f701918eaaa7574`，正常第二次 pre-commit 的 pnpm check PASS（desktop 712/0/16 ignored、platform lib 32/0、supervisor native 28/0）。提交树与被检暂存树一致；9 份有效手工比较、最终 CRAP 最高7.1及 dryer 无候选；hook 后 cwd／命令路径孤儿清单均空。原服务首次启动失败仍未定，保持 open；票62未提交测试未纳入此结论，票72整合须接非回收等待。

- 2026-11-06：72 完成独立整合核对后，从 `ba1c29bf` 在 `codex/p1-fix-59-remaining` 创建独立树，fresh implementer 继续 run_manager／supervisor 剩余位点和旧存活／无效结果的精确对账。已适用的两轮收束修复与 72 检查复用。禁止危险 fork 变异夹具和组信号清理，完整关闭待后续整合核对。

## Remaining ownership coverage（2026-11-06，保持 open，待独立整合）

分支 `codex/p1-fix-59-remaining`，基线 `ba1c29bf12844447f220ae22a6a67538f1574988`（含最新 72），代码提交 `cd2aa4493e594f78d90a2025cb2042a8fcd111cb`。只写本票、本交付目录及必要源码；完整[结果](../deliveries/59-revoke-and-stop-tree/remaining-2026-11-06/RESULT.md)、[逐点表](../deliveries/59-revoke-and-stop-tree/remaining-2026-11-06/remaining-points.md)、[行动日志](../deliveries/59-revoke-and-stop-tree/remaining-2026-11-06/LOG.md)与原始回执保留。

新增实际缺陷：59 将退出改为 Option 后，`supervisor::refused` 的 `None != Some(Code0)` 会让缺失实际退出的阴性自检通过。既有 each_probe 先取得有效 RED，再要求明确 `Some(exit)`；Code0 拒绝，非零 Code／明确 Signal 保持原有语义，None 拒绝，canary 检查不变。回退 guard 的 canonical compare KILLED。此共享自检也服务票 55，整合时同步影响；没有新迁移或协议／共享接口变更。

| 验收项                         | 本轮补测与复用范围                                                                                                                                                                       |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 停止／撤销与最终派发一致     | 真实 stop_run 入口在冻结 Provider 宽限时必须立即交出 Stop；两个 Run 的命令互不误停，批准撤销既有真实入口补测有效 K；原最终派发／中继两种顺序证据复用                                     |
| 2 协作／强制与实际退出分别记录 | 有效宽限内保留监督器协议回报，迟迟不答复的监督器按安全网上限关闭；两个旧时间加法“等价”存活均被有效 K 推翻。真实 OS 退出／后代收束复用既有有限进程证据与本次正常 hook                     |
| 3 声明范围真实状态             | 自有有限 sleep 组在 Pending 时只读观察，未自然退出前不释放；不从组长退出或 socket 结束推断整组成功；平台源码与最终 8187b0ac 逐字节相同                                                   |
| 4 未决保持占用与真实视图       | Pending 阻止后续 Workspace 写入，真实组自然消失才释放；空／非空 running 的 force 事实保留。无 Change Batch 的只读入口独立验证收束刷新原 Run，不被批次自身通知掩盖                        |
| 5 真实入口、迟到与缺口         | 有限协议夹具经 RunManager／真实 Pi＋假上游入口，含宽限内迟到回报、只读通知及取消握手；原始握手／迟到／缺口／孤儿 writer 用例在正常 hook 通过。没有把模拟协议退出称为新的实际 OS 退出证据 |

精确归属为本票 RM19＋host supervisor6 共25点：22 canonical K、2审批元组互换编译 INVALID、1规则版本占位等价 S。该 S 只经按规则身份、忽略版本的 source_key 消费，0/1 不影响权限／持久记录／通知。58 的两个旧 RM 遗漏点也有效 K，只有本目录记录，不改58 tracker或产品行为。旧四存活及 relay timeout 的后续有效 K、Gateway 两个 pattern 编译 INVALID、既有10＋9手工 K均复用，不重写历史。

最终恢复7测 PASS；当前实际 test harness 单独插桩的 refused 覆盖100%、CRAP4.0，dryer0.8无候选。正常 pre-commit 的 pnpm check PASS：desktop757／0／18ignored、platform lib32／0、supervisor native28／0，其余workspace零失败；被检暂存树与实际代码提交树一致。hook后本树cwd／命令路径PPID1清单为空，无清理信号。

首轮预算元数据不一致的 INVALID、首存活、两次坐标安全停机、误删一元否定的编译 INVALID、首次多target指标命令失败与所有原输出都保留。安全网首个时间点的额外 compare 因工具只解析首个 panic 而 INVALID；主测试的用户可观察断言实际也失败，完整说明在交付结果，不把额外 INVALID 计作 K。

未开原生 GUI、未访问默认宿主数据区，未调用真实模型／Keychain／签名／TCC；未推送、未合主线、未写GitHub、未加虚假coauthor。既有进程组外setsid范围限制保留。无新增待授权动作；State保持open，Assignee保留，整票接受与关闭交独立merger／协调者。

- 2026-11-06：fresh 独立 merger 将 integration `2c413e4304068066192eb3e117cd327b1c0e883a` 合入本票候选 `77ee1c939981503e3dd5d5f1503a5ea6034825fe`，仅保留两边记录解决本票文本冲突，产品无冲突。合并提交 `cefdc7b4b69d026311b214eaac8a34a1fe5edf63`；当前 72 项定向检查及正常 hook 的 pnpm check PASS（desktop 764／0／18 ignored，platform lib 32／0，supervisor native 28／0）。原 59 目录 1440 件字节不变，64 个旧点按 39＋25 精确对齐；完整[独立整合结果](../deliveries/59-revoke-and-stop-tree/checks/merge-remaining-20261106-1/RESULT.md)保留所有原比较、首失败与限制。State 保持 open，接受与关闭仍交协调者；71 候选两次既有测试首失败的独立修复不纳入本次修改。

## Writer readiness repair（2026-11-06，保持 open）

分支 `codex/p1-fix-59-writer-ready`，干净基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`。仅修正既有真实入口 writer 用例的停止前提：父 shell 写出的 PID 不能证明后台子 shell 已安装 TERM trap；现在以子 shell 在 trap 之后写出的首个非空日志为准备事实，沿用 10s 有限等待与 25ms 轮询，等待成功后才调用 `stop_run`。真实 shell exit 143／signal 15、`forced: true`、shell／writer 已退出与停止后不再写入的断言全部保留；未改产品收束、夹具命令、端口或检查数量。

本树改前基线与改后该单例均 PASS 1／0，格式检查 PASS；静态工具范围仅限改动测试文件。71 的首次全 hook 失败原件与 SHA-256 已引用保留；当前顺序缺口有静态证据，但未直接捕获该次失败的确切原因，不宣称因果已被证明，也不重造 RED。完整[结果与限制](../deliveries/59-revoke-and-stop-tree/writer-ready-2026-11-06/RESULT.md)、[行动日志](../deliveries/59-revoke-and-stop-tree/writer-ready-2026-11-06/LOG.md)与 `check:evidence` 原始回执保留。首个最终正常 hook 使用 `RUST_TEST_THREADS=4`，在 Rust 编译／链接因 `No space left on device` 失败，未进入本轮 Rust 测试、未产生提交；原件保留，不作产品失败。按协调者单次明确授权只清理本树已空闲的 `target/debug/incremental`，保留证据／覆盖率／68 个现有可执行文件。协调者腾盘后放行的重试使用 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`；writer 通过，desktop 为 763 passed／1 failed／18 ignored，唯一失败是既有 `abandoning_a_handshake_ends_only_the_owned_finite_supervisor` 在 PID 文件为空时立即解析 `unwrap`。失败原件与哈希保留，未改该夹具、未自动重试、未产生提交；后续交协调者处理范围与窗口。State 仍 open，Assignee 保留，整合与关闭交独立 merger／协调者。

## Fixture readiness repair（2026-11-06，保持 open）

fresh 分支 `codex/p1-fix-59-fixture-readiness`，干净基线 `fb985336d31d1d58c5407a45da19062d03667212`，代码提交 `34cbbb985d87be4d0ba7aab0673e873bb6fdd50e`。只修既有两个测试的就绪前提：原 writer 已准备的 +9/-1 等待补丁核对旧 HEAD 前像后精确搬入，保持 trap→首日志→Stop 顺序；supervisor 等待读取且 PID 解析成功后才取消握手，沿用现有 `pid_in` 语义，原10ms轮询、5s握手期限、3s有限child、实际身份与退出断言均保留。没有改产品收束逻辑、新增sleep、放宽assert或另造timing夹具。

旧 writer HEAD／stage／stop blob与47文件360152字节全部原样保留，来源manifest绑定逐文件SHA与原始路径身份；原ENOSPC、writer首失败因果局限、旧集中PASS与最新空PID失败均未抹去。supervisor修复前源码与旧失败HEAD逐字节相同，直接复用实际完整hook的空PID RED；没有追认新RED。完整[结果、来源与限制](../deliveries/59-revoke-and-stop-tree/fixture-readiness-2026-11-06/RESULT.md)、[行动日志](../deliveries/59-revoke-and-stop-tree/fixture-readiness-2026-11-06/LOG.md)和[来源manifest](../deliveries/59-revoke-and-stop-tree/fixture-readiness-2026-11-06/checks/source-provenance.json)保留。

本轮原supervisor真实入口1／0，正常pre-commit的pnpm check PASS：desktop769／0／18ignored、platform lib32／0、supervisor native30／0，其余workspace零失败。统一 `RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`，范围与内部并发保留。两个本轮用例在当前完整hook均PASS；被检暂存树与实际代码提交树同为 `768d870412f97f1d0524d266173b2aa0904dfa53`，源码字节未变。静态工具的测试排除／覆盖率N/A如实记录，不重跑cold LLVM或把零新增产品位点称KILLED。

hook后首只读快照有一个本树platform cwd的PPID1有限sleep60；原身份／首快照保留，未发信号，后续自然到期后同范围快照为0。State仍open，Sync仍pending，整合接受与关闭交独立merger／协调者；不改其他票／README／SYNC／map，不推送、不合主线、不写GitHub，不做真实模型／Keychain／签名／TCC／默认数据／GUI或虚假署名。

## Fixture readiness 独立整合（2026-11-06，保持 open）

fresh 独立 merger 将集成输入 `90a9c3a384994b7d04105b87a50bd74dc6dbf015` 合入候选 `e2e5cf5aeb8b712a6a912947b114fc954eb8cd71`，正常合并提交 `d264ffe62b679bd0b4aeb2e60985ff1aeeb38933`。无冲突，仅吸收集成侧45份归档；297个非 `.scratch/` 跟踪文件与已检代码 `34cbbb985d87be4d0ba7aab0673e873bb6fdd50e` 完全一致。31项独立审计通过，153份定向输入哈希仍适用；旧59归档1551个blob、旧writer来源47文件360152字节和全部首失败原件保持。

复用上述当前完整hook的769／0／18ignored及其余workspace通过结果；72个继承合同在该原输出逐一通过，恢复／终端／重启门控与75 v33／72 v34共34条迁移保留。合并hook真实结果为SKIP（45个暂存路径均为归档，无受维护内容），未绕过hook、未重跑产品检查；原输出与提交树绑定见[独立整合结果](../deliveries/59-revoke-and-stop-tree/checks/merge-fixture-readiness-20261106-1/RESULT.md)。规范轴与规格轴各0项发现。71首writer失败的因果局限、测试指标N/A、ignored原生／真实凭证范围及进程组外setsid限制全部保留。59仍open，接受与关闭交协调者；未关闭63／64／68／71，72 A／B未答、73未启动，不扩展阶段接受。

## Closeout record（2026-11-06，复核后本地关闭）

撤销与停止、Gateway 真实消费入口、阴性自检及测试就绪条件已修复并独立整合。协调者核对本票五项验收继续成立，57 前置已完成。采用当前集成 c03d483e 及 59 整合 5f48b50f／8c9e81a0 的适用证据，原实际失败、64个归属点分类、未知 writer 首失败因果与组外 setsid 边界继续保留。正常完整 hook 769／0／18 ignored、真实入口定向与提交绑定的依据见 [最终夹具整合](../deliveries/59-revoke-and-stop-tree/checks/merge-fixture-readiness-20261106-1/RESULT.md)及[剩余归属整合](../deliveries/59-revoke-and-stop-tree/checks/merge-remaining-20261106-1/RESULT.md)。没有新增运行或重写旧判定。

本次按既有授权设为 closed／completed 并清除认领。历史关闭、重开、首失败及无效运行保持原文。GitHub 待同步，阶段47／76仍由用户接受与关闭。

## 继承进程收束门禁调查（2026-11-06，重开）

68 的正常合并 hook 中，既有 `a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_while_the_leader_is_held` 实际返回带 EPERM 的 Pending，预期 Collected forced=true。其余本轮 frontend326／Gateway48／fixture106／desktop769通过，supervisor29通过、1失败。前两轮同一147个Rust／Cargo输入和相同harness路径的该例均通过，当前原因未定；没有据此认定68的TS变更造成进程缺陷。保留 [首失败及来源绑定](../deliveries/p1-coordinator/merge-quality-20261106/README.md)。

本票为这项必需门禁重新开放，保留刚完成的修复、独立整合与关闭记录。fresh implementer从676479fe准备有限受控诊断，优先区分退出期间查询竞态与权限拒绝来源；权限错误仍须保持未确认，不能直接吞掉或用重跑通过替代原因。新缺陷修复与相关门禁核对后再关闭。

## 强杀后退出观察修复（2026-11-06，保持 open）

本轮已证明一个真实机制缺陷：自有leader早已退出，后台writer在Kill后仍处于可查询但非SZOMB的退出窗口，killpg(0)返回EPERM；旧forced立即返回Unconfirmed，原kill_wait预算尚未用尽，立即Owned重核也仍不能证明writer退出。600MB有限C writer通过真实Supervisor/Stop1500ms取得有效RED；RSS、启动时刻、cwd、500ms leader Z/writer仍活、真实SIGTERM15、最终writer消失与写入稳定均成立，只有collection断言失败。原合并hook没有具体PID，仍不追认那次无限Bash输入的精确因果。

最小产品改动仅在group.rs：已尝试Kill后，PermissionDenied只在原kill_ends内继续只读观察，不追加信号；到期仍未知保留Unconfirmed/forced事实。Kill前失败、其他错误、Recorded身份失配与整组退出证明继续沿用；confirm_owned_group没有叠加等待。六例合成RED命中3条、原保护3条通过；同六例GREEN和相同C机制入口GREEN通过。真实platform test harness的group20例通过，触及函数CRAP9/1、覆盖100%，dryer0.8无候选；三个新增语义点均有有效手工KILLED，原工具标签与compare INVALID保留并分别说明。

完整[本轮结果与限制](../deliveries/59-revoke-and-stop-tree/group-eperm-2026-11-06/RESULT.md)、[行动日志](../deliveries/59-revoke-and-stop-tree/group-eperm-2026-11-06/LOG.md)和原始证据归档保留。分支已安全ff85def，未覆盖未提交工作；最终正常hook已通过，独立整合尚待完成，保持open与当前认领。不改README/SYNC/map，不推送或操作GitHub。

最终代码提交 `b16f50f0759a8bd1372b732fce856c89b771fb6d`；原生git commit hook完整pnpm check一次通过，实际提交树与预检暂存树均为 `731c69ba99fe6692f06a6aeda0ba2ea2755c92dc`。frontend326／Gateway48／fixture106、desktop775／0／18ignored、platform lib36／0、supervisor30／0及其余workspace通过，两个原真实writer用例均PASS；原始输出与绑定见[本轮最终结果](../deliveries/59-revoke-and-stop-tree/group-eperm-2026-11-06/RESULT.md)。hook后仅追加文档与回执，产品源码未变；原合并失败、分配夹具INCOMPLETE、手工compare INVALID与工具标签局限全部保留。State继续open，接受与关闭交独立merger／协调者。

## Closeout record（2026-11-06，强制终止后的观察修复）

来源 `640bfe4a140bc44b5f4fb29c9d91b4537aee1726`、代码 `b16f50f0759a8bd1372b732fce856c89b771fb6d` 经 fresh merger 独立核对后整合至 `01053e7fa05a4255c04f63909d118b51b83bd2c3`。已经尝试强制终止后的短暂权限拒绝，现在使用原有收束截止继续只读观察；未知时不追加信号，到期仍保留未确认及实际强杀事实。原始身份核对、未强杀时拒绝及其他错误的门禁继续成立。57 前置已关闭，本轮相关验收与必需检查已核对，本票再次本地 closed／completed。

真实有限 C writer 经过 Supervisor／Stop1500ms 得到实际 RED→GREEN，RSS、启动时间、cwd 与进程组有绑定。正常完整 hook 通过，含原宿主与监督器 writer 两例；复用同一产品的 Desktop 775、platform lib 36、supervisor 30 及其余零失败结果，Node 326／48／106 全过。forced／wait_to_poll CRAP 为9／1、覆盖100%，Dryer阈值0.8无重复，三个有原始断言归属的手工变异均有效 KILLED。来源252份归档及299个非归档文件绑定经独立回读。详见[整合审计与完整门禁适用性](../deliveries/59-revoke-and-stop-tree/checks/merge-group-eperm-20261106-1/RESULT.md)。

保留原无限 writer 门禁的首失败，其具体 PID／syscall 时点仍无法回补。08:39未编译的合成测试准备快照与09:00实际RED全文哈希不同，准确合成RED源码快照缺口单列；本次接受依据为完整绑定的真实C来源链、当前完整检查、覆盖与正式变异。旧 Bash 分配尝试 INCOMPLETE、两项计划不一致的 INVALID、工具K标签和全部原件继续保留。50–75技术交付之外的47／76用户接受、真实数据区处置与远端同步仍按原边界执行。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选的 Spec 3–5、Standards 3 发现终端最终授权、撤销后输入、重启身份及 Stop／Keep 边界缺陷。本票据此重开，原验收、关闭记录及检查证据按历史保留。[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)

## 终端生命周期修复整合（2026-11-07，保持 open）

真实删除规则入口与终端最终取授权及派发共用实例表锁。删除先提交时新实例没有旧权限。派发先发生时停止依赖实例，停止记录写入失败也拒绝新 stdin。

产品 `aca3edff` 随来源 `d0126703` 快进进入本地集成分支。实现已整合，待受影响独立复审。[整合记录与验证原件](../integrations/64-review-lifecycle-2026-11-07/README.md)

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                 | 适用证据                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 停止、收窄／撤销与最终派发、模型发送同一边界生效     | Delivery record「验收逐项」`run_manager::tests::stop::*`、`store::approvals::tests::*`；终端派发与删规则同锁、撤销后拒绝输入见[终端生命周期修复](../deliveries/64-interactive-terminal/review-7dfd-20261107/RESULT.md) `aca3edff`（10 RED → 11 GREEN，[整合](../integrations/64-review-lifecycle-2026-11-07/README.md)）；当前 hook |
| 2 宽限先协作再强制；停止请求与实际退出／信号分存       | 平台、监督器、宿主三层用例；[强杀后观察修复](../deliveries/59-revoke-and-stop-tree/checks/merge-group-eperm-20261106-1/RESULT.md)；当前 hook                                                                                                                                                                                        |
| 3 核对后代、后台 writer 与孤儿                         | 同上，另有 2026-11-06 剩余归属覆盖、writer／fixture readiness 各轮；当前 hook                                                                                                                                                                                                                                                       |
| 4 PID 复用或身份不明不误杀，显示停止未决并保持占用     | 同上；当前 hook                                                                                                                                                                                                                                                                                                                     |
| 5 真实入口验证各交错、握手失败、迟到结果与缺口写入失败 | 同上；`aca3edff` 补齐终端入口的 Stop／Keep 归属与撤销后输入；当前 hook                                                                                                                                                                                                                                                              |

- 复审映射：票头「待受影响独立复审」实际由 [review-fixed-20261107](../deliveries/p1-coordinator/review-fixed-20261107/README.md) 覆盖（范围 `7dfd0a07..ccf3f654`，含 `aca3edff`；`spec-evidence.md:26` 核对终端生命周期，无新发现）。其后 66 的 `1cfe57ac` 对 `services.rs` 的改动由 [review-final-20261108](../deliveries/p1-coordinator/review-final-20261108/README.md) 覆盖，`8b15659e` 的测试诊断改动由 [review-8b14d6d6](../deliveries/p1-coordinator/review-8b14d6d6-20261109/) 覆盖。`aca3edff` 的 GREEN 身份因此过时，由当前 hook 覆盖。
- 残余风险：gateway-loss 偶发失败根因未定，诊断认定那次失败不构成 59 的证据缺陷，接受理由见 65 本日关闭记录。
- 前置：57 已于本日先行关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。
