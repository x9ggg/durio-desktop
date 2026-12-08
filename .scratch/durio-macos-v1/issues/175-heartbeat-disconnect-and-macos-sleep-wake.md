# 175：高优控制／心跳失联观测与 macOS 休眠／唤醒 5s 核对恢复

ID: 175
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: 172, 173, 174
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 4，Blocked by [172](172-pause-boundary-and-write-lease-handover.md)、[173](173-run-queue-concurrency-and-followup-turns.md)、[174](174-task-stop-caps-managed-jobs-and-suspend.md)；**无 Schema 迁移**，**Wire `PROTOCOL_VERSION 17 → 18`**）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)（Q7、默认值段）、[票 20 Answer](20-workbench-prototype.md#answer)、[ADR 0003](../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 与 [测试约定](../../../docs/agents/testing.md)。

## What to build

落地高优先级控制／心跳失联观测与 macOS 电源休眠／唤醒安全核对机制：① 分离 `失联（Disconnected）` 观测态与真实进程 EOF 死亡终结，改造控制通道消除无界 FIFO 饥饿（确保 `Ping`/`Stop`/`Pause`/`Revoke` 优先且读写独立进展），引入 `connection_epoch` 与 `power_epoch` 在 Relay、工具派发与远端启动点拦截旧代次堆积动作；② 统一单向 Host → Peer `Ping`／Peer → Host `Pong`（5s×3）心跳协议，以对端事件上界＋宿主耐久 ACK 核对状态（缺序号严格记 `TraceGap`，不伪造重放）；③ 新增具完整 observer token 所有权与 teardown 的 `apps/desktop/src-tauri/src/native_power.rs` 监听 `NSWorkspaceWillSleepNotification` 与 `NSWorkspaceDidWakeNotification`；④ 将 Gateway `runEvents.ts` 的 5s ACK 超时与宿主计时器改为单调＋休眠感知时钟（保留队列条数上限与写背压独立有界，审批绝对期限仍按墙钟核验），唤醒进入 `Rechecking` 5s 核对窗并严格保留休眠前的手动暂停／停止／挂起意图。

## Blocked by

- [172：派发屏障、Gateway 步边界暂停与写入占用交接](172-pause-boundary-and-write-lease-handover.md)
- [173：原子队列调度、并发上限与 Pi `followUp()` 身份协议](173-run-queue-concurrency-and-followup-turns.md)
- [174：单作业专属监督器拓扑、任务级停止、上限与挂起收束](174-task-stop-caps-managed-jobs-and-suspend.md)

## Scope & Implementation Contracts

- **Wire Protocol 升级（`PROTOCOL_VERSION 17 → 18`，统一单向心跳契约，P0-8）**：
  - `crates/protocol/src/control.rs`：
    - `HostFrame` 新增 `Ping { seq: u64, sent_monotonic_ms: u64, connection_epoch: u64 }` 与 `PowerState { state: HostPowerState, power_epoch: u64 }`（`Sleeping | Awake`）；
    - `GatewayFrame` 新增 `Pong { seq: u64, connection_epoch: u64, run_event_high_water: Vec<RunEventWater> }`（回报各活 Run 已发事件最高序号，供宿主与耐久 ACK 核对）；
  - `crates/protocol/src/supervisor.rs`：
    - `SupervisorCommand` 新增 `Ping { seq: u64, sent_monotonic_ms: u64, connection_epoch: u64 }`；
    - `SupervisorFrame` 新增 `Pong { seq: u64, connection_epoch: u64, active_execs: Vec<u64> }`；
  - 同步运行 `pnpm protocol:gen`，并更新手写 `packages/gateway/src/hostFrame.ts`、`control.ts` 与 `crates/supervisor/`。
- **控制通道优先级、读写隔离与 `epoch` 派发封堵（P0-8）**：
  - 整改 `apps/desktop/src-tauri/src/gateway.rs:199–207,865–884`（及 `supervisor.rs` 发送通道）：将控制／心跳帧（`Ping`、`PauseRun`、`AbortRun`、`PowerState`、`Stop`、`Suspend`）与普通数据帧（`FollowUp`、`RunEventsAcked`、普通输出）分离为高／低优先级或有界背压队列，且读写循环独立推进，确保阻塞写绝不扣住读循环或饿死心跳与停止命令。
  - **分离失联观测态与真实 EOF 终结**：
    - 保留真实 EOF／进程退出走既有 `RunFailureStage::Gateway` 崩溃收束路径（`run_manager.rs:2208–2240`）；
    - 连续 3 次心跳超时（单处常量 `HEARTBEAT_INTERVAL = 5s`、`HEARTBEAT_MAX_MISSED = 3`，支持测试注入短周期）进入**独立的 `失联（Disconnected）` 观测态**——递增 `connection_epoch`，**不立即 drain fail 活 Run**，但立刻封锁新步骤派发、队列出队、Relay 最终模型发送与工具／Exec 最终启动点（防止已缓冲指令在进程 `SIGCONT` 恢复后越权执行），同时完整保留既有写入占用与并发名额。
  - **核对后恢复而非凭裸 Pong 开闸**：收到匹配当前 `connection_epoch` 的有效 `Pong` 时，宿主核对 `run_event_high_water`／`active_execs` 与宿主耐久 ACK 及未确认窗口——由于当前 Gateway ACK 表无事件载荷重放（`packages/gateway/src/runEvents.ts:25–29`），若发现序号缺口则严格记 `TraceGap` 并阻断依赖该缺口的后续动作（不伪造完整历史）；仅全部核对一致才解除失联观测态。
- **macOS 电源通知观察者（`apps/desktop/src-tauri/src/native_power.rs`，硬化 #5）**：
  - 向 `NSWorkspace.sharedWorkspace.notificationCenter` 注册 `NSWorkspaceWillSleepNotification` 与 `NSWorkspaceDidWakeNotification`：
    - 显式设计并管理 observer／token 所有权（主线程安装与注销、`Drop`/shutdown 时移除 observer 释放对象、准确验证 selector 与 ObjC 块／方法 ABI、第二项注册失败时自动回滚第一项、回调全程 `catch_unwind` 防 panic 跨 ABI）；
    - 回调仅向宿主协调器发布轻量 `PowerEvent::{WillSleep, DidWake}`，宿主未 Ready 或已进入 shutdown 时直接丢弃旧 generation 事件，绝不在主线程回调中阻塞 I/O 或拿重锁。
  - 宿主协调器暴露可注入纯驱动入口 `handle_power_event(PowerEvent)`，供确定性自动化测试覆盖。
- **休眠感知单调时钟与独立有界背压（P0-8、硬化 #5）**：
  - 改造 `packages/gateway/src/runEvents.ts`：默认时间源由 `Date.now()` 改为单调时钟（`performance.now()`），响应 `HostFrame::PowerState` 在 `Sleeping` 期间冻结时间窗口计分（`ACK_LIMITS.ms = 5000`），`Awake` 后恢复计分；**同时保持队列条数上限（`ACK_LIMITS.events = 1000`）与底层写背压独立有界**，绝不因休眠时钟放开内存无界堆积。
  - 宿主同步在 `WillSleep` 时递增 `power_epoch`、冻结心跳／事件重排计分，**但审批与授权的绝对墙钟过期时刻（`expires_at`）严格保持真实时间核验**（票 10：休眠不冻结授权期限）；停止宽限升级与外部效果核对明确独立计时，不在睡眠期静默跳过核实。
- **`WillSleep` → `DidWake` → `Rechecking` 5s 核对状态机（P0-8）**：
  - `WillSleep`：递增 `power_epoch`、下发 `PowerState::Sleeping`、停止派发新步与新出队（不强杀在途进程，不写入假的用户手动暂停）。
  - `DidWake`：递增 `power_epoch`、下发 `PowerState::Awake`、进入 **`Rechecking`（唤醒核对中，绝不立即开闸）** 状态（窗口 `WAKE_RECONCILE_WINDOW = 5s`），拒收一切旧 `power_epoch` 的 `Pong`/超时/快照，逐项核验：
    1. Gateway 与各活跃 Supervisor 在本轮 `epoch` 的心跳响应、进程身份 `(pid, started_micros)` 与事件上界／ACK 连续性；
    2. 各活 Run、待审批与独立作业的授权有效期与外部效果状态；
  - **严格保留既有意图**：手动暂停 Run 唤醒后保持 `Paused`；已受理停止继续收束（不被迟到 `running` 快照撤销）；已挂起进程组保持 `Suspended`；原允许推进且本轮 `epoch` 核对全通者提交恢复原调度；核对失败（连接不可恢复、进程消失、授权过期、序号缺口）转待核对／重建态。
- **前端观测呈现**：
  - 在 `GlobalBanners.tsx`、`FloatingRunBar.tsx`、`ChatStreamView.tsx` 清晰区分 `失联观测态`、`唤醒核对中` 与 `已暂停`/`已停止`。

## Acceptance Criteria

- [ ] 真实进程冻结测试（向真实 Gateway 与 Supervisor 发送 `SIGSTOP`）证明：
  1. 连续 3 次心跳未应答进入 `失联` 观测态（非崩溃 fail），阻塞新步骤／队列出队／Relay 新模型请求，且已堆积在旧 `epoch` 的派发在 `SIGCONT` 恢复后被拒绝不误执行；
  2. `Stop`/`Ping` 优先级测试证明在大量普通事件／`FollowUp` 压力下不被饿死；
  3. `SIGCONT` 后核对本轮 `Pong` 与事件上界一致才恢复观测；存在序号缺口记 `TraceGap`。
- [ ] `packages/gateway/src/runEvents.test.ts` 证明：`Sleeping` 超过 5s 后 `Awake` 不触发时间误杀；真实非休眠滞后 >5s、未确认事件 >1000 条或写背压仍独立触发中止。
- [ ] `handle_power_event` 状态机与边缘竞态测试完整覆盖：
  1. 活跃 Run + 核对全通 → 自动恢复；手动暂停 → 保持 `Paused`；已受理停止 + 迟到 `running` 快照 → 保持停止；已挂起进程组 → 保持 `Suspended`；授权／审批绝对期限过期 → 转失效待核对；
  2. **竞态与异常边缘**：漏收 `WillSleep` 直接收到 `DidWake`、`Awake` 与缓冲 ACK 到达先后颠倒、核对期内发生二次睡眠、核对期间用户触发 `stop`/`revoke`/`quit` 优先胜出。
- [ ] `native_power.rs` 测试覆盖注册与回调顺序、重复安装拒绝、部分失败回滚、注销后忽略回调及 shutdown 忽略旧事件；完整 `pnpm check` exit 0（含 `protocol:check` 与 `hostFrame.ts` 测试），既有测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 4，Blocked by `172, 173, 174`，无 Schema 迁移），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-8 与重要硬化 #5）修订：Wire 调整为 `PROTOCOL_VERSION 17 → 18`；分离失联观测态与 EOF 终结、明确高优控制／心跳队列与单向 `Ping`/`Pong`（含事件上界核对与 `TraceGap`）、加入 `connection_epoch`/`power_epoch` 封堵旧派发、明确 `native_power.rs` observer 所有权与 teardown、保留 `runEvents.ts` 数量与写背压独立有界，并补齐漏收 Sleeping／二次睡眠／核对中 stop 等竞态验收。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 4 实现分支 `feat/175-heartbeat-disconnect-sleep-wake`（`162d1a133`，含合并 pre-commit 发现的 4 项并行测试同步与通道 EOF teardown 加固）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `5cea65843`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,926 通过／26 ignored**：`@durio/desktop` 989、`@durio/gateway` 75、`test:fixtures` 155、`durio-desktop` 1,558／22 ignored、`durio-platform` 102／4 ignored、`durio-protocol` 5、`durio-supervisor` 42；`SCHEMA_VERSION = 61`、`PROTOCOL_VERSION = 18`，`pnpm protocol:check` 通过）。实现与度量证据目录（2 组 RED→GREEN、CC ≤ 15、TS+Rust 变异 `KILLED`）：`/Users/nineofour/.gemini/antigravity-cli/brain/86628174-8fbe-4f58-a0de-405461132764/scratch/evidence/175/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08，用户接受并本地合入 `main`：用户在场真机 142s 休眠／唤醒手动验证 PASS（`sleep-sha256.txt` 19/19 OK）且已合入 `4370deecb` 修复 `supervisor.rs` 高频 Pong 测试排空稳定性（20/20 连续通过、3/3 变异全杀）；用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)与[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
