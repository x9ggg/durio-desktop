# 119：Verification：报告解析支持边界

ID: 119
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-119（2026-11-26 认领，分支 `impl/119`）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 测试输出被截断、缺失或解析不了时，Verification 记为缺口，不推算测试数量；只看退出码的证据，用户能看出它的强度。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 测试输出被截断时记为缺口，不给出测试数量。
- [ ] 测试输出缺失时记为缺口。
- [ ] 可识别框架（`node --test`、TAP、vitest、jest）的命令退出码为 0 但找不到可解析的汇总时，记为缺口，不判通过。
- [ ] 无法识别框架的命令只看退出码，界面标明这条证据只来自退出码。
- [ ] 支持范围不变：`node --test` spec 汇总、TAP 汇总与 `ok`／`not ok` 行、vitest 文本汇总、jest 文本汇总；不解析 JUnit XML 与 JSON 报告文件，不改测试命令。

## Scope and verification

盘点显示，无可解析汇总、exit 0、输出非空时，现有判定为通过且无测试数量。实施时先核实它对可识别框架是否也如此，以及界面是否已标明只看退出码；违反 `12:91` 的按原文修正，已满足的只补证据。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①（验证判定）与 ③（证据强度的显示）。领域依据：[票 12](12-verification.md#answer) `12:91,97`、[票 67](67-verification-plan.md) `67:74`。本票通过只证明本切片，不自动宣告 P2「Verification 全部」行通过。
