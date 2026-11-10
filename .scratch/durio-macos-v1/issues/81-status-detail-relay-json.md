# 81：run.status_detail 不再保存 relay 的原始 JSON 错误文本

ID: 81
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 集成 code-review 修复 F1 并入集成分支 `codex/p1-followups-77-83` 合并提交 `cd4b43d9`，`pnpm check` PASS，两项验收均有证据，协调者对 `transport_error` 的裁定已记录，本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 实施记录、合并记录、评审修复记录与 Closeout record：集成 code-review 修复并入后本地关闭；追加 2026-11-10 并入 main、用户接受取舍与评审记录）
Updated: 2026-11-10（`7a39f0337` 快进并入 main；用户接受取舍；评审跟进交票 84）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 模型调用失败时核心库 `run.status_detail` 保存结构化或面向用户的原因，relay 的原始 JSON 只保留在 Attempt 记录中。

**来源：** 候选 60014fae 与 048ea270 原生复核观察 (b)：卡片已显示纯文本提示，但 `run.status_detail` 仍存 `durio-relay API error (502): {"message":…,"type":"durio_relay"}`（[native-60014fae R5](../deliveries/native-60014fae-2026-11-10/README.md)）。

## Acceptance criteria

- [ ] 新写入的 `status_detail` 不含 relay JSON 原文；Attempt 的原文仍可在 Trace 中回读。
- [ ] 不迁移既有行，旧值的展示路径不变；若需迁移，由协调者编号。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。

## 实施记录（2026-11-10）

