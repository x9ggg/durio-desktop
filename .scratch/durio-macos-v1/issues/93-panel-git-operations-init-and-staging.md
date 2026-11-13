# 93：面板写操作通路：初始化 Git、暂存、取消暂存、放弃更改

ID: 93
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 90
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以在 durio 里初始化仓库、按文件暂存与取消暂存、确认后放弃某个文件的更改。这是面板第一组写操作，同时建立「面板操作在执行边界内运行一条 git 命令并留下两段式记录」的通路。

**Blocked by:** [90](90-uncommitted-changes-and-diff-targets.md)。

## Acceptance criteria

- [ ] 面板发起的每个 Git 操作都是系统 git 的一条非交互命令，在该 Workspace 的执行边界内运行；隔离自检未通过或工具链不一致时不执行并说明原因。
- [ ] 命令以参数数组传递、不经 shell，文件路径作为路径参数而非选项被解释；带空格、前导连字符或非 ASCII 字符的文件名同样正确。
- [ ] 每个操作先登记意图、再登记结果（成功或失败、原始输出、前后 HEAD）；记录写不下时不执行。
- [ ] 非 Git 目录在 CommitBox 位置显示「初始化 Git…」；初始化后目录成为仓库，既有文件内容不变，状态随即可见。
- [ ] 在「仓库未提交改动」里勾选与取消勾选即暂存与取消暂存整个文件；文件树右键菜单提供同样的操作。
- [ ] 外部做的部分暂存在面板展示与刷新后保持原样，只有用户对该文件显式操作时才改变。
- [ ] 「放弃更改」需确认，确认框写明将丢失的内容；取消则不发生任何变化。
- [ ] 这些操作不建立改动批次，也不占用 Agent 的写入归属。

## Scope and verification

不含提交、分支与合并类操作。不提供 hunk／行级暂存。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①（经真实执行监督器）与 ③；为场景 4 的「部分暂存原样保留」提供前提。领域依据：[票 41](41-git-operations-surface.md#answer) Q1／Q3、[票 22](22-project-workbench.md#answer)「文件树」、[票 25](25-isolation-route.md#answer)。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。
