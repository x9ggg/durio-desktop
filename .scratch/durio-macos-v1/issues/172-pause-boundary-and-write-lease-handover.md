# 172：派发屏障、Gateway 步边界暂停与 Workspace 写入占用交接

ID: 172
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: none
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 1，接续 [171](171-disk-full-gate-and-storage-errors.md) 顺序集成；**Schema `v58 → v59`**，**Wire `PROTOCOL_VERSION 14 → 15`**）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)（Q1、Q8）、[票 09 Answer](09-file-git-recovery.md#answer)、[票 20 Answer](20-workbench-prototype.md#answer)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 与 [测试约定](../../../docs/agents/testing.md)。

## What to build

落地可等待的真实暂停边界与安全可竞争的写入占用交接：① 引入按 Run／代次（`dispatch_epoch`）的可取消派发屏障与 Gateway 显式步边界暂停协议（`HostFrame::PauseRun` / `RunEvent::PausedAtBoundary`），确保纯模型流与工具步均在获得真实步边界停止证据后才确认 `Paused`（绝不直接删除 `calls.peek().is_some()` 误判在途流已停，也绝不用普通 HTTP 错误拒接 Relay 误杀原 Run）；② 区分裸 `WriteLease` 与开放 `ChangeBatch`，将「冻结代次 → 封存并持久结算指定批次（结算失败持锁不 drop）→ 核实无活跃 writer／同目录可写作业 → 释放裸 `WriteLease`」固化为原子转换；③ 恢复采用绑定 `(pause_id, epoch)` 的可撤销 `WriteCoordinator` 预约（安全处理获权与停止／撤销同拍竞争），重验权限与磁盘版本变化（旧补丁／命令／批准失效并给 Provider 重新规划入口），首次实际写入才开新 `ChangeBatch`；④ 更新 `QuitPanel` 区分暂停态 Run。

## Blocked by

None (Wave 1 与 `171` 共享 `relay.rs`/`run_manager.rs`/`host/quit.rs` 边界，按 `171 → 172` 顺序集成)

## Scope & Implementation Contracts

- **Core Store 前向迁移（`v58 → v59`）**：
  - 在 `run_pause` 表新增可空列 `lease_released_at INTEGER`、`lease_hold_reason TEXT` 与 `dispatch_epoch INTEGER NOT NULL DEFAULT 1`（单事务前向迁移，历史行完整可读，含非空旧库迁移测试与 `PRAGMA foreign_key_check`）。
- **Wire Protocol 升级（`PROTOCOL_VERSION 14 → 15`，P0-2）**：
  - `crates/protocol/src/control.rs`：
    - `HostFrame` 新增 `PauseRun { run_id: String, pause_id: String, epoch: u64 }` 与 `ResumeRun { run_id: String, pause_id: String, next_epoch: u64 }`；
    - `GatewayFrame::RunEvent` 新增 `RunEvent::PausedAtBoundary { pause_id: String, epoch: u64 }`；
  - 同步运行 `pnpm protocol:gen`，并更新手写 `packages/gateway/src/hostFrame.ts` 解码、`packages/gateway/src/control.ts` 路由与 `packages/gateway/src/piRuns.ts`。
- **可等待派发屏障与纯模型流暂停（P0-2）**：
  - 每个 `LiveRun` 维护单调 `dispatch_epoch`：Relay 首发与重试最终发送点（`relay.rs:747–775,839–868`）、Gateway 下一步模型请求／工具结果回传点与宿主工具最终派发点均校验当前 `dispatch_epoch`。
  - 宿主收到 `pause_run` 后冻结新派发并发送 `HostFrame::PauseRun { run_id, pause_id, epoch }`：
    - 若存在在途工具步，工具门禁等待全部在途工具步 `Parked`；
    - 若处于纯模型流（零 ToolCall），Gateway 不中断在途 HTTP 响应，但在当前响应结束后、开启下一轮模型调用或派发下一工具步之前停住并回发 `RunEvent::PausedAtBoundary { pause_id, epoch }`；若该模型响应直接结束 Run，则正常回发 `Finished`，宿主将 `run_pause` 结束为 `'ended'`；
    - **禁止**删除 `at_boundary` 检查直接宣告已暂停，也**禁止**靠 Relay 返 HTTP 4xx/5xx 拒绝导致 Pi 报模型错误终结 Run。
  - 宿主仅在确认「当前 `pause_id`/`epoch` 仍有效 + 本地全部工具步 `Parked` + 已收到 Gateway `PausedAtBoundary`（或工具全部停在宿主等待门禁）」后，才进入释放转换并提交 `Paused`。
- **可竞争的批次结算与 `WriteLease` 释放转换（P0-3）**：
  - 严格区分**裸 `WriteLease`**（占用目录写权）与**开放 `ChangeBatch`**（实际写入前才捕获基线）。
  - 修复 `run_manager.rs:468–490` `HeldBatch/Settle` 析构失败仍 drop lease 的漏洞，将释放固化为单一原子状态转换：
    1. 冻结当前 `dispatch_epoch`（拒绝基于旧代次克隆 `WriteSlot`、拒收迟到 `ToolCall`、服务接管与 writer 登记，所有路径走同一所有权判定）；
    2. 若存在开放 `ChangeBatch`，显式封存并经 `review::record_result` 持久结算该指定批次；**若结算失败（写库／盘满／捕获失败），该批次转为持锁未决项并保留 `WriteLease`，绝不释放给排队者**；
    3. 核实无在途工具、无未收束进程（`unsettled` 空）、无未交接服务、无同重叠 `WriteScope` 的活跃可写 Background Job；
    4. 全部满足时释放裸 `WriteLease` 并落 `run_pause.lease_released_at`；任一不满足则保留占用并落 `lease_hold_reason`。
- **可撤销恢复预约与版本重验（P0-3）**：
  - 在 `write_lease.rs` 引入绑定 `(pause_id, epoch)` 的可撤销预约令牌（替代裸 `select!` + drop 退队），保证 `stop`/`revoke` 无论发生在获权前还是与获权同拍到达，均立即使预约失效、交还锁且不开启新派发。
  - 恢复重新取得裸 `WriteLease` 后（暂不提前建批次），依次重验 `execution_basis()`、`workspace_usable()`、授权与审批有效期及暂停期间的磁盘版本变化：若期间文件被他 Run、用户编辑或文件恢复改写，使暂停前准备的旧编辑／命令与受影响旧批准失效，向 Gateway `ResumeRun` 注入变更核对说明作为明确重新规划输入；下次实际写入工具执行时再捕获基线建立**新的 `ChangeBatch`**。
  - 暂停期间审批答复到达绝不自动解除暂停。
- **`QuitPanel` 暂停态区分与前端展示**：
  - `host/quit.rs`、`QuitPanel.tsx`、`quitController.ts` 显式区分「已暂停 Run」与「运行中 Run」并在确认退出时一并协调停止；更新 `pauseView.ts`、`FloatingRunBar.tsx`、`ChatTurnControls.tsx` 如实展示写入占用释放／保留原因及恢复重排重验提示。

## Acceptance Criteria

- [ ] 非空 v58 核心库前向迁移到 v59 保真、`PRAGMA foreign_key_check` 零异常；Wire `v14 → v15`（含 `hostFrame.ts`）通过 `protocol:check` 与 Gateway 单测。
- [ ] 纯模型流（零 ToolCall）暂停测试证明：模型流在途期间严格保持「正在暂停」（绝不提前标 `Paused`），在模型响应到达安全边界且 Gateway 回发 `PausedAtBoundary` 后准确落入 `Paused`，原 Run 未因 HTTP 错误终结；若该响应直接终结 Run 则正常 `completed`。
- [ ] 写入归属交接与故障顺序测试证明：
  1. Run A 达边界且批次结算成功后释放 `WriteLease` → 同 Workspace 的 Run B 或文件恢复立即推进 → Run A 恢复重排队待 B 结束 → 取得裸 lease 并核对期间真实文件变化（旧批准／旧补丁失效、Provider 获重规划提示）→ 下次写入新建 `ChangeBatch`；
  2. Run A 批次结算失败时**绝不释放 `WriteLease`**，排队者 B 保持阻塞；
  3. 恢复获权与 `stop_run`/`revoke_approval` **两种竞态顺序**（获权前停止、获权同拍停止）均保证零新派发且锁干净释放；
  4. Run A 仍有未收束进程或同目录可写作业时保留占用并落 `lease_hold_reason`。
- [ ] 暂停期间审批答复到达绝不自动解除暂停；`QuitPanel` 区分暂停态与运行态 Run；完整 `pnpm check` exit 0，既有测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 1，Schema `v58 → v59`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-2、P0-3 与次要澄清 #1）修订：引入 `dispatch_epoch` 派发屏障与 Gateway `PauseRun`/`PausedAtBoundary` 步边界确认（Wire `v14 → v15` 前移至本票），固化原子批次结算（失败持锁不 drop lease）与绑定 `(pause_id, epoch)` 的可撤销恢复预约，补齐 A 结算失败及获权／停止双向竞态验收。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 1 实现分支 `feat/172-pause-boundary-lease-handover`（`19f9bf47e`）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `55ffa3e6d`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,846 通过／26 ignored**：`@durio/desktop` 977、`@durio/gateway` 67、`test:fixtures` 155、`durio-desktop` 1,509／22 ignored、`durio-platform` 95／4 ignored、`durio-protocol` 5、`durio-supervisor` 38；`SCHEMA_VERSION = 59`、`PROTOCOL_VERSION = 15`，`pnpm protocol:check` 通过）。实现与度量证据目录（3 组 RED、4 组 GREEN、3/3 变异 `KILLED`、CRAP 报告）：`/Users/nineofour/.gemini/antigravity-cli/brain/7a0800e1-7445-466c-8fb8-6695a5d6ebd7/scratch/evidence/172/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08：Round 1 cmux 原生 `.app` 验收（`7071e2fb6`）在 S1.3 捕获 1 项真实缺陷：`beforeToolCall` 步边界暂停并发生同目录磁盘漂移后恢复，Gateway 本地阻断未向宿主落库 `ToolCall`，触发 Relay HTTP 503 `BeginError::UnrecordedToolResult` 与 `trace_gap`。已在 `fix/172-before-tool-call-replan`（`3d60f3786`）修复并经独立双轴复审（0 Blocking）与真实 `.githooks/pre-commit` 合入 `int/p2-execution-lifecycle-170` @ `fbeb75f3b8ddf7706ab0262b6d614d89a70b9503`（`relay.rs` 未改动，`SCHEMA_VERSION = 62`、`PROTOCOL_VERSION = 19`，全量 `pnpm check` **2,979/0/27**）；Round 2 cmux 定向复验（`R2-S1.1`、`R2-S1.2`、`R2-S1.3` 单工具、`R2-S1.3b` 多工具并行 `[write, edit, bash]` 重规划 + 惰性升级 `ChangeBatch #2`）全部 **PASS**，归档见 [deliveries/170-p2-execution-lifecycle/native-20261208/README.md](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)。保持 `State: open`，未改 `docs/acceptance/stages/p2.md` 与 `main`。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，Round 2 定向复验 `R2-S1.1`/`S1.2`/`S1.3`/`S1.3b` 全绿，详见[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
