# 66：将服务接管为 Background Job

ID: 66
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 最终候选 `78ce373d` 逐项核对后本地关闭）
Assignee: none
Blocked by: 65
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，保留原关闭、重开、修复与复审历史；未同步远端）
Updated: 2026-11-09（最终候选逐项核对后本地关闭）
Implementation commits: a8c11147, 44f9f942；HITL 裁定实施 b8f3f206, bbd8ce22, 6979bcff；记录见本票 Delivery record 与[交付 README](../deliveries/66-background-job-handoff/README.md)；2026-11-07 终端生命周期修复产品 `aca3edff`；重试 Keep 批准修复产品 `1cfe57ac`

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 跨 Run 保留服务前完成独立授权与监督交接；提供持久状态和明确停止入口。

**Blocked by:** [65：启动开发服务器并打开浏览器](65-development-server.md)。

## Acceptance criteria

- [ ] 用户选择跨 Run 保留开发服务器时，在原临时授权到期前完成 Background Job 的独立授权、持久记录与监督交接。
- [ ] 任务 Run 结束后服务仍有独立可见身份、有效权限、资源占用和输出入口，不把 Run completed 当作服务已经停止。
- [ ] 未完成接管或接管记录失败时按原 Run 收束，不遗留仅靠旧临时授权存活的隐藏进程。
- [ ] 作业停止或授权撤销按已登记实例及进程树核对，身份不明或收束不确定保留未决；不误杀同端口的其他进程。
- [ ] 验证正常接管、授权到期／撤销、交接中失败、重复接管与停止；作业可在关闭视图后重新找到，重启核对由 72 接入。

## Scope and verification

