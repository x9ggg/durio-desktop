# 75：展示有来源的费用与结果率

ID: 75
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-06 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-75-usage-cost-and-results，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 68, 71
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-06（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 参考价格、换算和用量保留来源与未知；Task 结果率使用 Verification 及明确分母。

**Blocked by:** [68：判断完成、复用证据与有限修复](68-verification-and-bounded-repair.md)、[71：重开后查询历史与完整 Trace](71-history-and-trace.md)。

## Acceptance criteria

- [ ] 在实际请求／任务范围展示可追溯的用量与参考费用，保留原始值、单位、来源和价格规则版本；缺失用量或价格显示未知，不填零。
- [ ] 启用可选币种换算时保留原币种、汇率来源及适用时间／版本，费用明确为参考估算，不冒充实际扣款或账单。
- [ ] Task 结果率按 Verification 事实及明确时间／对象范围计算，显示分子、分母和缺口；HTTP 200、Run completed 或重复 Run 不直接充当任务成功。
- [ ] 迟到 usage 去重后正确更新相应范围，partial／final 与估算不被重复累加，历史价格修订不偷偷重写原依据。
- [ ] 验证缺失／零值、迟到用量、价格修订、可选换算与不同 Verification 结果的分母；不猜摊订阅月费。

## Scope and verification

只交付 P1 单路径统计表达，不建设账单／余额同步、模型比较或排名。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 11](11-trace-and-usage.md)、[票 12](12-verification.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-06：票 68／70／71 交接（协调者登记）：71——Attempt 的可信终值只取首个终止事件，迟到报告单列（`attempt.late_usage`）且不参与汇总；usage 未知与 0 分开显示（未记录 Attempt 的 usage 为「未知」）。70——逻辑 ModelRequest 关联各次 Attempt，重试计入同一请求。68／67——Verification 计划、VerifyReport 与修复事实在核心库（`store/verification*`），Task 结果率的分子分母须取自这些事实。票 15：订阅制不按请求摊月费。
- 2026-11-06：前置已关闭，认领实施；本票分支 `codex/p1-75-usage-cost-and-results`。未推送、未写 GitHub。
