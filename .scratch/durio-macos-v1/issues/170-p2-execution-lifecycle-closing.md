# 执行生命周期全量闭环与跨模块接管（P2）

ID: 170
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: none
Parent: 01
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main，同步登记 P2 执行生命周期全部与跨模块接管两道门槛行通过；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

地图：[durio macOS 初版](../map.md)。本票是 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中最后两组核心执行门槛行——**「执行生命周期全部（票 10）」**与**「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」**——的专项实施规格，基于 `main`（`983f7b1a5`，产品代码 `4ffd8370d`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，既有自动检查 **2,809 通过** [Desktop TS 969、Gateway TS 65、Fixtures 155、Rust workspace 1,620]／26 ignored）。依据来自[票 10 Answer](10-execution-lifecycle.md#answer)、[票 08 Answer](08-security-boundaries.md#answer)、[票 09 Answer](09-file-git-recovery.md#answer)、[票 19 Answer](19-storage.md#answer)、[票 20 Answer](20-workbench-prototype.md#answer)、[票 21 Answer](21-macos-deployment.md#answer)、[票 23 Answer](23-quality-and-acceptance.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)、[执行生命周期参考研究](../../../docs/research/execution-lifecycle-reference.md)、[GLOSSARY.md](../../../GLOSSARY.md)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)、[测试约定](../../../docs/agents/testing.md)，以及 2026-12-05 用户全按推荐确认的 Q1–Q6 决议与经 `pat&mat` 派发 Codex（`durio-desktop-codex`）只读源码对照复审后的全部 P0-1–P0-9 与硬化终审裁定（见 Comments）。前置工作台 P2（[154](154-workbench-p2-closing.md)）、持久化 P2（[150](150-persistence-p2-closing.md)）与 UI 壳层对齐（[161](161-desktop-ui-shell-alignment.md)）均已合入 `main`，本票无阻塞。

## Question

在 `main`（`983f7b1a5`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，既有自动检查 **2,809 通过**／26 ignored）之上，闭环 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)中「执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两道门槛行的全部剩余能力，并同步补齐票 09 G5（多追加 Turn 与单输入多批次边界）：

1. **磁盘满与持久化失败保护**：建立贯穿启动、Blob、事务、Relay、批次结算与控制入口的结构化错误分类（绝不在满盘重启时误报核心库损坏）；多卷 `statfs` 预检与全局 `StorageFullGate` 横幅阻断新写入与新模型调用，同时修复停止与撤权路径使满盘绝不拦住真实进程收束或内存撤权封锁；清除全部静默写库吞错点。
2. **可等待暂停边界与写入占用交接**：确立按 Run／代次（`dispatch_epoch`）的可取消派发屏障（Gateway 步边界确认 + Relay／宿主工具最终派发拦截），使纯模型流与工具步均有真实可等待边界；通过「冻结代次 → 封存持久结算指定批次（失败持锁不丢）→ 核实无活跃 writer/可写作业 → 释放裸 `WriteLease`」原子转换释放占用；恢复预约绑定 `(pause_id, epoch)` 并支持与停止／撤销同拍竞争。
3. **双层队列与 Pi `followUp()` 串行身份协议**：落地全局／目录 FIFO 队列（原子认领 `queued → claiming → starting → dispatched | cancelled | reconcile_needed`，并发上限默认 2、设置页可调 1–4、调序与取消，单目录阻塞不波及无关项目），以及基于本机 `@earendil-works/pi-coding-agent@1.4.0` 原生 `followUp()` 的严格 one-at-a-time 串行身份关联协议（携带完整附件与规则编译载荷、独立 `Turn` 全表清除／FTS5／导出联动，并补齐票 09 G5）。
4. **单作业专属监督器拓扑、任务级停止、上限与进程组挂起**：从启动即令可保留为 Background Job 的实例（`dev_server` 与用户受管长命令）运行在专属单实例 supervisor（一对多保留历次 `terminal_instance` 历史）；落地任务级停止（逐项报告＋「停止任务及全部关联后台资源」）、终端 ≤20／作业 ≤10（计入预约＋运行＋挂起＋未决）、真实授权事实源与 `read_only_verified` 核验、按授权显式重启，以及 POSIX 正确的 `SIGSTOP`/`SIGCONT` 挂起与「挂起后停止」双路径收束。
5. **控制通道优先与双向心跳失联、macOS 休眠／唤醒核对**：分离失联观测态与 EOF 死亡，隔离高优先级控制／心跳发送队列并按 `connection_epoch`/`power_epoch` 封堵旧派发；通过具完整 observer 生命周期的 `native_power.rs` 监听 `NSWorkspaceWillSleepNotification` / `DidWakeNotification`，以单调＋休眠感知时钟替换 `Date.now()` 5s ACK 超时，唤醒后进入 `Rechecking` 5s 核对窗并严格保留原手动暂停／停止／挂起意图。
6. **宿主崩溃后的独立 Background Job 脱离存续与两段式安全重连**：在专属单作业 supervisor 启用 `staged → armed` 崩溃脱离存续（内置离线授权到期自停上限；普通 Run 工具仍随 EOF 停，主动退出先禁用脱离再协调停止）；落地 `prepare/commit/finalize` 双 token 轮换事务（存应用数据区 `jobs/` 运行时目录、排除 Time Machine 与完整备份）、先验 Supervisor 身份再查组长状态（支持自然退出补录与旧 PID 复用零信号拒接），并重构启动恢复为「先占全量冲突锁、再开放写入入口」。

## Answer