仅交付 P1 服务的后台接管路径，不提前建设通用队列或多 Agent 调度。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-05，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t66/Durio-desktop`，分支 `codex/p1-66-background-job-handoff`，基线 `f6fe8e5c`。设计、证据目录与原生观察见[交付 README](../deliveries/66-background-job-handoff/README.md)，待 HITL 的问题见[`design-question.md`](../deliveries/66-background-job-handoff/design-question.md)。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。

**提交：**

- `a8c11147`：接管入口 `keep_service`、`background_job` 迁移、作业自己的授权与归属、Run 结束时停止请求记不下也照样停止、Run／作业实例的「待重启」按 Run 身份比较、协议与界面。pre-commit `pnpm check` PASS（`checks/pre-commit-1`）。
- `44f9f942`：补测接管前提（杀死 mutator 存活的 `still_running` 两处 `&&→||`），并让作业行复用 `approvalView` 的来源文案（dryer 重复 1.00）。pre-commit PASS（`checks/pre-commit-2`）。

**迁移：** 新增 1 条（集成分支之后的第 30 条，首行 `-- 票 66：`），即 `background_job` 表：`id`、`instance_id`（UNIQUE，引用 `terminal_instance`）、`source_run_id`（引用 `run`）、`execution_grant`、`access_sources`、`handed_over_at`。实例归属由 LEFT JOIN 读出，没有改动既有表。五个升级夹具（batches／pauses／turns／verification×2）撤掉表时一并撤掉 `background_job`。

**协议与共享接口：**

- `InstanceOwner::Job { jobId, sourceRunId, handedOverAt, access }`；
- `AccessSource::Job { jobId }`；
- 新 Tauri 命令 `keep_service`；
- `PROTOCOL_VERSION` 未改（控制协议没有变化）。
- 假上游新增场景 `kept-dev-server`（及其后续一步 `kept-dev-server-end`）。
- 可能与并行票冲突的文件：`terminal.rs`、`run_manager.rs`（`source_key`、`keep_service`）、`store.rs` 迁移末尾、`store/terminals.rs`、`approvalView.ts`、`terminalView.ts`、`TerminalPanel.tsx`、`main.rs`、`scripts/fake-upstream/fake-model.mjs`。

### 验收逐项

| 验收条目                                                                                             | 结论                         | 证据                                                                                                                                                                                                                                                                                                                                                              |
| ---------------------------------------------------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ① 在原临时授权到期前完成独立授权、持久记录与监督交接                                                 | 已证明（自动＋原生）         | `jobs::a_kept_server_becomes_a_background_job_with_its_own_grant_and_outlives_its_run`：作业授权与实例边界逐字相同、Run 批准改为作业授权、Run 结束后仍归属作业；`jobs::a_run_still_running_for_a_takeover_has_neither_a_stop_request_nor_a_gap`；`checks/red-jobs-2`→`green-jobs`；原生 `native/66-01`、`66-04`                                                   |
| ② Run 结束后服务有独立身份、有效权限、资源占用和输出入口，不把 Run completed 当作已停止              | 已证明（自动＋原生）         | `jobs::a_server_kept_while_its_run_works_on_keeps_serving_after_the_run_completes`（真实 Pi 走到 Run Completed，作业仍在服务；补测，无 RED，由手工变异 `m66-claim-keeps-run-owner` 杀死）；首个用例（输出仍在、写入归属仍持有、列表可重新找到）；前端 `票 66: a server kept as a background job shows…`（`red-ui-jobs`→`green-ui-jobs-2`）；原生 `66-02`、`66-03` |
| ③ 未接管或接管记录失败时按原 Run 收束，不遗留只靠旧临时授权存活的隐藏进程                            | 已证明（自动）               | `jobs::when_the_stop_of_a_runs_server_cannot_be_recorded_the_run_end_still_takes_it_down`（`red-run-end-unrecorded`→`green-run-end-unrecorded`）；`jobs::a_takeover_that_cannot_be_recorded_leaves_the_server_to_its_run_which_collects_it`（作业表与停止请求都写不下时，Run 结束仍收束）；未接管的情形沿用票 65 用例                                             |
| ④ 作业停止或授权撤销按登记的实例与进程树核对；身份不明或收束不确定时保留未决；不误杀同端口的其他进程 | 已证明（自动；停止另有原生） | `jobs::stopping_a_job_or_removing_its_rule_collects_its_own_tree_and_spares_another_listener_on_the_port`（组里子进程一并结束，同端口 IPv6 上的无关监听者仍应答；删除规则后停止原因为「授权已撤销」）；`jobs::a_job_whose_tree_is_not_confirmed_gone_stays_pending_and_keeps_its_write_ownership`（孤儿不被误杀，未决期间写入归属一直持有）；原生 `66-05`         |
| ⑤ 验证正常接管、授权到期／撤销、交接中失败、重复接管与停止；关闭视图后能重新找到作业                 | 已证明（重启核对由 72 接入） | 以上用例，加 `jobs::a_server_is_kept_once_and_only_while_its_run_still_runs`（重复接管返回同一作业、只登记一次；用户终端被拒；Run 结束后不能接管；Agent 的 `dev_server` 不能再停止作业）；前端 `票 66: only a running server…`、`票 66: keeping a server goes to the host…`；原生 `66-03`（关闭视图后仍在服务）                                                   |

**票 57 交接（待重启生效）：** 已落实并观察。作业在授权扩大后显示待重启（首个用例中的 `read_rule` 断言）。为此修正了票 65 的一个缺陷：Run 实例的「待重启」原来总是 true（`red-jobs-3-restart-pending`，手工变异 `m66-grant-identity-instance` 被杀死）。作业不提供重启，原因见 design-question 附记。

**票 64 约定与验收 ③ 的关系（判断）：** 「先记下再生效」用在用户停止上与票 10 第 137 行一致：不能返回不可靠的 Accepted。但用在 Run 结束上，与第 137 行（收束已有活动仍在可用路径上尝试）和本票验收 ③ 冲突，因此按 TDD 改为 Run 结束时照样停止并报告缺口。撤销路径没有改，列为 design-question Q3（超出本票验收原文，附「不做」选项）。

### 检查与指标

- 首次失败与无效运行：
  - `red-jobs` 中接管记录用例失败在夹具上（表不存在），不是有效 RED；
  - `green-ui-jobs` 是失败的第一次 GREEN（既有用例因新增 `keep` 字段失败）；
  - `compare-m66-approvals-kept.json` 因诊断串选错判为 INVALID。
  - 以上全部原样保留。
- crapper：本票函数都低于 10（Rust 最高 7，TS 最高 `terminalControls` 9）。dryer：本票重复已消除，剩下的 `main.rs` 重复属既有代码。mutator 结果与口径见交付 README：存活 2 个，均已补测杀死；无效变异体 2 个；`terminal.rs` 改动行没有变异点，由 7 个手工变异覆盖，全部 KILLED。
- 全量 `cargo test -p durio-desktop`：640 passed（`a8c11147`）。前端测试 292 passed。

### 未覆盖、待 HITL 与继续条件

- **待 HITL**（`design-question.md`）：
  - Q1：用户何时能选择保留。真实 Pi 拿到就绪结果后 Run 很快结束，终端按钮的时间窗很难赶上。推荐给 `dev_server` 增加 `keep` 动作并走审批卡片。
  - Q2：作业持有来源 Run 的写入归属，批次要到作业停止后才有结果。推荐维持现状。
  - Q3：撤销路径上停止请求写不下时是否也照样停止（可选「不做」）。
- 未实施：作业重启；「Background Job ≤ 10」预算；退出协调中的作业处理（票 73）；重启后核对（票 72）。
- 原生未观察：接管记录失败、重复接管、撤销规则、收束未决（均有自动用例）。原生观察为 ad-hoc debug 构建，不代表 Tier A。

### HITL 裁定实施（2026-11-05，用户裁定见 [`design-question.md`](../deliveries/66-background-job-handoff/design-question.md) 末节；本地提交、未推送）

**提交：**

- `b8f3f206` Q1：`dev_server keep` 与「保留为后台作业」审批；Q3：撤销连带的停止在停止请求写不下时照样执行。pre-commit：`checks/pre-commit-3-failed-flake` 失败在负载下的 `toolchain::tests::a_hung_login_shell…`（单独运行通过，与本票无关，原样保留），`pre-commit-4` 重试 PASS。
- `bbd8ce22` 把 `effective` 中的批准循环拆成 `approved_access`。原因是加入 keep 过滤后 `effective` 的 CRAP 到 10（`crapper-rust-2`），拆分后为 7（`crapper-rust-3-cc`）。pre-commit PASS（`pre-commit-5`）。
- `6979bcff` 补断言：keep 批准不进入之后命令的授权（杀死 mutator 存活变异）。`pre-commit-6-failed-unformatted-ticket` 因工作区中未格式化的票据使 `docs:check` 失败，提交没有发生，原样保留；`pre-commit-7` PASS。

**迁移：** 无新增，仍是本票原有的 1 条。

**协议与共享接口：**

- `PROTOCOL_VERSION` 8→9。依据是控制帧形状变化即升版本的惯例（票 61 6→7、票 65 7→8）；握手要求两端精确相等。
- `ServiceRequest::Keep { instanceId }`、`AccessAction::Keep`（TS `"keep"`）。
- Pi 的 `dev_server` 工具：schema 增加 `keep`，说明文字写明需要用户批准、拒绝时服务留在本 Run。
- 假上游新增场景 `agent-keeps-dev-server`。
- 内部接口：`ApprovalTarget.keeps`；`Terminals::hand_over` 增加参数 `granted_by`；新增 `Terminals::keepable`；`RunManager::declared` 改为方法。
- 可能冲突的文件：在原有冲突面之外，新增 `approvals.rs`、`store/approvals.rs`、`RunsPanel.tsx`、`packages/gateway/src/devServer.ts`、`crates/protocol/src/{control,lib}.rs`。

| 裁定项                                                                                      | 结论                 | 证据                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------------------------------------- | -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1 批准后接管成功（端口已由规则放行时 keep 仍要审批，不能存为规则；撤销这次批准即停止作业） | 已证明（自动＋原生） | `jobs::an_agents_keep_is_approved_by_the_user_and_hands_the_server_over_as_a_job`；`jobs::through_real_pi_an_agent_keeps_its_server_after_approval_and_it_serves_after_the_run_completes`（真实 Pi，补测，无 RED）；`red-keep`→`green-keep`；原生 `native/66-11`（卡片）、`66-12`（Run completed 后作业仍在服务）、`66-13`（回读） |
| Q1 拒绝或超时后服务按原 Run 收束                                                            | 已证明（自动）       | `jobs::a_denied_or_expired_keep_leaves_the_server_to_its_run`                                                                                                                                                                                                                                                                      |
| Q1 等审批期间 Run 被停止、Gateway 断开                                                      | 已证明（自动）       | `jobs::a_keep_still_waiting_when_the_run_stops_hands_nothing_over`（审批失效，迟到的批准不再生效）；`jobs::a_keep_still_waiting_when_the_gateway_is_lost_hands_nothing_over`。Run 的其他结束方式也走同一条 `halted` 路径                                                                                                           |
| Q1 重复 keep；keep 别的 Run 的实例或不存在的实例                                            | 已证明（自动）       | `jobs::keep_reaches_only_this_runs_servers_and_a_repeated_keep_returns_the_same_job`（不发起审批，以未执行结束；重复 keep 返回同一作业、不再审批）                                                                                                                                                                                 |
| Q1 Pi 工具与审批卡片                                                                        | 已证明（自动＋原生） | `red-gateway-keep`→`green-gateway-keep`；`red-ui-keep`→`green-ui-keep`（RED 之后修过一处用例夹具，见交付 README）；原生 `66-11`                                                                                                                                                                                                    |
| Q2 维持现状                                                                                 | 未改动               | 原生 `66-12` 中批次显示「尚未记录」；作业停止后有结果（`66-13`）                                                                                                                                                                                                                                                                   |
| Q3 撤销路径上停止请求写不下时照样停止                                                       | 已证明（自动）       | `jobs::revoking_what_a_server_runs_on_stops_it_even_when_the_stop_cannot_be_recorded`（`red-revoke-unrecorded`→`green-revoke-unrecorded`；删除规则、撤销批准两条路径）                                                                                                                                                             |

**指标：**

- crapper：TS（含组件）本次函数都低于 10（`crapper-ts-3`，`approvalStatus` 6）。Rust 在 `bbd8ce22` 之后都低于 10（`keep_approved` 8.3、`answer_approval` 8）。`bbd8ce22` 只用 `--no-coverage` 量了圈复杂度：当时磁盘曾写满，没有重跑 llvm-cov；`effective` 在 `crapper-rust-2` 中覆盖率 100%，CRAP 等于圈复杂度。
- dryer（`dryer-3`）：唯一候选是 `run_manager.rs` 的 `failed()` 与测试辅助函数 `keep()`，两者都是 3 行构造函数，结构相同但构造的类型不同，属误报。
- mutator：按修正口径运行（`checks/mutator-66-hitl/`），变异行为相对 `a25fa476` 的改动行。
  - 第一次运行在跑完 `services.rs` 后，因全机磁盘写满而中断，`terminal.rs` 的输出保存为 `*-disk-full.txt`。清理本 worktree 的 target 后，在 `bbd8ce22` 上重跑其余文件。
  - 结果：共 15 个变异点，14 KILLED、1 SURVIVED。存活的是 `run_manager.rs:2972 &&→||`（`approved_access` 的 keep 过滤），提交 `6979bcff` 补了「keep 批准不进入之后命令的授权」的断言，手工变异 `m66h-approved-access-or` 已判 KILLED。
  - 补充手工变异 5 个，覆盖 mutator 找不到变异点的逻辑，`check:evidence compare` 全部 KILLED：
    - 作业授权不依赖 keep 批准；
    - 已保留的再 keep 被拒；
    - 规则撤销改回「记不下就不生效」；
    - keep 可以保存为规则；
    - keep 被授权覆盖（不再审批）。
  - 基线为 `green-jobs-hitl`。

**CRAP 补测（协调者核对要求，在 `867e0a6e` 上测量，工作区干净）：**

- Rust：`crapper` 自带 `cargo llvm-cov`，跑全部 durio-desktop 用例（648 passed），原始输出 `checks/crapper-rust-hitl-cov.txt`。
- TS：在 `apps/desktop` 下用 c8 跑全部前端测试（293 pass），之后 `crapper --use-existing-coverage`，`.tsx` 组件纳入，原始输出 `checks/crapper-ts-hitl-cov.txt`。
- 本票 HITL 改动的函数和改过的既有函数都低于 10，不需要拆分或补测：
  - 最高的几个：`run_service_tool` 9.2（加了 keep 分支）、`keep_approved` 8.3、`answer_approval` 8.0、`effective` 7.0、`hand_over`／`claim` 7.0、`still_running` 5.0、`action_text` 5.1；
  - TS：`terminalControls` 9.0、`approvalStatus` 6.0，组件 `ApprovalActions`／`SaveAsRule` 6.0。
- 各文件最高值：
  - Rust：`run_manager/services.rs` 9.2（`run_service_tool`）、`terminal.rs` 9.0（`settled`，票 64 既有）、`store/approvals.rs` 9.0（`revoke_approval`，票 59 既有）、`store/terminals.rs` 9.0（`instance`，既有）、`approvals.rs` 5.0（`extend`）。`run_manager.rs` 最高为 `UiEvent::into_event` 14.3，不是本票改动（票 61），除它之外为 9.0。
  - TS：`terminalView.ts` 9.0、`approvalView.ts` 6.0、`RunsPanel.tsx` 6.0、`TerminalPanel.tsx` 6.0。
- 前文「`bbd8ce22` 只量了圈复杂度」一句保留，以本次带覆盖率的测量为准。测后已删除本 worktree 的 `llvm-cov-target`。

**新增残余：** 作业授权依赖的那次 keep 批准只记在内存（`Live.approvals`）。应用重启后作业实例照旧记为丢失，由票 72 核对；`background_job` 表没有记录批准 id。

## Closeout record（2026-11-05，本地关闭）

- **整合**：
  - 首次交付（`a8c11147`、`44f9f942`、`a25fa476`）提出 3 个设计问题。用户 2026-11-05 HITL 裁定：Q1 采用 B（`dev_server keep` 加审批卡片），Q2 维持现状，Q3 改为撤销时也照样停止。
  - 裁定的实施提交为 `b8f3f206`、`bbd8ce22`、`6979bcff`、`867e0a6e`。协调者退回补测带覆盖率的 CRAP，补测提交为 `764bb32b`。
  - 经合并 `ff874b24` 进入集成分支，快进至 `040bf626`。迁移为第 30 条，`PROTOCOL_VERSION` 为 9，合并时的 pre-commit PASS（`checks/merge-1105/`）。
- **协调者核对**：
  - 验收 ①–⑤ 都有自动用例。①②④ 另有原生观察（`native/66-01`..`66-05`），裁定 Q1 也有原生观察（`66-11`..`66-13`：卡片写明作业的授权与占用，Run completed 后作业仍在服务）。
  - 以下情形只有自动证据：接管失败、重复接管、撤销规则、收束未决。协调者判定足够：它们由真实进程用例证明，且与已原生观察的路径共用同一宿主入口。
  - Rust 变异按修正口径复核：`checks/mutator-66/` 与 `mutator-66-hitl/`，存活的已补测杀死，手工变异全部 KILLED。
  - CRAP 带覆盖率测量（`crapper-*-hitl-cov.txt`），本票函数都低于 10。
  - 顺带修正了票 65 的缺陷：Run 实例的「待重启」原先恒为 true。
- **交接**：
  - 给[票 72](72-crash-reconciliation.md)：作业依赖的 keep 批准只存在内存，作业表没有记录批准 id，重启后作业实例记为丢失；作业重启沿用作业自己的授权，这一点未实施。
  - 给[票 73](73-window-and-quit.md)：退出时如何处理作业。
  - 票 10 的「Background Job ≤ 10」预算未实施，验收也没有要求，列入最终评审。
- **保留**：
  - 真实 Pi 端到端用例是实现后补写的，没有 RED。
  - 磁盘写满时中断的 mutator 输出（`*-disk-full.txt`）与几次无效运行原样保留。
  - 原生观察时第一次 Run 的输入首字符被键入吞掉，已如实记录。
  - 原生观察为 debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 57 交接（协调者登记）：授权扩大只影响新命令；已在运行的长生命周期进程（交互终端、后台作业）在授权变化后须显示「待重启生效」，当期由本票在出现长进程时落实并观察。
- 2026-11-05：票 65 交接（协调者登记）：65 不提供保留／接管入口，Run 结束一律按原 Run 收束；实例 `owner` 为 `Run`（`terminal_instance.run_id`，迁移第 29 条），接管时改为 `Job` 并建立 Job 自己的授权；`dev_server` 结果中的实例身份即接管对象；工作台对 Run 的实例拒绝重启；监听例外按端口走票 57 审批，可存为 Workspace 规则。核心库写不下停止请求时 Run 结束不停止服务（票 64「先记下再生效」）。
- 2026-11-05：前置 65 已关闭，认领实施；本票分支 `codex/p1-66-background-job-handoff`。未推送、未写 GitHub。
- 2026-11-05：implementer 交付：提交 `a8c11147`、`44f9f942`（本地，未推送）；新增迁移 1 条；协议改动与待 HITL 的三个问题见 Delivery record。State 保持 open，待协调者整合核对。
- 2026-11-05：HITL 裁定（Q1 采用 B、Q2 采用 A、Q3 修改）实施完毕：提交 `b8f3f206`、`bbd8ce22`、`6979bcff`（本地，未推送）；`PROTOCOL_VERSION` 8→9；见 Delivery record 的「HITL 裁定实施」一节。State 保持 open。
- 2026-11-05：merger 把集成分支 `codex/p1-remaining`（`bb7876aa`）并入本票：合并提交 `ff874b24`，无文本冲突；`background_job` 迁移的最终序号为第 30 条（`MIGRATIONS` 末条），`PROTOCOL_VERSION` 最终为 9，`pnpm protocol:gen` 无差异、`protocol:check` 通过；pre-commit `pnpm check` PASS（`checks/merge-1105/pre-commit.txt`）。
- 2026-11-05：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

固定候选的 Spec 3–5、Standards 3 发现终端最终授权、撤销后输入、重启身份及 Stop／Keep 边界缺陷。本票据此重开，原验收、关闭记录及检查证据按历史保留。[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)

## 终端生命周期修复整合（2026-11-07，保持 open）

用户 Keep 与 Agent Stop 按实例归属和实际停止登记排序。Keep 先提交时同一 Background Job 继续应答，旧 Stop 被拒。Stop 先登记时 Keep 被拒，服务按实际结果收束。

产品 `aca3edff` 随来源 `d0126703` 快进进入本地集成分支。实现已整合，待受影响独立复审。[整合记录与验证原件](../integrations/64-review-lifecycle-2026-11-07/README.md)

## 重试 Keep 批准修复整合（2026-11-08，保持 open）

第一次 Keep 获批后若作业登记失败，服务仍归原 Run。重试的 ToolCall 获得独立批准并完成接管，作业绑定这次批准。撤销它会停止该作业。作业停止后，来源 Run 持有的 Workspace 写入归属才释放。已成功接管的重复 Keep 返回原作业。

产品 `1cfe57ac` 随来源 `63cd55a5` 进入本地集成分支。宿主回归的 RED 和恢复旧选择的变体均观察到撤销后 PID 存活、TCP 可连接，修复后后台作业 16 项通过。普通产品 hook 首轮既有重复 Keep 夹具失败，同一产物单例通过，第二轮完整通过。待受影响独立复审。[整合报告与原件](../integrations/66-current-keep-approval-2026-11-08/README.md)

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                           | 适用证据                                                                                                                                                                                                           |
| ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| ① 原临时授权到期前完成独立授权、持久记录与监督交接               | Delivery record「验收逐项」`jobs::a_kept_server_becomes_a_background_job_…`＋原生 `66-01..05`；当前 hook                                                                                                           |
| ② Run 结束后服务独立可见，不把 Run completed 当停止              | `jobs::a_server_kept_while_its_run_works_on_keeps_serving_after_the_run_completes`＋原生；当前 hook                                                                                                                |
| ③ 未接管或记录失败按原 Run 收束                                  | `jobs::when_the_stop_of_a_runs_server_cannot_be_recorded_…`；[重试 Keep 批准修复](../integrations/66-current-keep-approval-2026-11-08/README.md) `1cfe57ac`（登记失败时服务仍归原 Run，RED → 16 GREEN）；当前 hook |
| ④ 停止或撤销按登记实例与进程树核对，不误杀同端口进程             | `jobs::stopping_a_job_or_removing_its_rule_…`＋原生停止；`aca3edff` 的 Keep／Stop 互斥；当前 hook                                                                                                                  |
| ⑤ 正常接管、到期／撤销、交接失败、重复接管与停止；关视图后可找回 | 以上用例与 `jobs::a_server_is_kept_once_and_only_while_its_run_still_runs`；原生 `66-11..13`；重启核对由 72 接入                                                                                                   |

- 复审映射：票头「待安排受影响独立复审」实际由两轮覆盖：`aca3edff` 的 Stop／Keep 部分由 [review-fixed-20261107](../deliveries/p1-coordinator/review-fixed-20261107/README.md) 覆盖；`1cfe57ac` 由 [review-final-20261108](../deliveries/p1-coordinator/review-final-20261108/README.md) 覆盖（`spec.md:15` 明确核对「66 本次 Keep 批准」，无发现）。其后只有测试诊断改动，由 [review-8b14d6d6](../deliveries/p1-coordinator/review-8b14d6d6-20261109/) 覆盖。
- 前置：65 已于本日先行关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。
