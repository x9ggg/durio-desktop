# 121：既有 Git 项目里拒绝与恢复改动

ID: 121
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-121（2026-11-26 认领，分支 `impl/121`）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户在一个已有未提交修改、未跟踪文件和已暂存内容的 Git 项目里让 Agent 工作，之后拒绝或恢复 Run 的改动时，自己原有的内容、index 和 HEAD 都原样保留。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 经真实 Run 入口：Run 之前项目里有未提交修改、未跟踪文件，以及与工作区不同的已暂存内容；Run 写入后拒绝整个改动批次，Run 写入的内容回到基线，用户原有的三类内容原样保留。
- [ ] 同样的前提下按代码检查点恢复，结果同上。
- [ ] 两种情形下 index 字节不变，HEAD 与分支引用不变，工作区 diff 与暂存 diff 分别显示且不变。
- [ ] 一条输入影响多个执行批次时，记录实际建立的基线与批次，不在消息到达时伪造恢复点。

## Scope and verification

本行的「检查点」只指改动批次自动建立的代码检查点，不含手动检查点。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ②（真实 Gateway、Pi SDK、宿主中继、本机假上游与真实执行监督器），复用票 86 的真实仓库夹具摆出起始状态；一条输入多批次可用 ①②。中样本（本仓库固定提交的本地克隆）上的原生验收由协调者完成。领域依据：[票 09](09-file-git-recovery.md#answer) `09:105,140` 与验收场景表、[票 23](23-quality-and-acceptance.md#answer)。本票通过只证明本切片，不自动宣告 P2「既有项目改动保护」行或「Git 能力与恢复」行通过。
