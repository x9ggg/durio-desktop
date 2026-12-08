# 173：原子队列调度、并发上限（1–4）与同目标 Pi `followUp()` 身份协议

ID: 173
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: 171, 172
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 2，Blocked by [171](171-disk-full-gate-and-storage-errors.md)、[172](172-pause-boundary-and-write-lease-handover.md)；**Schema `v59 → v60`**，**Wire `PROTOCOL_VERSION 15 → 16`**）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)（Q10）、[票 09 Answer](09-file-git-recovery.md#answer)（G5）、[票 20 Answer](20-workbench-prototype.md#answer)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md) 与 [测试约定](../../../docs/agents/testing.md)。

## What to build

落地双层调度与基于本机 Pi SDK 1.4.0 的可关联在途追加协议：① 建立带原子认领状态机（`queued → claiming → starting → dispatched | cancelled | reconcile_needed`）与幂等收据的全局／目录 FIFO 调度器，支持并发上限（默认 2、设置页可调 1–4）与统一名额口径、非阻塞跨项目调度、调序与取消，且崩溃重启后未交出队列不自动重放；② 针对本机 `@earendil-works/pi-coding-agent@1.4.0` `AgentSession.followUp()` 无外部 ID 与空闲点消费特性，落地 Gateway 严格 one-at-a-time 串行身份关联协议（携带完整附件、选区与规则编译载荷），区分「已入队等待 → 已交 SDK 等空闲点 → 已进入模型上下文」并单独记账 `ModelRequest`；③ 将独立追加 `Turn` 全面接入历史、追踪内容清理、FTS5、彻底清除、导出与账本重放，同时闭环票 09 G5 双场景。

## Blocked by

- [171：磁盘满门禁、`statfs` 多卷预检与停止／撤权保活](171-disk-full-gate-and-storage-errors.md)
- [172：派发屏障、Gateway 步边界暂停与写入占用交接](172-pause-boundary-and-write-lease-handover.md)

## Scope & Implementation Contracts

- **Core Store 前向迁移（`v59 → v60`，含字段不变量与全表清除联动）**：
  - 新增应用执行配置（`STRICT`）持久化 `max_concurrent_runs INTEGER NOT NULL DEFAULT 2 CHECK (max_concurrent_runs BETWEEN 1 AND 4)`，随完整备份保留，不受项目清除影响。
  - 新增 `run_queue` 表（`STRICT`：持久化 `id`、`idempotency_key UNIQUE`、`project_id`、`workspace_id`、`session_id`、`task_id`、`turn_id`、`position`、`state` [`queued | claiming | starting | dispatched | cancelled | reconcile_needed`]、`wait_reason`、`run_id`、`created_at`、`updated_at`、`cancelled_at`，附状态与时间／`run_id` 成对 `CHECK` 及 FK 一致性约束）。
  - 新增 `run_followup` 表（`STRICT`：持久化 `id`、`run_id`、`turn_id`、`seq_in_run` [UNIQUE `(run_id, seq_in_run)`]、`state` [`queued | accepted_waiting_boundary | adopted | unconsumed | cancelled | unsupported`]、`adopted_at_event_seq`、`created_at`、`updated_at`）。
  - **独立 `Turn` 统一关系清单（重要硬化 #2、#3）**：同步更新 `store/turns.rs`、`store/cleanup.rs`（同事务清理追加 Turn 正文、附件、Blob 与 FTS5）、`store/fts.rs`、`store/erasure.rs`、`store/project_erasure.rs`（更新 preview/count、leaf-first 删除顺序与阻塞者；**绝不在清除单个 Run 时误删仍被活跃 `run_queue` 引用的 `Turn`**）、Trace 导出与账本重放，并明确排队／已取消 `Turn` 的留存与可见性。
- **原子认领与统一并发名额调度器（`run_manager/queue.rs`，P0-5）**：
  - 在单一协调锁内原子完成：`并发名额核对 + WriteScope 实际重叠预约 + run_queue CAS（queued → claiming → starting → dispatched）+ Task stop / Quit 检查 + StorageFull / Power 门禁检查`。
  - **名额口径统一**：
    - 活跃推进中 Run、正在暂停、恢复已获权与仍可能推进的失联 Run 计入 `max_concurrent_runs`；
    - 已确认 `Paused` 且已释放 `WriteLease` 的 Run 回收运行名额，恢复时重新竞争名额与写锁（且优先于同目录后续新排队项，不被插队饿死）；
    - 调低 `max_concurrent_runs` 不强杀在途 Run，仅限制后续新出队；
    - 目录写入占用与停止未决单独按 `WriteScope` 计算，目录 A 受阻时跳过 A 调度无关项目目录 B。
  - **与 `#171` 严格对齐**：低空间预检或满盘直接拒绝新 Run 受理（绝不静默入队或返回伪 `Accepted`），解封后无自动重放。
  - **取消／启动竞态与崩溃恢复**：取消赢时保证零 Provider 启动；启动赢时无缝转为 Run stop。崩溃重启后，确认未曾交出的 `queued` 条目按票 10（`10-execution-lifecycle.md:130–137`）保留为「待用户确认启动或取消」，不自动启动；交出状态未知的 `claiming`/`starting` 标为 `reconcile_needed` 待核对。
  - `QuitPanel` 单列排队项，确认退出时取消全部未交出项（绝不触发新启动）。
- **Pi SDK 1.4.0 `followUp()` 串行身份协议与附件支持（`PROTOCOL_VERSION 15 → 16`，P0-4）**：
  - 对照本机 `@earendil-works/pi-coding-agent@1.4.0` 真实语义（`followUp(text, images?, {source?}) -> Promise<QueuedInputDisposition>`，无外部 ID，在 `agent-loop.js:145–212` 空闲点消费）：
  - `crates/protocol/src/control.rs` 新增：
    - `HostFrame::FollowUp { run_id: String, followup_id: String, turn_id: String, input: String, attachments: Vec<FollowUpAttachment>, rules: Vec<PreparedRule> }`（复用既有 `turn_context` 附件快照与规则编译入口，确保父规格承诺的附件与选区在追加轮同样生效）；
    - `RunEvent::FollowUpQueued { followup_id: String, turn_id: String }`、`RunEvent::FollowUpAdopted { followup_id: String, turn_id: String }`、`RunEvent::FollowUpUnconsumed { followup_id: String, turn_id: String, reason: String }`、`RunEvent::FollowUpUnsupported { followup_id: String, turn_id: String, reason: String }`；
    - 同步 `pnpm protocol:gen`、手写 `packages/gateway/src/hostFrame.ts` 与 `control.ts` 路由。
  - **Gateway 严格 one-at-a-time 串行关联**：
    - `packages/gateway/src/piRuns.ts` 对每个 Run 维护受控追加队列，每次只向 `session.followUp(...)` 交付 1 条待消费追加项并绑定唯一 `followup_id`，等待 SDK 事件确认为该项进入上下文后再发 `FollowUpAdopted` 并交付下一条，彻底解决两条相同文本无法区分与下标匹配歧义。
    - `createSession` 异步初始化期间到达的追加在 Gateway 串行队列缓冲，session 就绪后按序交付；最后一次 drain 与 `Finished` 之间未能消费的追加显式回发 `FollowUpUnconsumed`，由宿主保留给用户选择排作新 Run，不静默丢弃。
    - `FollowUpAdopted` 表达「已进入模型上下文」的事实，实际 `ModelRequest` 仍由 Relay 单独记账；宿主须在下一步工具／模型归属生效前持久提交 `FollowUpAdopted`。
    - 暂停、停止或中止与追加采用竞争时，暂停／停止始终优先；若目标 Workspace 变更或 Provider 报 `FollowUpUnsupported`，明确呈现二选一（排作下一条 Run 或先停再启新 Run），绝不改写在途绑定。
- **票 09 G5 双场景闭环**：
  - 分别验证：① 多条追加 Turn 按真实采用顺序推进，每次写操作收束后在下一写入边界登记触发 Turn；② 单条输入跨两个实际开启的 `ChangeBatch`（保留现有同 Run 复用开放批次行为，收到消息瞬间绝不凭空生成恢复点）。
- **前端界面（`FloatingRunBar` / `ChatStreamView` / `SettingsView` / `QuitPanel`）**：
  - 对话流追加消息呈现票 20 三态 meta（`排队中` / `已接受 · 等安全边界再生效` / `已加入执行`）；
  - `FloatingRunBar` 展示排队 Run（等待原因、上移／下移／取消）与追加项；设置页新增「并发执行上限（1–4，默认 2）」控件（使用 `src/ui/` 原语）。

## Acceptance Criteria

- [ ] 非空 v59 核心库前向迁移到 v60 保真、`PRAGMA foreign_key_check` 零异常；`max_concurrent_runs` 边界拒收 `0`/`5`；`run_queue` 与 `run_followup` 及其关联 `Turn` 在追踪内容清理、FTS5、Run／Task／Project 彻底清除与账本重放中全部一致（清除 Run 不误删仍被队列引用的 Turn）。
- [ ] 双层调度与竞争测试覆盖：
  1. 并发 2 下 3 独立目录任务（2 运行 + 1 排队含等待原因）、调序、取消与原子认领竞态（取消赢零 Provider 启动，启动赢转 Run stop）；
  2. 已释锁 `Paused` 回收并发名额且恢复优先于同目录新请求；降低上限不杀在途 Run；目录 A 阻塞不拖死无关目录 B；
  3. 崩溃重启后未交出 `queued` 项不自动启动、`claiming`/`starting` 标 `reconcile_needed`；
  4. 满盘直接拒绝受理，不静默入队。
- [ ] Pi SDK 1.4.0 `followUp()` 全边缘验收覆盖：两条完全相同文本依次追加、异步 `createSession` 初始化中追加、最后一次 drain 后追加（收 `FollowUpUnconsumed`）、暂停／中止与采用竞争、重复投递幂等、落库失败处置，以及带附件／选区的追加上下文真实抵达模型。
- [ ] 票 09 G5 双用例（多追加真实采用顺序 + 单输入跨两开放批次）与控制优先插队测试全绿；完整 `pnpm check` exit 0（含 `protocol:check` 与 Gateway `hostFrame.ts` 测试），既有测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 2，Blocked by `171, 172`，Schema `v59 → v60`），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-4、P0-5 与重要硬化 #2、#3）修订：Wire 调整为 `PROTOCOL_VERSION 15 → 16`；按本机 Pi SDK 1.4.0 真实空闲点语义确立 one-at-a-time 串行身份关联协议并补齐附件／规则载荷；固化 `queued → claiming → starting → dispatched | cancelled | reconcile_needed` 原子认领、并发名额口径与崩溃不自动重放规则；补齐独立 `Turn` 的清理／FTS5／彻底清除清单与票 09 G5 双场景。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 2 实现分支 `feat/173-run-queue-and-followup`（`d996a720f`，含合并 pre-commit 发现的 `tests/followup.rs` 异步同步竞态修复）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `dfab570c4`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,863 通过／26 ignored**：`@durio/desktop` 980、`@durio/gateway` 69、`test:fixtures` 155、`durio-desktop` 1,521／22 ignored、`durio-platform` 95／4 ignored、`durio-protocol` 5、`durio-supervisor` 38；`SCHEMA_VERSION = 60`、`PROTOCOL_VERSION = 16`，`pnpm protocol:check` 通过）。实现与度量证据目录（3 组 RED→GREEN、3/3 变异 `KILLED`、CRAP 报告）：`/Users/nineofour/.gemini/antigravity-cli/brain/c7a21372-b638-4947-8d53-f5e3053feea7/scratch/evidence/173/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，原生验收 S2.1 并发与队列及 S2.2 Pi `followUp()` 三态与票 09 G5 全绿，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)与[原生验收报告](../deliveries/170-p2-execution-lifecycle/native-20261208/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