本规格落实[票 10](10-execution-lifecycle.md#answer)、[票 20](20-workbench-prototype.md#answer)与[票 23](23-quality-and-acceptance.md#answer)既有决议，2026-12-05 用户确认的 Q1–Q6 裁定，以及同日经 `pat&mat` 委托 Codex（`durio-desktop-codex`）只读源码对照复审并由调度者逐项回读源码核实后全部采纳的 P0-1–P0-9 与 6 项硬化修订（详见 Comments）。`ready-for-agent` 表示父规格与拆出的 7 张垂直实现子票（[171](171-disk-full-gate-and-storage-errors.md)–[177](177-execution-lifecycle-fault-and-native-acceptance.md)）已明确可供排期与实施，**不表示已批准开始实施或 P2 两行已通过**。来源适用顺序为：用户后续明确指示 → 本票 Comments 记录的 2026-12-05 Q1–Q6 与 Codex 复审硬化裁定 → 票 10／08／09／19／20／21／23／25 的现行 Answer（以[票 40 收口](40-scope-and-acceptance-consolidation.md#answer)为准）→ 本规格正文。

## Problem Statement

经 2026-12-05 对 `main`（`983f7b1a5`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`）全仓源码审计及 Codex 只读交叉核验，现有 P1＋P2 底座对照 P2 两道生命周期门槛行存在 6 类系统性缺口与隐藏竞态：

1. **磁盘满缺统一门禁且误伤重启与停止／撤权**：`store/startup.rs:157–161,226–237` 的 `check_integrity` 将任意查询错误转为 `StoreStartup::Damaged`（满盘异常重启可误入损坏移旁／建空库入口）；`terminal.rs:693–708,1058–1083` 停止实例使用 `Unrecorded::Refuse` 致写库失败时信号未发出；`run_manager.rs:945–980,1478–1539` 撤权先写库失败即跳过运行停止；且 `terminal.rs:1371–1405`、`run_manager.rs:472–475,3294–3296`、`recovery.rs:191–193,235–245`、`relay.rs:831–861,1024–1047`、`review.rs:58–66` 存在静默吞错或吞原始错误。
2. **暂停缺真实模型边界且释锁／恢复竞态未闭环**：`run_manager/pause.rs:327–330` 强依赖 `calls.peek().is_some()`，直接去掉会把零 ToolCall 的在途模型流误标 `Paused`，而用 HTTP 拒绝 Relay 又会令 Pi 报错终结 Run；`LiveRun.write` 在暂停期不释放，且 `HeldBatch/Settle`（`run_manager.rs:468–490`）析构失败时也会 drop lease、`WriteCoordinator::acquire` 靠 drop 退队无法安全处理获权与停止同拍。
3. **缺少统一队列认领与 Pi SDK `followUp()` 身份关联**：`store/turns.rs:222–236` 对同 Task 直接 `TaskBusy` 拒绝，无全局并发上限（默认 2、1–4）与持久化排队原子认领；本机 `@earendil-works/pi-coding-agent@1.4.0` 的 `AgentSession.followUp()` 无外部 ID、`queue_update` 按文本匹配、仅在 Agent Loop 空闲点消费，且 `store/turns.rs`、`cleanup.rs`、`fts.rs`、`erasure.rs` 均假设每 Run 仅关联单一触发 Turn。
4. **缺少单作业监督器拓扑、任务级停止、上限与 POSIX 正确挂起收束**：`run_manager/services.rs:234–241` 复用共享 Run supervisor（EOF 全停），运行中的子进程不能原地迁出监督器；`background_job` 强制 1:1 实例且 `source_run_id NOT NULL`；`terminal.rs:594–596,1149` 仅限 Run `dev_server` 且禁重启；`crates/platform/src/group.rs:121–158` 只发 `SIGTERM` 等待，对被 `SIGSTOP` 冻结的进程不会响应协作退出。
5. **控制通道无优先级／心跳且休眠唤醒会误杀活 Run**：`gateway.rs:199–207,865–884` 共用无界 FIFO，阻塞写可饿死心跳与 `Stop`；现有 `GatewayStatus::Disconnected`（`run_manager.rs:2208–2240`）立即 drain fail 全部 Run；无 `NSWorkspace` 电源监听且 `packages/gateway/src/runEvents.ts:36` 用 `Date.now()`（5s ACK 超时），整机唤醒瞬间误杀活 Run。
6. **宿主崩溃后后台作业全被杀且启动占锁模型不完整**：`crates/supervisor/src/main.rs:205–207` EOF 一律 `stop_all()`，`store/recovery.rs:233–257` 先标全部实例 `lost`，`run_manager/recovery.rs:90–105` 仅凭来源 Run 旧批次取锁（漏掉 `source_run_id = NULL`、无批次或多作业共享批次），且缺少可重启的 token 轮换事务与完整备份运行态隔离。

## Solution

在开工前先行冻结**三份跨票架构契约**（见下文 Implementation Decisions），并以 **6 个无 Schema／Wire Protocol 版本冲突波次、共 7 张垂直实现子票**（[171](171-disk-full-gate-and-storage-errors.md)–[177](177-execution-lifecycle-fault-and-native-acceptance.md)）逐层落地（Schema 单调演进 `v58 → v62`，Wire Protocol 单调演进 `v14 → v19`，每个波次至多 1 张票推进 Schema 或 Wire Protocol；所有 Wire 变更须同步 `pnpm protocol:gen`、`packages/gateway/src/hostFrame.ts` 手写解码与 `control.ts` 命令路由）：

- **Wave 1（共享派发／退出接口先行定界；推荐顺序集成 `171 → 172` 或严格接口冻结后并行）**：
  - **[票 171](171-disk-full-gate-and-storage-errors.md)**（无 Schema／无 Wire Protocol，仅 Tauri `app.rs` DTO）：贯穿启动、Blob、事务、Relay、批次结算与控制入口的结构化错误分类（防满盘误报损坏）、多卷 `statfs` 预检、全局 `StorageFullGate` 与横幅、修复满盘时终端停止与撤权被拦及全部静默写错点。
  - **[票 172](172-pause-boundary-and-write-lease-handover.md)**（Schema `v58 → v59`，**Wire `PROTOCOL_VERSION 14 → 15`**）：引入 `dispatch_epoch` 派发屏障与 Gateway `PauseRun`/`PausedAtBoundary` 步边界暂停确认、原子化的「冻结代次 → 封存结算批次（失败持锁）→ 释放裸 `WriteLease`」转换、绑定 `(pause_id, epoch)` 的可撤销恢复预约与新批次重验、`QuitPanel` 暂停态区分。
- **Wave 2（`173`，Blocked by `171, 172`）**：
  - **[票 173](173-run-queue-concurrency-and-followup-turns.md)**（Schema `v59 → v60`，**Wire `PROTOCOL_VERSION 15 → 16`**）：原子认领双层调度（`queued → claiming → starting → dispatched | cancelled | reconcile_needed`）、并发上限（默认 2，1–4 可调）与统一名额口径、非阻塞目录跳过、Pi SDK 1.4.0 严格 one-at-a-time 串行 `followUp()` 身份协议（携带附件与规则编译载荷）、独立 `Turn` 全表历史／清理／FTS5／彻底清除联动、票 09 G5 与 `FloatingRunBar` 队列 UI。
- **Wave 3（`174`，Blocked by `171, 173`）**：
  - **[票 174](174-task-stop-caps-managed-jobs-and-suspend.md)**（Schema `v60 → v61`，**Wire `PROTOCOL_VERSION 16 → 17`**）：**提前落地单作业专属监督器拓扑**（可保留的 `dev_server` 与受管长命令从启动即独立单实例 supervisor，一对多保留历次 `terminal_instance`）、任务级停止 `stop_task`（逐项报告＋「停止任务及全部关联后台资源」）、终端 ≤20／作业 ≤10（含预约＋运行＋挂起＋未决）、真实独立授权与 `read_only_verified` 核验及按授权重启、`SIGSTOP`/`SIGCONT` 挂起与「挂起后停止」双路径收束。
- **Wave 4（`175`，Blocked by `172, 173, 174`）**：
  - **[票 175](175-heartbeat-disconnect-and-macos-sleep-wake.md)**（无 Schema，**Wire `PROTOCOL_VERSION 17 → 18`**）：分离失联观测态与 EOF 终结、高优先级控制／心跳通道与单向 `Ping`/`Pong`（5s×3）、`connection_epoch`/`power_epoch` 封堵旧派发、具完整 observer 所有权与 teardown 的 `native_power.rs`（`willSleep`/`didWake`）、单调＋休眠感知时钟与 `Rechecking` 5s 核对窗（严格保留手动暂停／停止／挂起意图）。
- **Wave 5（`176`，Blocked by `174, 175`）**：
  - **[票 176](176-detached-background-job-crash-reattach.md)**（Schema `v61 → v62`，**Wire `PROTOCOL_VERSION 18 → 19`**）：专属单作业监督器 `staged → armed` 崩溃脱离存续（含离线授权期限自停边界）、`prepare/commit/finalize` 双 token 轮换事务（`jobs/` 排除完整备份与 Time Machine）、先验 Supervisor 身份再查组长状态（支持自然退出补录与 PID 复用零信号拒接）、重构启动恢复「先全量占锁再开写入入口」、完整备份运行态剥离与旧协议活作业兼容只停止通道。
- **Wave 6（`177`，Blocked by `171`–`176`）**：
  - **[票 177](177-execution-lifecycle-fault-and-native-acceptance.md)**（无 Schema／无 Protocol）：按 17 条票 10 场景 + 票 09 G5 + P2 两道门槛行建证据表，执行多卷真实 `hdiutil` 磁盘满、`SIGSTOP` 冻结、`SIGKILL` 重连／二次崩溃／PID 复用负对照、WebKit 回归、cmux 原生 `.app` 验收与用户在场真机休眠手动验证，出具交付报告供用户接受后登记 [P2 阶段清单](../../../docs/acceptance/stages/p2.md)。

## User Stories

1. As a 用户，I want 在数据卷、工作目录卷或外部备份目标卷空间耗尽时立刻在全局横幅看到受影响卷并阻断新写入与新模型调用，同时仍能停止在途运行与撤销授权，且满盘异常重启绝不被误报成数据库损坏，so that 极端磁盘故障下既不丢控制权也不误清数据。
2. As a 用户，I want 暂停正在执行的 Run（哪怕它正处于纯模型回复而没有工具调用），在其到达真实安全边界并完成批次结算后自动释放工作目录写入权，让同目录排队任务或文件恢复继续推进，等我恢复时再安全重排并核验磁盘变化，so that 暂停可控且绝不死锁目录。
3. As a 用户，I want 同时发起多条任务（默认并发 2，设置可调 1–4），清晰看到排队顺序与等待原因、随时调序或取消未开始项，并能在当前任务运行期间追加指示（含附件）让它在安全边界准确进入上下文，so that 多任务与长任务协同有序且控制请求始终优先。
4. As a 用户，I want 按任务一键停止当前 Task 的全部活跃与排队执行（并可选一并停止关联后台资源），也能将任意受管长命令或开发服务保留为独立 Background Job、按作业授权显式重启，或对终端进程组执行与 Agent 暂停分离的挂起／继续，so that 长进程与后台服务生命周期透明可控。
5. As a 用户，I want 当 Gateway／Supervisor 假死失联或 Mac 合盖休眠再唤醒时，durio 不因挂钟跳变误杀活任务、也不擅自继续我手动暂停的任务，而是在核对连接、进程与授权后再恢复或交我处理，so that 休眠与网络抖动下状态始终可信。
6. As a 用户，I want 当 durio 宿主意外崩溃重启后，我已确认保留的独立 Background Job 只要真实存活就能经身份与轮换凭证安全重连并维持写入锁（期间自然退出可补录真实退出码，旧 PID 复用绝不误杀，失联可按原授权重启），而在我主动退出应用时仍默认协调停止全部作业，so that 崩溃不丢后台服务且绝不留不可控孤儿。

## Implementation Decisions

### 三份跨票核心契约（开工前冻结）

#### 契约 A：统一存储错误、派发代次（Epoch）与写入归属转换状态机（`#171`、`#172`、`#175`）

1. **结构化存储错误与三大独立控制结果（`#171`）**：
   - 统一 `StorageErrorKind::{DiskFull, Corruption, IoOther}` 贯穿启动预检、SQLite 事务、Blob 写入、Relay 落盘、批次结算与控制入口：`SQLITE_FULL` 及**具可验证 `ENOSPC`／`StorageFull` OS 根因**的 `SQLITE_IOERR_WRITE` 分类为 `DiskFull`；`store/startup.rs:145–194,226–237` 的只读打开、版本读取与 `check_integrity` 仅在真实 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 或 `quick_check` 返回结构性损坏行时归为 `StoreStartup::Damaged`，绝不把 `DiskFull` 或普通 I/O 失败送进损坏移旁／新建空库恢复壳层。
   - 任何停止或撤权操作独立回报三项事实：**① 本次进程已封派发／已尝试收束**、**② 意图已耐久落盘**、**③ 进程收束已确认**。满盘写库失败时，用户停止与确认退出（`terminal.rs:693–708,1058–1083`）及审批／规则／模型撤权（`run_manager.rs:945–980,1478–1539`）**绝不因写库失败跳过运行停止或放行内存授权**——即时封住内存派发与授权边界、下发停止信号并写不可绕过的本地撤权隔离标记供重启核对（覆盖 `#176` 活作业）；而人工释放未决占用（`run_manager/recovery.rs:54–81`）仍须先可靠提交用户裁定。
   - `statfs` 预检按真实写入目标卷分别核验（应用数据区卷、目标 Workspace 卷及 `full_backup.rs` 外部目标父目录卷），`StorageFullState` 记录受影响卷集合与 `generation`；解封复检须确认故障条件消失且绝不自动重放此前被拒动作。
2. **可等待的派发屏障与 `dispatch_epoch`（`#172` + `#175`）**：
   - 每个 Run 维护单调 `dispatch_epoch`，结合全局 `connection_epoch` / `power_epoch` 守卫三处最终派发点：Gateway 下一步／追加派发、Relay 首发与重试最终发送（`relay.rs:747–775,839–868`）及宿主工具最终交出点。
   - 暂停不再依赖裸 `calls.peek().is_some()`，也不允许用普通 HTTP 错误拒绝 Relay 误杀原 Run：宿主向 Gateway 发送 `HostFrame::PauseRun { run_id, pause_id, epoch }`，Gateway 在当前模型流或工具步自然到达安全边界、且确定下一步与追加均已停住后回发 `RunEvent::PausedAtBoundary { pause_id, epoch }`；宿主同时验证本地工具门禁全部 `Parked` 且匹配当前 `pause_id`/`epoch` 后，方提交 `Paused`（若原模型流直接正常结束则返回 `Finished`，结束暂停记录为 `'ended'`）。
3. **可竞争的写入归属释放与恢复预约转换（`#172`）**：
   - 严格区分**裸 `WriteLease`**（目录写入权）与**开放 `ChangeBatch`**（仅首次实际写入时捕获基线）。
   - 暂停释放按唯一原子状态转换执行：`冻结当前 dispatch_epoch（禁止克隆新 WriteSlot，拒收迟到 ToolCall 与服务接管） → 封存并持久结算指定开放批次（结算失败则保留持锁未决项，修复 run_manager.rs:468–490 析构盲目 drop lease 缺陷） → 核实无活跃工具／未收束进程／未交接服务／同目录可写后台作业 → 释放 WriteLease 并持久化 run_pause.lease_released_at`。
   - 恢复在 `WriteCoordinator` 内创建绑定 `(pause_id, epoch)` 的可撤销预约令牌，保证 `stop`/`revoke` 在获权前或获权同拍到达均令预约失效并立即退让；重新获权先持裸 `WriteLease`，重验执行前提、权限／期限与磁盘版本变化（旧 edit／命令及适用旧批准失效，向 Provider 提供明确重新规划上下文），下次实际写入才开启新 `ChangeBatch`。

#### 契约 B：双层调度原子认领、Pi SDK 1.4.0 `followUp()` 身份协议与 Turn 全表联动（`#173`）

1. **原子认领与统一并发名额语义**：
   - `run_queue` 显式区分 `queued → claiming → starting → dispatched | cancelled | reconcile_needed` 并绑定 `command_receipt` 幂等收据。在单一调度协调锁下原子完成：并发名额核对、实际重叠 `WriteScope` 预约、`run_queue` CAS、`stop_task`/`QuitPanel` 检查及 `StorageFull`/`Power` 门禁检查。取消赢时保证零 Provider 启动；启动赢时无缝转入 Run stop；崩溃重启后，确认未交出的 `queued` 条目默认**不自动启动**（保留为待用户确认启动或取消），交出未知的 `claiming`/`starting` 标 `reconcile_needed` 待核对。
   - **名额口径统一**：活跃推进中 Run、正在暂停、恢复已获权与仍可能推进的失联 Run 计入 `max_concurrent_runs`（1–4，默认 2）；已确认 `Paused` 且已释放 `WriteLease` 的 Run 回收并发名额，恢复时重新竞争名额与写锁（且优先于同目录后续新请求，不被插队饿死）；调低上限不强杀在途 Run，仅限制新出队；目录写入占用与停止未决独立按 `WriteScope` 判定，绝不阻塞无关项目。低空间预检或磁盘满一律拒绝新受理（与 `#171` 严格一致，绝不静默入队或解封自动重放）。
2. **Pi SDK 1.4.0 `followUp()` 串行身份关联与附件载荷**：
   - 对照本机 `@earendil-works/pi-coding-agent@1.4.0`（`AgentSession.followUp(text, images?, {source?}) -> Promise<QueuedInputDisposition>`，无外部 ID、在 `agent-loop.js:145–212` 空闲点消费）：Gateway 对每个 Run 强制**严格 one-at-a-time 串行在途追加**——仅允许 Durio 宿主发起追加，每次最多向 SDK 交付 1 条待消费追加项并锁定其 `followup_id`，待 SDK 事件确认为该唯一在途项进入上下文后才回发 `RunEvent::FollowUpAdopted { followup_id, turn_id }` 并投递下一条，彻底杜绝同文本下标碰撞。
   - `HostFrame::FollowUp` 携带经既有 `turn_context` 快照与编译入口产出的结构化提示载荷（含附件、选区与规则准备结果），绝不只传裸字符串；`FollowUpAdopted` 仅表示已进入模型上下文，实际 `ModelRequest` 另由 Relay 记账，宿主须在下一步归属生效前提交 `FollowUpAdopted`。初始化中（异步 `createSession` 尚未就绪）的追加在 Gateway 串行队列缓冲；最后一次 drain 与 `Finished` 之间未消费的追加显式回报 `FollowUpUnconsumed` 并保留给用户选择排作新 Run，不静默丢失。
3. **独立 `Turn` 关系清单与票 09 G5**：
   - 统一维护「Run 主触发 Turn + `run_followup` 关联 Turn」关系清单，同步接入 `store/turns.rs`、`store/cleanup.rs`（同事务清理追加 Turn 正文、附件、Blob 与 FTS5）、`store/erasure.rs`、`store/project_erasure.rs`（preview/count、leaf-first 删除、阻塞者与队列引用保护）、导出与账本重放。
   - 票 09 G5 分别证明：① 多条追加 Turn 按真实采用顺序与写入边界生效；② 单条输入跨两个实际开启的 `ChangeBatch`（保留既有同 Run 复用开放批次行为，不在收到消息瞬间凭空建检查点）。

#### 契约 C：单作业专属监督器拓扑、独立授权与挂起收束、两段式崩溃重连事务（`#174`、`#175`、`#176`）

1. **单作业专属监督器拓扑提前至 `#174`**：
   - 可被保留为独立 Background Job 的实例（含 Run 的 `dev_server` 与用户受管长命令）**从启动即运行在各自专属单实例 supervisor 进程中**（独立运行时目录，不随来源 Run 临时目录清理），接管前仍遵守原 Run／用户终端归属与 EOF 停止；接管只变更宿主归属与独立授权绑定，无需跨进程迁移已运行子进程。普通 Run 一次性 `bash` 命令不在专属监督器内，不可原地声称转后台，明确拒绝或提示按授权收束后新建受管长命令。
   - 将 `background_job` 演进为对历次 `terminal_instance` 的**一对多稳定关联**（保留历史旧实例与拒绝旧实例控制，不因重启覆盖旧进程事实）。
2. **独立授权事实源、`read_only_verified` 与离线期限硬边界（`#174` + `#176`）**：
   - 独立作业绑定真实持久化作业授权记录（核对启动 Seatbelt profile 等价性、附加可写路径、目录身份、共享 Git 资源、规则／审批撤销及过期期限）；历史不可证明者一律按**可写**处理，绝不凭 `dev server` 名称或无输出推定只读。用户终端转可写作业前须先持有原子 `WriteScope` 占用或收束后重获占用启动。
   - 脱离监督器携带宿主下发的绝对授权截止时刻 `grant_expires_at`（限时授权在宿主离线期间到期由监督器自主收束停止，杜绝无限窗口）。
3. **进程组挂起与「挂起后停止」POSIX 双策略（`#174`）**：
   - 修正 `crates/platform/src/group.rs:121–158`：挂起态进程组不响应 `SIGTERM`，因此停止挂起进程定义有界双策略——① 允许协作退出的非写保护进程：同控制代次核身后发 `SIGTERM` 并仅为收束附发 `SIGCONT`，宽限满升 `SIGKILL`；② 必须阻止 writer 再推进的写入进程：核身后直接 `SIGKILL` 强制收束并如实标 `forced: true`。上限（终端 ≤20、作业 ≤10）计入 `预约 + 运行 + 挂起 + 收束未决` 四态。
4. **控制通道优先、心跳与 macOS 电源观察者（`#175`）**：
   - 统一单向心跳契约：Host → Peer `Ping { seq, sent_monotonic_ms }` / Peer → Host `Pong { seq }`（5s×3）；控制通道采用高优先级控制／心跳队列或读写独立有界背压，避免 `Ping`/`Stop`/`Pause`/`Revoke` 被 `FollowUp`/`ACK` 阻塞；分离 `GatewayStatus::Disconnected`（失联观测态，封派发、保占用）与真实 EOF 终结；`Relay`／工具派发／远端启动点均校验 `connection_epoch` & `power_epoch`。
   - `native_power.rs` 显式持有 `NSWorkspace.sharedWorkspace.notificationCenter` observer token，主线程安装／注销、部分失败回滚、`catch_unwind`、未就绪与 shutdown 忽略旧事件；唤醒后进 `Rechecking` 核对对端事件上界与宿主耐久 ACK（缺序号记 `TraceGap`，不伪造重放；`runEvents.ts` 队列长度与写背压仍独立有界）。
5. **两段式可重启 Token 轮换、先验 Supervisor 再查组长与启动先占锁（`#176`）**：
   - **Prepare / Commit / Finalize 轮换事务**：带 `generation` 与 `tx_id`，先原子写并 `fsync` 目录保存「当前 + 候选」双 token 与 `core.db` 双摘要 → 向已验真监督器发幂等 `Reattach` → 双方确认后再退役旧凭证，任意点二次崩溃可幂等恢复。接管显式分 `staged → armed`；`QuitPanel` 确认退出前先持久记录退出意图并下发 `DisableDetachOnCrash` 再 `Stop`。
   - **先验 Supervisor 身份，再查组长状态**：校验短路径 `jobs/<16-hex>.sock`（核对原始 `sun_path` 字节含终止符 `< 104B`、禁止启动时直接 unlink 活 socket、排除 Time Machine 与完整备份）、socket 对端与 `supervisor_pid`/`supervisor_started_micros`（及 boot/job/instance/exec 绑定），认证后查询 `Reattached`——组长已自然退出（`alive == false`）时安全补录退出与收束事实（`collection == Pending` 仍持锁）；身份不符／旧 PID 复用／token 失败则拒接且绝不发任何信号；授权已失效则走只允许停止通道。
   - **启动先全量占锁再开写入入口**：重构 `store/recovery.rs` + `run_manager/recovery.rs`，扫描全部未决与可重连作业（含 `source_run_id = NULL`、无批次、多作业共享批次），去重登记全部冲突 `WriteScope` 后再开放新 Run／文件恢复入口；独立实例支持人工释放；完整备份导入时剥离历史运行时重连字段，本地运行时注册表阻止存在活作业时还原备份／新建空库（沿用 `host.rs:1097–1190`）；保留旧协议活作业升级时的兼容只停止通道。

### 共同不变量

- **术语与结论单源**：严格遵循 `GLOSSARY.md` 与 `CODING_STANDARDS.md`，所有维度（Session／Task／Run 阶段／等待原因／连接观测／作业与进程／控制结果）分别表达。
- **手写 Gateway 解码同步**：每次提升 `PROTOCOL_VERSION`（`v14 → v19`），除运行 `pnpm protocol:gen` 与 `pnpm protocol:check` 外，必须同步更新手写 `packages/gateway/src/hostFrame.ts` 解码与 `packages/gateway/src/control.ts` 路由并补齐单测。
- **前向迁移与兼容性**：`SCHEMA_VERSION` 单调演进 `v58 → v62`，每版均单事务前向迁移、非空旧库保真测试、`PRAGMA foreign_key_check`、完整备份与项目彻底清除表清单同步更新。

## Sub-Ticket Plan（7 张垂直切片，6 波次无版本冲突 DAG）

| 子票                                                                                                      | 波次   | Blocked by                                                                                                                                                           | Schema 变更 | Wire Protocol 变更          | 核心交付                                                                                                                                                           |
| --------------------------------------------------------------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [171：磁盘满门禁、`statfs` 多卷预检与停止／撤权保活](171-disk-full-gate-and-storage-errors.md)            | Wave 1 | none（与 172 共享派发／退出接口，先定边界、顺序集成）                                                                                                                | 无          | 无（仅 Tauri `app.rs` DTO） | 统一 `DiskFull`/`Corruption` 分类（防启动误报损坏）、多卷 `statfs` 预检、全局 `StorageFullGate`、满盘停止／撤权不中断、清全部静默吞错                              |
| [172：派发屏障、Gateway 步边界暂停与写入占用交接](172-pause-boundary-and-write-lease-handover.md)         | Wave 1 | none（接续 171 顺序集成）                                                                                                                                            | `v58 → v59` | `v14 → v15`                 | `dispatch_epoch` 屏障、`PauseRun`/`PausedAtBoundary`、封存批次（失败持锁）再释裸 `WriteLease`、`(pause_id, epoch)` 恢复预约、`QuitPanel` 暂停态                    |
| [173：原子队列调度、并发上限与 Pi `followUp()` 身份协议](173-run-queue-concurrency-and-followup-turns.md) | Wave 2 | [171](171-disk-full-gate-and-storage-errors.md)、[172](172-pause-boundary-and-write-lease-handover.md)                                                               | `v59 → v60` | `v15 → v16`                 | `queued→claiming→starting→dispatched` 原子认领、并发 1–4 统一名额、Pi 1.4.0 串行 `followUp()` 含附件、Turn 全表清除／FTS5、票 09 G5、RunBar UI                     |
| [174：单作业监督器拓扑、任务级停止、上限与挂起收束](174-task-stop-caps-managed-jobs-and-suspend.md)       | Wave 3 | [171](171-disk-full-gate-and-storage-errors.md)、[173](173-run-queue-concurrency-and-followup-turns.md)                                                              | `v60 → v61` | `v16 → v17`                 | 可保留实例启动即单作业 supervisor、1:N 实例历史、`stop_task` 逐项报告、上限 20/10（四态计入）、真实授权与重启、`SIGSTOP`/`SIGCONT` 及挂起后停止双策略              |
| [175：高优控制／心跳失联观测与 macOS 休眠唤醒核对](175-heartbeat-disconnect-and-macos-sleep-wake.md)      | Wave 4 | [172](172-pause-boundary-and-write-lease-handover.md)、[173](173-run-queue-concurrency-and-followup-turns.md)、[174](174-task-stop-caps-managed-jobs-and-suspend.md) | 无          | `v17 → v18`                 | 分离失联观测与 EOF、高优控制／心跳通道（5s×3）、`epoch` 封堵旧派发、完整生命周期 `native_power.rs`、单调休眠感知时钟、`Rechecking` 5s 核对                         |
| [176：崩溃脱离监督器、两段式轮换重连与启动先占锁](176-detached-background-job-crash-reattach.md)          | Wave 5 | [174](174-task-stop-caps-managed-jobs-and-suspend.md)、[175](175-heartbeat-disconnect-and-macos-sleep-wake.md)                                                       | `v61 → v62` | `v18 → v19`                 | `staged→armed` 崩溃脱离＋离线到期自停、`prepare/commit/finalize` 双 token 轮换、先验 Supervisor 查自然退出／PID 复用拒接、启动先全量占锁、备份剥离与只停止升级通道 |
| [177：执行生命周期故障注入与 P2 双行双轨验收](177-execution-lifecycle-fault-and-native-acceptance.md)     | Wave 6 | [171](171-disk-full-gate-and-storage-errors.md)–[176](176-detached-background-job-crash-reattach.md)                                                                 | 无          | 无                          | 17 场景 + G5 + P2 两行证据表、多卷 `hdiutil`、`SIGSTOP`/`SIGKILL`/二次崩溃/PID 复用负对照、WebKit、cmux 原生验收与用户在场真机休眠手动确认                         |

## Testing Decisions

### 生命周期并发与回归评审硬契约

严格遵循 [docs/agents/testing.md](../../../docs/agents/testing.md) 的三项生命周期评审核对点（复用 `run_manager/tests.rs` 的 `GatedSupervisor`、`slow_command_running`、`RelayGapProbe` 等真实入口夹具）：

1. **真实缺陷来源**：故障与竞态测试必须经真实入口与真实时序窗口触发（禁止直接调用内部回调代替事件消费前窗口）。
2. **关键边界双向顺序皆有可观察证据**：满盘与停止／撤权、暂停结算失败与释锁、恢复获权与停止同拍、排队取消与原子认领、追加采用与暂停／中止、挂起态停止、`SIGSTOP` 冻结堆积派发与 `epoch` 拒绝、二次崩溃轮换、自然退出组长消失与 PID 复用，每组竞态的双向顺序均须有独立可观察断言。
3. **迟到通知／取消／持久化失败绝不掩盖副作用**：仅 UI 标签、发信号成功或测试条数不证明生命周期语义成立。

### 四层验证矩阵

1. **接缝 ①（Rust / Gateway / Desktop TS 单元测试与协议检查）**：全量 `scripts/agent-checks/heavy.sh pnpm check` exit 0，既有 **2,809 通过**／26 ignored 零回退，覆盖 Schema `v58 → v62` 逐版非空旧库迁移与 `PRAGMA foreign_key_check`、Wire `v14 → v19`（含 `hostFrame.ts`）编解码与版本拒收。
2. **接缝 ②（真实 OS 故障注入自动化验证）**：多卷真实 `hdiutil` 磁盘满（数据卷／Workspace 卷／外部备份卷，含绕过或穿过预检后的真实写入 `ENOSPC`）、`SIGSTOP` Gateway／Supervisor 心跳失联与堆积旧派发拦截、`SIGSTOP` 进程组挂起后停止、`SIGKILL` 宿主强杀＋活 Background Job 重连＋二次崩溃轮换＋自然退出补录＋旧 PID 复用与篡改 token 负对照＋长 `HOME` `sun_path` 校验。
3. **接缝 ③（Playwright WebKit 回归）**：在既有 10 组 WebKit 夹具之上新增生命周期 UI 组，覆盖 `900×640`／`1100×760`／`1280×820` 与 Custard／Husk 双主题下的横幅、RunBar 队列与三态追加、任务级停止、终端挂起／重连／重启及 QuitPanel 分项。
4. **接缝 ④（cmux 原生 `.app` + 用户在场真机休眠手动验收，票 177）**：开发构建 `.app` 原生实测与用户在场真实整机休眠／唤醒（携带活跃 Run、手动暂停 Run 与存活 Background Job），自动与手动证据严格分栏；未获用户显式接受前绝不登记 [p2.md](../../../docs/acceptance/stages/p2.md) 通过。

## Out of Scope

- **P3 多 Agent 协作与子 Worktree（[票 14](14-multi-agent.md#answer)）**：仅预留派生子任务停止挂钩接口，不实现 LangGraph 编排、子智能体派生或受管临时副本列表。
- **其他 P2 未实施模块**：多模型服务与路由（[票 15](15-model-services.md#answer)）、Skills／MCP／命令工具扩展（[票 16](16-extensions.md#answer)）、项目记忆（[票 18](18-project-memory.md#answer)）。
- **应用真正退出后的常驻守护进程**：遵守票 10（`10-execution-lifecycle.md:132`），用户经 `QuitPanel` 明确退出应用仍默认先禁用崩溃脱离再协调停止全部作业。
- **Codex App Server / Pi RPC 适配**：本轮面向既有 Pi SDK 控制侧路径；Pi RPC 属于 P3。
- **整机重启后的跨开机进程复活与自动重放工具**：机器重启后仅恢复持久化事实并由用户明确决定重建或按授权重启。

## Further Notes

- **Wave 1 集成纪律**：`171` 与 `172` 均会触及 `relay.rs`、`run_manager.rs` 与 `host/quit.rs` 的最终派发／结算／退出入口，实施时先确立统一错误与 `dispatch_epoch` 接口边界，按 `171 → 172` 顺序集成并各自通过完整 `pnpm check`。
- **按需读取入口**：[票 10 Answer](10-execution-lifecycle.md#answer)、[票 20 Answer](20-workbench-prototype.md#answer)、[P2 阶段清单](../../../docs/acceptance/stages/p2.md)、[P2 缺口盘点](../p2-gap-audit-2026-11-26.md)、[执行生命周期参考研究](../../../docs/research/execution-lifecycle-reference.md)、[测试约定](../../../docs/agents/testing.md)。

## Comments

- 2026-12-05：基于 `main`（`983f7b1a5`，产品 `4ffd8370d`，`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，2,809 通过／26 ignored）完成全仓源码审计，用户确认 Q1–Q6 全部推荐项并初版起草 `#170`–`#177`。
- 2026-12-05：按用户选择，经 `pat&mat` 派发独立 Codex 会话（`durio-desktop-codex`，请求 `durio-desktop-a5a0c8`）对照源码与本机 `@earendil-works/pi-coding-agent@1.4.0` 完成只读架构复审，检出 P0-1–P0-9 九项阻塞级架构缺陷、6 项重要硬化建议与 2 项边界澄清。经调度者逐条回读 `store/startup.rs`、`terminal.rs`、`run_manager/pause.rs`、`crates/platform/src/group.rs`、`run_manager/recovery.rs` 等源码核实全部成立，并全部采纳固化进修订版 `#170`–`#177`：
  1. **P0-1（满盘与停止／撤权／启动误报损坏）**：结构化 `StorageErrorKind` 贯穿启动与控制入口，修复 `store/startup.rs:145–194,226–237` 满盘误判 `Damaged`、`terminal.rs:693–708,1058–1083` 停止遇满盘拒发信号与 `run_manager.rs:945–980,1478–1539` 撤权写失败跳过运行控制；补齐多卷 `statfs` 与全部静默吞错点。
  2. **P0-2（纯模型流可等待暂停边界）**：在 `#172` 引入 `dispatch_epoch` 派发屏障与 Gateway `PauseRun`/`PausedAtBoundary` 步边界确认（Wire `PROTOCOL_VERSION` 演进前移至 `#172`：`14 → 15`，全链调整为 `14 → 19`），严禁用普通 HTTP 错误拒接 Relay 误杀原 Run。
  3. **P0-3（批次结算失败持锁与恢复竞争）**：区分裸 `WriteLease` 与开放 `ChangeBatch`，固化「冻结代次 → 封存结算批次（失败持锁不 drop lease）→ 释放」原子转换与绑定 `(pause_id, epoch)` 的可撤销恢复预约。
  4. **P0-4（Pi SDK 1.4.0 `followUp()` 身份协议与附件）**：按本机 SDK 1.4.0 真实空闲点语义确立 Gateway 严格 one-at-a-time 串行在途追加关联，Wire 携带经 `turn_context` 编译的附件与规则载荷，并补齐独立 `Turn` 的历史／清理／FTS5／彻底清除联动与票 09 G5 双场景。
  5. **P0-5（双层调度原子认领与名额口径）**：`run_queue` 细化为 `queued → claiming → starting → dispatched | cancelled | reconcile_needed`，统一并发名额（已释锁 `Paused` 回收名额、失联仍计入），崩溃后未交出排队项默认不自动重放，与 `#171` 满盘拒受理完全对齐。
  6. **P0-6（单作业监督器拓扑前移至 `#174`）**：可保留的 `dev_server` 与受管长命令从启动即运行于各自专属单实例 supervisor（独立运行时目录与 1:N `terminal_instance` 历史），消除运行中跨监督器迁进程不可行问题。
  7. **P0-7（独立授权事实源与离线期限）**：核对启动 Seatbelt profile 等价性、附加可写路径与目录身份（不可证明默认可写），用户终端转可写作业先证原子占锁，脱离监督器内置 `grant_expires_at` 离线到期自停边界。
  8. **P0-8（控制通道优先、心跳与电源观察者）**：分离 `Disconnected` 观测态与 EOF 终结，高优控制／心跳通道防饥饿，统一单向 Host→Peer `Ping`/`Pong`，`epoch` 封堵旧派发，`native_power.rs` 显式管理 observer 生命周期与 teardown。
  9. **P0-9（两段式 token 轮换、先验 Supervisor 查自然退出与启动先占锁）**：`prepare/commit/finalize` 双 token 轮换事务、接管 `staged → armed`、退出前先 `DisableDetachOnCrash`、先验 Supervisor 身份支持组长自然退出补录且绝不向未知 PID 发信号、启动先全量占锁（含 `source_run_id = NULL`）再开写入入口、完整备份剥离运行态与旧协议活作业只停止通道。
- 2026-12-05：完成 `#170`–`#177` 硬化修订并通过 `pnpm docs:check`（均维持 `Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施）。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-06：Wave 1–6 实现、独立双轴复审（Wave 2 / Wave 5 均 0 Blocking）、轨道 A 真实 OS 多卷 `hdiutil` + 进程／信号故障注入与轨道 B Playwright WebKit 11/11 回归全部完成并集成至 `int/p2-execution-lifecycle-170` @ `793a84d8236f82652070424c6891e78d258cc2ec`（`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`、全量 `pnpm check` **2,976 通过 / 0 失败 / 27 ignored**）。结构化交付报告已产出至 [deliveries/170-p2-execution-lifecycle/README.md](../deliveries/170-p2-execution-lifecycle/README.md)，外部产物校验清单归档于 `~/Durio-artifacts/170-p2-execution-lifecycle/SHA256SUMS.txt`（93 文件、`sha256: 94d364b4…`）。尚待 cmux 原生 `.app` 实测与用户在场真机休眠／唤醒手动确认及显式接受；`#170`–`#177` 全员维持 `State: open`，`main` 与 `docs/acceptance/stages/p2.md` 均未改动。
- 2026-12-08：完成两轮 cmux 原生 `.app` 验收与用户在场真机 142s 休眠／唤醒手动验证并归档至 [deliveries/170-p2-execution-lifecycle/native-20261208/README.md](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)。Round 1（`7071e2fb6`，65/65 校验通过）通过 S0/S1.1/S1.2/S2/S3/S4/S5 并捕获 `#172` S1.3 缺陷；修复已合入 `int/p2-execution-lifecycle-170` @ `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（含 `4370deecb` 测试稳定性修复，独立双轴复审 0 Blocking，真实 `.githooks/pre-commit` + 全量 `heavy.sh pnpm check` **2,979 通过 / 0 失败 / 27 ignored**，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`、`relay.rs` 未改动）；Round 2（`fbeb75f3b`，34/34 校验通过）定向复验 `R2-S0`/`S1.1`/`S1.2`/`S1.3`/`S1.3b`/`S5` 全部 6/6 PASS；用户在场真机休眠／唤醒（`sleep-sha256.txt` 19/19 校验通过）验证 142s 真实休眠与三态保活 PASS。`#170`–`#177` 维持 `State: open`，`main`（`95674f638`）与 `docs/acceptance/stages/p2.md` 均未改动，等待用户最终审阅与签收。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受父规格 `170` 与全部 7 张子票 `171`–`177`（最终候选产品提交 `fbeb75f3b`，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`，完整 `pnpm check` exit 0 共 **2,979 通过**／0 失败／27 ignored，四轮独立双轴 `code-review` 均 0 Blocking，自动化／OS 故障／WebKit、`cmux` 原生 R1+R2 与 142s 真机休眠手动验证全部通过，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)与[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 以 `git merge --ff-only` 快进至 `int/p2-execution-lifecycle-170`（保留 `int/p2-execution-lifecycle-170`，清理已合并的 `feat/171..177` 与 `fix/*` 分支）；`170`–`177` 本地置为 `closed`／`completed`；[P2 阶段清单](../../../docs/acceptance/stages/p2.md)登记「责任：执行生命周期全部（票 10）」与「跨模块：宿主崩溃、休眠、Background Job 接管（票 23）」两道门槛行通过（同时补齐票 09 G5）。未推送、未写 GitHub。
