# 84：Run 失败原因只在模型阶段采用中继答复，并补齐 77–83 评审跟进项

ID: 84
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
Updated: 2026-11-10（本地新建）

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

- [ ] 中继自己答复之后，Run 在 Adapter 阶段失败时，状态原因是 Provider 报告的原因；Model 阶段失败仍记中继原因，票 81 的两项验收保持。
- [ ] `replies` 的字段注释写明留存上界与释放时机。
- [ ] 受理后、列表刷新前，发送区显示的续作目标与实际发送的 `taskId` 一致。
- [ ] `DURIO_MODEL_BASE_URL` 带查询串或片段时，读取路径报「不是有效的地址」并说明原因，有用例固定。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。第 2 项只改注释，不需要 RED。第 3 项以 `turnContextView` 的纯函数用例为证据；涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

评审里其余的判断项不在本票内：清除 reply 的时机分在三处、`take_reply` 返回拼好的字符串、导出失败提示就地拼装、`(owner, run, task)` 可直接传 `Picked`。

## Comments

- 2026-11-10：按用户裁定「按建议做」新建。未认领、未实施；未推送、未写 GitHub。
