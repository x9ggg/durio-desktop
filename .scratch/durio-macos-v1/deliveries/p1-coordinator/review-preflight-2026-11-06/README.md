# P1 收尾前定向核对（2026-11-06）

候选 `c7ec88d0072f4e3d183272a630f742a5a19d39b5`。本轮是协调者对两个已有交接点的本地 Standards／Spec 定向核对；最终整合集成候选还要做独立双轴评审。

## Standards

票 71 的 `682feb94` 为 `usageRows` 新增未记录 Attempt 分支。票 71 的 `crapper-ts-2.txt` 在此前测得 CC 9，最终关闭记录仍声称所有改动函数低于 10。票 75 的最终 `checks/crapper-ts-5.txt` 测得此函数 CC 10、覆盖率 100%、CRAP 10.0。当前 `apps/desktop/src/runView.ts` 与 75 已交付候选 `1d17fb81` 的 blob 同为 `cfd6174e8a63109467046e063ff096f2d9f6c377`。75 仅导出 `Count`／`COUNTS`，分支来自 71。复用仍适用的测量，按票 47 Testing Decisions 与已调用 ub-mode 的每函数 CRAP <10 约定，71 重开。修复须保持未知、真实零值、部分值、首终值与迟到报告语义。

## Spec

`VerificationPanel` 对同一 `VerificationView` 调用 `reportView` 和 `itemRows`。前者显示当前需求判断，后者在 requirement 条目固定返回 `REQUIREMENT`，即使已确认仍显示「未验证」。75 原生 `native/hitl-ax-4-passed-and-result-rate.txt` 的 296–310 行已同时出现通过与未验证。当前纯视图真实入口复现见 `requirement-row-red/`，唯一预期用例断言失败，输出原样保留。

该显示与票 68 对当前需求判断、证据复用与失效的要求矛盾。68 重开，修复应从同一宿主当前判断读取结果与依据，覆盖确认前、确认后以及相关变化后的失效；维持需求确认与命令检查证据的区分。测试没有运行原生 GUI，不将本复现声称为原生验收。

## 边界

各一项已证实的问题，等待 fresh implementer 与独立 merger。68 前置 63 仍开放，先做独立 UI 修复准备，完整关闭仍待前置。本次未对其他历史指标下结论，最终评审继续核对有证据的未满足项。未增加产品范围或性能门槛。
