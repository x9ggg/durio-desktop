# 71：重开后查询历史与完整 Trace

ID: 71
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-05 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-71-history-and-trace，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 60, 70
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-05（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 查询会话、工具、请求原文、附件快照及来源；正确区分 partial、final、缺失和真实零值，迟到 usage 去重。

**Blocked by:** [60：同一任务多轮对话与上下文快照](60-turn-context-snapshots.md)、[70：配置变更、重试与发送边界生效](70-model-send-policy.md)。

## Acceptance criteria

- [ ] 应用重开或离线时可以查询 Session／Task／Turn／Run、工具与逐次 ModelRequest／Attempt，身份链和来源关联不依赖当前活 Run。
- [ ] 用户可打开脱敏请求／响应、完整工具结果及实际发送的附件／说明快照，显示原始版本与采集状态；历史读取不依赖已失效的短期 token。
- [ ] 所有实际启用模型入口经同一中继采集契约；未满足记录条件的压缩／摘要等入口不启用，必要记录失败阻止新的依赖动作。
- [ ] partial、final、未返回字段、真实零值和采集缺口分别显示；迟到 usage 按来源归并去重，不覆盖已有可信终值或重复累加。
- [ ] 验证重开回读、上下文后来变化、Blob 缺失／损坏、迟到 usage 与记录失败；脱敏和缺口分开，不能以内存副本补造缺失历史。

## Scope and verification

只交付 P1 的历史查询和 Trace 完整性，不扩展导出、清理、账单同步或跨项目分析。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 11](11-trace-and-usage.md)、[票 19](19-storage.md)、[票 7](07-agent-gateway.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 60 交接（协调者登记）：Turn 上下文由宿主 `turn_context.rs` 准备，`HostFrame::StartRun.context`（`RunContext`、`InstructionText`、`PriorTurn`）交给 Pi；历史只含此前各 Turn 交出的用户消息与 Run 回复，此前工具调用不进入后续 Run 上下文；快照读回缺失为 `null`、损坏报错。接口摘要见 `deliveries/60-turn-context-snapshots/README.md`。 Trace「Turn 上下文」卡已展示说明来源、附件版本与门控决定。
- 2026-11-05：票 70 交接（协调者登记）：逻辑 ModelRequest 与每次 Attempt 已关联（中继 `Shared::decide` 为首发与重试共用的最终发送边界；只重试连接从未建立的失败）；Binding 记录选用来源（设置修订，受理时冻结）、参数与限制（`ProviderBinding.modelSource`／`parameters`、`RunModel.limits`）；服务状态变更表 `model_service_change`（迁移第 31 条）。Trace 已显示选用来源、凭证来源与参数行。原生观察到停用／撤权后 Run 面板 readiness 不刷新（交最终评审，不属本票）。
- 2026-11-05：前置 60、70 已关闭，认领实施；本票分支 `codex/p1-71-history-and-trace`。未推送、未写 GitHub。
