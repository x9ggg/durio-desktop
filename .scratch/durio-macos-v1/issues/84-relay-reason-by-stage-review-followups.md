# 84：Run 失败原因只在模型阶段采用中继答复，并补齐 77–83 评审跟进项

ID: 84
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-14 用户接受集中验收结果，本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-14 本地 closed／completed，追加 main 合入记录；恢复远端后创建映射、同步实现／验收／关闭并回读）
Updated: 2026-11-14（已接受、本地关闭并合入 main）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 77–83 并入 main 后的评审跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 四项小修，互不依赖。

1. `status_of`（`apps/desktop/src-tauri/src/run_manager.rs`）只在失败阶段为 `ProviderStage::Model` 时采用 `relay_reply`；Adapter 阶段的失败记 Provider 报告的原因。
2. `apps/desktop/src-tauri/src/relay.rs` 的 `replies` 字段注释写明留存上界：没有走到 `Finished` 就结束、且最后一次模型调用由中继自己答复的 Run，每个留一条短原因，进程退出时释放。
3. 受理后、Run 列表刷新前，发送区显示的续作目标与实际发送的 `taskId` 一致。
4. `DURIO_MODEL_BASE_URL` 带查询串或片段时的读取路径有用例固定报错。

**来源：** `main`（`b8fccb7c3`）到 `codex/p1-followups-77-83`（`7a39f0337`）的两轴评审，2026-11-10，无硬违规、无阻断项。

- 第 1 项：两轴各自指出。`let detail = relay_reply.unwrap_or(detail);` 不看 `stage`。中继答复过一次之后，Run 若在 Adapter 阶段因别的原因失败，记下的是过期的中继原因。依据 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)「一个结论只有一个来源」。
- 第 2 项：用户于 2026-11-10 接受票 81 的取舍（见[票 81](81-status-detail-relay-json.md) 的评审记录）；代码里没有写明这项取舍，读者会当成遗漏。
- 第 3 项：`onStarted` 把 `picked.task` 设为新受理的 Task，列表刷新前 `composerTask(runs, task)` 在列表里找不到它的 Run，发送区显示「新任务」，「新任务」按钮不可用；此时发送用的是 `task.id`，实际续作该 Task（`apps/desktop/src/RunsPanel.tsx` 的 `Composer`、`apps/desktop/src/turnContextView.ts` 的 `composerTask`）。`main` 在 77 之前也是这样。
- 第 4 项：票 82 的读取路径用例只覆盖已存修订（`model_settings.rs`），环境变量入口（`model_service.rs` 的 `ENV_BASE_URL`）没有专门用例。

## Acceptance criteria

- [x] 中继自己答复之后，Run 在 Adapter 阶段失败时，状态原因是 Provider 报告的原因；Model 阶段失败仍记中继原因，票 81 的两项验收保持。
- [x] `replies` 的字段注释写明留存上界与释放时机。
- [x] 受理后、列表刷新前，发送区显示的续作目标与实际发送的 `taskId` 一致。
- [x] `DURIO_MODEL_BASE_URL` 带查询串或片段时，读取路径报「不是有效的地址」并说明原因，有用例固定。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。第 2 项只改注释，不需要 RED。第 3 项以 `turnContextView` 的纯函数用例为证据；涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

评审里其余的判断项不在本票内：清除 reply 的时机分在三处、`take_reply` 返回拼好的字符串、导出失败提示就地拼装、`(owner, run, task)` 可直接传 `Picked`。

## Implementation record（2026-11-10）

分支 `codex/84-relay-reason-by-stage`，从 `main`（`042e74c6a`）开出。

| 项  | 改动                                                                                                                       | 证据（`.scratch/checks/`）                                                                                                                                                                                                                                                                                       |
| --- | -------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | `status_of` 按阶段取原因：Adapter 记 Provider 的原因，Model 才用 `relay_reply`                                             | 新用例 `run_manager::tests::model_policy::a_relay_reply_names_the_failure_only_when_the_model_stage_failed`：RED `fu-84-stage-red`（`TEST_FAILED`，left 为 `Failed { stage: Adapter, detail: "durio relay: 无法连接上游（HTTP 502）" }`）→ GREEN `fu-84-stage-green`；票 81 的真实入口用例在 `pnpm check` 中通过 |
| 2   | `replies` 字段注释写明留存上界与进程退出时释放                                                                             | 只改注释，无 RED                                                                                                                                                                                                                                                                                                 |
| 3   | `composerTask`：`taskId` 非空但列表里还没有它的 Run 时，显示「继续刚受理的任务」，`continuing: true`（「新任务」按钮可用） | 纯函数用例 `a task just accepted but not yet in the run list is what the composer continues`：RED `fu-84-composer-red` → GREEN `fu-84-composer-green`                                                                                                                                                            |
| 4   | 行为已存在，只补用例 `model_service::tests::an_environment_address_with_a_query_or_fragment_is_reported_when_selected`     | 无法取得 RED，改用变异：基线 `fu-84-env-query-baseline` PASS；隔离 worktree 中把查询串／片段检查改为 `if false` 后得 `fu-84-env-query-mutant`；比较 `fu-84-env-query-compare.json` 为 KILLED                                                                                                                     |

- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 运行，exit 0，Rust 1131 passed／0 failed／26 ignored（[日志](../../checks/fu-84-pnpm-check.log)）。
- 两轴 code-review：无硬违规，无错误实现，无范围蔓延。判断项（不改）：第 3 项文案不带任务标识和轮次；「刚受理」依赖调用方 `inWorkspace` 已按 Workspace 过滤 `picked`；受理后 `list_runs` 刷新失败时会一直显示这条文案，但仍与发送的 `taskId` 一致。
- 第 3 项触及界面文案与按钮可用性；按本票规格以纯函数用例为证据，未做 WebKit 夹具或签名 A 原生复核。是否重新签名并做原生复核，交协调者判断。

## Comments

- 2026-11-10：按用户裁定「按建议做」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-10：本地实施完成，见 Implementation record。State 保持 open，待接受；未推送、未合 main、未写 GitHub。
- 2026-11-14：按用户要求保留 `7eae4d735` 的全部实现，产品文件逐字未改。随票 85 新增真实 `RunsPanel` 的 WebKit 合成宿主夹具：受理后列表仍旧时显示「继续刚受理的任务」，「新任务」可用，第二次发送带 `accepted-task`；点击「新任务」后第三次发送的 `taskId` 为 null。[7/7 收据](../../checks/fu-85-composer-green/receipt.json)、[受理窗口截图](../../checks/fu-85-render-green/accepted-1100.png)。这补充了第 3 项的 WebKit 界面证据，不是签名 A 原生或真实 Provider 调用。两票待集中接受，见 [验收包](../deliveries/84-85-acceptance-2026-11-14/README.md)；State 保持 open。
- 2026-11-14：用户明确授权集中原生验收及新 A 构建／签名。候选为本票提交加 #85 已评审补丁；新 A 的 CDHash 为 `5dc67827fde5759064901d19ce05a4d10840542a`，strict 验签通过。原生任务选择、重置、复选及 Workspace 往返显示均正常；短刷新窗口仍复用上条确定性 WebKit 证据，其余本票行为复用已绑定自动化，不声称本轮做过真实 Provider 请求。前后 Run／ModelRequest／Attempt 为 5／23／25，正常退出。[构建、签名与原生证据](../deliveries/native-84-85-2026-11-14/README.md)。State 保持 open 待用户集中接受，未提交、未推送、未合 main、未写 GitHub。

## Closeout record（2026-11-14，用户接受并本地关闭）

用户原话：「接受 #84／#85 的集中验收结果，关闭两票，并本地提交实现和验收证据，暂不推送。」据此设置 `State: closed`、`Resolution: completed`；`GitHub: none`、`Sync: pending` 保持，不声称远端已关闭。

四项验收均已满足：Model／Adapter 失败原因选择、留存边界注释与环境地址拒绝由既有自动化／源码证据承担；受理短窗口与再次发送的 Task 身份由 WebKit 确定性夹具承担。本轮签名 A 原生补充任务重置、复选与 Workspace 往返，未宣称原生捕获短刷新窗口。

接受候选为 `7eae4d735` 加 #85 已评审补丁（SHA-256 `73e9acfcbfc8ab55c96ae97fb2b7b3b6829d3a2c31ab5f3e9eef249551b07683`），新 A CDHash `5dc67827fde5759064901d19ce05a4d10840542a`。本地两轴评审无发现，原生完成后源码和签名包回读一致；Run／ModelRequest／Attempt 保持 5／23／25。完整 [集中验收包](../deliveries/84-85-acceptance-2026-11-14/README.md)、[原生报告](../deliveries/native-84-85-2026-11-14/README.md) 及历史失败／限制保留。

本次授权覆盖实现、验收证据和关闭记录的本地提交；#84 已有提交 `7eae4d735` 保留，不改写历史。不推送、不合 main、不写 GitHub。

## Main integration record（2026-11-14）

用户随后明确要求「把 #84／#85 的实现和验收记录本地合入 main，暂不推送」。`main` 从 `042e74c6aec2e34e23e7743db64fa0cfd550309f` 快进到来源分支 `codex/84-relay-reason-by-stage` 的 `33d58189bb5f27d00699528ce55977ee55730441`，包含 #84 的 `7eae4d735` 与 #85／集中验收的 `33d58189b`。无冲突、未生成新的产品代码，复用该提交已通过的 pre-commit `pnpm check` 和已接受原生证据；[合入回读](../deliveries/native-84-85-2026-11-14/main-merge.json) 记录树身份与检查日志哈希。State 保持 closed／completed，来源分支保留。后续只提交合入记账；未推送、未写 GitHub。