- 分支 `codex/p1-fu-81`（起点 `codex/p1-followups-77-83`）。
- 做法：中继自己的错误答复（`relay.rs` 的 `error_response`，`{"type":"durio_relay","message":…}`）经 Pi 包成 `durio-relay API error (<status>): <JSON>` 回到宿主。`relay.rs` 新增 `relay_reason`，紧挨答复格式，识别这一形状并取出「原因（HTTP 状态码）」；`run_manager::status_of` 在 Provider 报告失败时用它替换原文，识别不了的原文照旧保存。上游自己的错误答复（如 `type: server_error`）不受影响。只影响新写入的行，不迁移旧行，前端展示路径未改。
- 测试：复用真实入口用例 `run_manager::tests::model_policy::pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened`（真实 Gateway／Pi／中继，关闭的本机端口），新增断言：`status_detail == "durio relay: 无法连接上游（HTTP 502）"`；最后一次 Attempt 的 `transport_error` 经 `attempt_records`（Trace 回读入口）仍含连接目标 `127.0.0.1:<端口>`；同一用例的上游 HTTP 500 Run 仍保存含 `"type":"server_error"` 的原文。
- 证据：RED `.scratch/checks/fu-81-status-detail-red/`（`TEST_FAILED`，left 为 `durio-relay API error (502): {"message":"durio relay: 无法连接上游","type":"durio_relay"}`）；GREEN `.scratch/checks/fu-81-status-detail-green/`（`run_manager::tests::` 329 passed，含上述用例、`a_relay_token_that_does_not_match_never_reaches_the_upstream`、`upstream_faults_through_real_pi_keep_what_was_received_and_never_claim_success`）。
- `pnpm check`：产品提交 fcb9ce185 的 pre-commit 运行，PASS。
- 度量：crapper（`--no-coverage`）`relay_reason` CC 5、`status_of` CC 6，即使零覆盖 CRAP 上限也由 CC 决定；GREEN 覆盖两条分支。mutator 对 `relay_reason` 的 2 个变异点（1161、1163）全部 KILLED（`.scratch/checks/fu-81-mutator.txt`）；`status_of` 新行没有 mutator 变异点，删去该行即 RED 本身。dryer 无涉及改动函数的候选。
- 说明：中继合成的 502 JSON 本身从未写入 Attempt 记录；Attempt 保存的是上游连接错误原文（`transport_error`），它在 Trace 中可回读。
- 验收项：
  - 新写入的 `status_detail` 不含 relay JSON 原文；Attempt 原文仍可在 Trace 中回读：通过（自动化，上述 GREEN）。
  - 不迁移既有行，旧值的展示路径不变：通过（无迁移；`runView.ts` 未改，旧行仍按 `lastAttemptUnreachable` 显示纯文本）。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-81` HEAD `733021be21734cfa7ff0ffffb71f59e2ad68bdd2`（实现提交 `fcb9ce18`、实施记录 `bbeec0ca`，及该分支自身并入集成分支的合并 `733021be`）。
- 合并提交：`bdf61bee4422090fd0b39bac28e3af12c8d78642`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `d1bff74a`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行，exit 0——Rust 1128 passed／0 failed／26 ignored（含 `run_manager::tests::model_policy::pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened`），desktop 427／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-81-bdf61bee/pnpm-check.log)）。

| 验收项                                                                         | 现状                                                                               |
| ------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| 新写入的 `status_detail` 不含 relay JSON 原文；Attempt 原文仍可在 Trace 中回读 | 通过：`fu-81-status-detail-red`／`fu-81-status-detail-green` 与合并后 `pnpm check` |
| 不迁移既有行，旧值的展示路径不变                                               | 通过：无迁移，`runView.ts` 未改，合并后 `pnpm check` 通过                          |

State 保持 open（协调者例外）：两项验收虽都有证据，协调者要在集成 code-review 中核对「宿主从 Pi 包装后的错误字符串（`durio-relay API error (<status>): <JSON>`）反解析中继原因」这一做法，是否应改为在中继产生错误处直接记录原因。核对结论出来后再决定关闭或返工。未推送、未合 main、未写 GitHub。

## 评审修复记录（2026-11-10）

- 分支 `codex/p1-fu-review`（集成 code-review 修复 F1）。
- 做法：去掉宿主对 Pi 包装字符串的反解析。中继在为某个 Run 产生自己的错误答复时（`Shared::reply`：读取请求失败、`unsent` 的四种拒发、无法连接上游、转发任务异常结束、强退中的响应），先把「原因（HTTP 状态码）」记为该 Run 的宿主事实（`Shared.replies`），再返回 `error_response`；上游真实答复转发给 Provider 时（`stream_back`）清除它，重试连上上游后不会误报。`run_manager::apply` 在 `Finished` 时取 `Relay::take_reply` 交给 `status_of`，失败的 Run 直接记这个原因；`relay_reason` 已删除。token 无效（401）与未知端点（404）不记，避免未授权请求写入别人的原因。上游自身错误体（如 `server_error`）照旧保存原文。
- 证据（`.scratch/checks/fu-rv-f1/`）：纯重构前后 GREEN `green-before`／`green-after`（`pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened`，三条断言不变）；补断言后基线 `green-baseline`（加 `relay::tests::a_connection_that_never_opened_is_retried_as_another_attempt_of_the_same_request`：重试连上后 `take_reply` 为 None）。
- 度量：crapper（覆盖率取自 `cargo llvm-cov -p durio-desktop -- relay:: model_policy::`，`crapper.txt`）`handle` 7／76.5%／7.6，`stream_back` 7／88.6%／7.1，`status_of` 6／94.7%／6.0，`forward` 6／100%／6.0，`unsent` 5／100%／5.0，`start_exchange`、`take_reply`、`reply` ≤2。手工变异 3 个全部 KILLED（`compare-*-report.json`）：删 `stream_back` 的清除、删 `reply` 的记录、`status_of` 不用中继原因。dryer 无涉及改动函数的候选。
- 协调者裁定：中继合成的 502 JSON 不含 Attempt `transport_error` 之外的事实，验收项「原文只留在 Attempt」按 `transport_error` 理解，接受。
- 验收项现状不变：两项仍为通过（证据如上）。

## 合并记录（2026-11-10，集成 code-review 修复）

- 来源：`codex/p1-fu-review` HEAD `fdc001e51`（本票相关：`8e0fb6848` F1 中继记录自身答复原因、删除 `relay_reason`）。
- 合并提交：`cd4b43d9e98ae60ee76325b0a1281109f6a8e0f1`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `d4dd8b8e6`），无冲突。
- `pnpm check` 经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行（pre-commit），exit 0——Rust 1129 passed／0 failed／26 ignored，desktop 430／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）。

## Closeout record（2026-11-10，集成 code-review 修复并入后本地关闭）

| 验收项                                                                         | 结论 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------------------------------------------------ | ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 新写入的 `status_detail` 不含 relay JSON 原文；Attempt 原文仍可在 Trace 中回读 | 通过 | 首版 RED／GREEN [`fu-81-status-detail-red`](../../checks/fu-81-status-detail-red/)／[`fu-81-status-detail-green`](../../checks/fu-81-status-detail-green/)；F1 改为中继处记录原因后，[`fu-rv-f1`](../../checks/fu-rv-f1/) 的 `green-before`／`green-after`（`pi_sends_each_call_once_and_only_the_relay_retries_a_connection_that_never_opened` 三条断言：`status_detail` 精确值、Attempt `transport_error` 经 Trace 回读、500 Run 保存原文）与 `green-baseline`（重试连上后 `take_reply` 为 None），三处手工变异 KILLED（`compare-*-report.json`）；协调者裁定「原文只留在 Attempt」按 `transport_error` 理解，接受；合并后 `pnpm check` PASS |
| 不迁移既有行，旧值的展示路径不变                                               | 通过 | 无迁移；`runView.ts` 未改，旧行仍按 `lastAttemptUnreachable` 显示纯文本；合并后 `pnpm check` PASS                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

未推送、未合 main、未写 GitHub。

## 并入 main 与评审记录（2026-11-10）

`codex/p1-followups-77-83` `7a39f0337` 已快进并入 `main`。State 不变。

- 用户于 2026-11-10 接受本票的取舍：删掉测不到的清理后，没有走到 `Finished` 就结束、且最后一次模型调用由中继自己答复的 Run，会在 `Shared.replies` 里留一条按 run_id 存放的短原因，进程退出时释放。两轴评审核对过这段描述属实，每个 Run 至多一条，没有别的状态会累积，两项验收都不依赖被删掉的清理。
- 评审发现 `status_of` 不看失败阶段就采用中继原因，Adapter 阶段的失败可能记下过期的中继原因；连同在 `replies` 注释里写明上述上界，交[票 84](84-relay-reason-by-stage-review-followups.md) 第 1、2 项。

未推送、未写 GitHub。
