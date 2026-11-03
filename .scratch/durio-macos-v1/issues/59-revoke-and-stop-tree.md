# 59：撤销授权与停止进程树

ID: 59
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-04 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-59-revoke-and-stop-tree，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 57
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-04（实施完成，待协调者整合核对）
Implementation commits: a3c82d38, 63d9c8a5, 7164ee38；合并 c8280db7（并入 codex/p1-remaining 408f7630，含票 58 交叉修复）；记录见最后一个 docs 提交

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

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：回归修复交接（协调者登记）：macOS 上单次 `killpg(SIGKILL)` 可能漏掉同一时刻正在 fork 的子进程（内核探针与现场见 `deliveries/p1-fix-supervisor-stop-flake/`）；执行监督器已改为重复 killpg 直至 ESRCH／仅剩僵尸，并在 kill_all 后等全部命令任务结束。`gateway.rs` 的 `terminate` 与 `toolchain.rs` 登录 shell 超时路径仍只发一次 kill（Gateway 漏掉时报 `Lingering`，不误报已收束），由本票的停止进程树统一处理。
- 2026-11-04：票 57 交接（协调者登记）：撤销加在 `effective` 的过滤和派发锁内的 halted；规则删除要让 `workspace_rule_set.version` 加一。
- 2026-11-04：前置 57 已关闭，认领实施；本票分支 `codex/p1-59-revoke-and-stop-tree`。未推送、未写 GitHub。
- 2026-11-04：协调者通知票 58 已整合；按通知把 `codex/p1-remaining`（`408f7630`）并入本票分支（合并 `c8280db7`，本票迁移为第 21 条），先写失败用例再实现停止／撤销与暂停的交叉（RED `red-pause-cross-2`）。
- 2026-11-04：实施完成，代码提交 `a3c82d38`、`63d9c8a5`、`c8280db7`（合并）、`7164ee38`，记录与证据见 Delivery record；State 保持 open，待协调者整合核对。未推送、未写 GitHub。
- 2026-11-04：按协调者核对意见修复「停止后界面仍显示暂停」：停止与暂停结束同一事务、同一派发锁（结束方式 `stopped`，迁移 21 重建 `run_pause`／`run_control`）；先写失败用例，见 Delivery record「更正」。未再并入集成分支，未推送。
- 2026-11-04：merger 把 `codex/p1-remaining`（`7eddac4b`，含票 60）并入本票分支，合并 `4711f51a`；本票迁移移到票 60 之后，最终为第 22 条（`-- 票 59：`）；`PROTOCOL_VERSION` 保持 6（本票未改 Gateway 控制协议）。合并中改动、新增用例与检查输出见合并提交说明与 `deliveries/59-revoke-and-stop-tree/checks/merge-2/`。未推送、未写 GitHub。
