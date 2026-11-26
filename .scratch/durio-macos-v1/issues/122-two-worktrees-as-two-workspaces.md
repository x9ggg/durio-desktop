# 122：同一仓库的两个 worktree 作为两个 Workspace

ID: 122
Type: task
Status: ready-for-agent
State: open
Assignee: durio-impl-122（2026-11-26 认领，分支 `impl/122`）
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-26 本地新建；远端恢复并获授权后创建真实映射）
Updated: 2026-11-26

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户把同一仓库的主工作树和一个 linked worktree 分别作为两个 Workspace 打开，两边的 Run 各自写入；durio 如实反映共享 refs 的变化，不假装两边隔离，宿主的 Git 路径也不执行仓库配置的程序。

**Blocked by:** None（可立即开始）。

## Acceptance criteria

- [ ] 主工作树与一个不嵌套的 linked worktree 作为两个 Workspace，两边各有一个写入 Run 时可以同时写入，不因属于同一仓库而互斥。
- [ ] 一边提交或改变分支后，另一边的 Git 面板如实显示共享分支引用的变化；另一边自己的 HEAD 未变时，恢复前检查不误报差异。
- [ ] 共享 Git 目录里配置的 hooks、filters 与 fsmonitor，在宿主的 Git 读取、批次的基线扫描阶段与恢复路径上都不被执行。
- [ ] linked worktree 放在主工作树目录之内时，按既有的嵌套 Workspace 规则共享写入归属，不回退。

## Scope and verification

不做多 Workspace 的界面（票 22）。

验证沿用[父规格的 Testing Decisions](114-p2-near-pass-rows.md#testing-decisions)：两边同时写入用接缝 ②，其余用 ①；复用票 86 的真实仓库夹具（含 linked worktree 与带 hook 的仓库），配置程序是否执行用标记文件判断。实施时先核实两个不嵌套的 Workspace 指向同一 Repository 时，写入归属确实互不排斥。领域依据：[票 09](09-file-git-recovery.md#answer) `09:109,110,141`。本票通过只证明本切片，不自动宣告 P2「Git 能力与恢复」行通过。
