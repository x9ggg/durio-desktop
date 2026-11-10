# 81：run.status_detail 不再保存 relay 的原始 JSON 错误文本

ID: 81
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射）
Updated: 2026-11-10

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
