# 118：Verification：Git 操作后证据失效，非 Node 项目

ID: 118
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-118（2026-11-26 认领，分支 `impl/118`）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户切换分支、合并，或接受了「让 durio 解决」的结果之后，之前的验证证据如果检查过的文件变了，就不再算数；非 Node 项目的测试项如实显示为「未验证」。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 已有验证证据后，Git 分支切换改变了它检查过的文件，判定为过时。
- [ ] 合并（面板「继续」完成，或在外部完成）改变了它检查过的文件，判定为过时。
- [ ] 接受「让 durio 解决」产出的改动批次后，受影响的验证证据判定为过时。
- [ ] 没有 `package.json` 的项目（一个 Python／uv 或 Cargo 夹具）：测试项为「未验证」并写明原因，不判失败，也不判通过。
- [ ] 登记 Verification 行已有证据的用例及票 12 行号：错误复用、人工项缺失与带缺口结束、自动修复预算与无进展停止、检查点恢复后证据失效。

## Scope and verification

沿用既有的磁盘清单比对机制，不为 Git 操作另设失效规则。不做非 Node 生态的命令发现；子 Worktree 整合属 P3。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①，复用票 86 的真实仓库夹具；先例是「恢复后证据过时」。领域依据：[票 12](12-verification.md#answer) `12:105,131`、[票 22](22-project-workbench.md#answer) `22:115`。本票通过只证明本切片，不自动宣告 P2「Verification 全部」行通过。
