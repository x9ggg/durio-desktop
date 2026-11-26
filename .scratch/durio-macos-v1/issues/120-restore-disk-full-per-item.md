# 120：恢复时磁盘满逐项报告

ID: 120
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-120（2026-11-26 认领，分支 `impl/120`）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 恢复改动写到一半磁盘满了，用户看到按文件列出的结果：哪些已恢复、哪些失败、哪些未知，而不是「全部成功」。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 恢复写入中途遇到 ENOSPC 时，已写完的项记为成功，写入失败的项记为失败，无法确定的项记为未知。
- [ ] 界面不显示全部成功。
- [ ] 不自动重放；之后再次发起恢复时按既有的恢复前检查处理，不覆盖之后的新内容。

## Scope and verification

不做恢复前的空间预检；低空间阈值阻止新写入批次留给数据生命周期规格。既有的「恢复中断」路径已能按项报告时，本票只补证据。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：接缝 ①，在恢复的写入处注入 ENOSPC。优先用既有的故障注入方式；恢复的文件写入处没有可注入的位置时，只在恢复模块内部加最窄的一个，不改变对外接口。先例是「中断后按项读回未知」。`hdiutil` 小卷上的实跑由协调者在原生验收中完成。领域依据：[票 09](09-file-git-recovery.md#answer) `09:98,139`。本票通过只证明本切片，不自动宣告 P2「Git 能力与恢复」行通过。
