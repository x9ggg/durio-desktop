# 124：既有项目恢复后 index 写入者与 Git 面板刷新

ID: 124
Type: task
Status: needs-triage
State: open
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-27（新建）

父规格：[114：P2 近通过行收尾](114-p2-near-pass-rows.md)；编号为本地编号。这是一张诊断票，查清[票 121：既有 Git 项目里拒绝与恢复改动](121-existing-git-project-reject-and-restore.md)原生验收里的两处现象。121 保持 closed，Resolution 不改。

第 2 项（Git 面板不自动刷新）**超出了票 121 的验收条目**，是用户 2026-11-27 批准额外查的。

**来源：** [规格 114 原生验收](../deliveries/114-p2-near-pass/native-20261126/README.md)的 C-1。中样本是本仓库 `f0c3fe356` 的 `git clone --local`，44,898 个跟踪文件，Run 经本机假上游执行探针 `durio-probe.sh`。证据目录 `/Users/nineofour/Durio-artifacts/native-113-114/114b/`。被测构建 `impl/113` `303fb1a6e`，`durio-desktop` sha256 `f4bb91386f09fe49b62acb46c22d0280934ff8030c2ac15dde93a5a4371ca25b`。

## 问题 1：恢复后 `.git/index` 被改写，写入者不明

**现象：** 整批拒绝、按代码检查点逐文件恢复两种情形下，`.git/index` 的字节都变了。条目不变，两类 diff 也不变，只有 stat 缓存被刷新了。

- 情形 1（整批拒绝）：拒绝后约 2 秒取的 sha 与 Run 前相同，但 inode 已经变了；之后 index 在拒绝后约 8 秒被改写。这一轮执行者的 `state.sh` 用的 `git status`／`git diff` 没有加 `GIT_OPTIONAL_LOCKS=0`，可能是执行者自己刷新了 index。
- 情形 2（逐文件恢复）：执行者已改为 `GIT_OPTIONAL_LOCKS=0`，并另开 `index-watch.sh` 每 0.5 秒记录一次 index 的 inode、mtime 和 sha。index 在 `1795721983610` 被改写（inode 277919788 → 278114020，sha `0fb58da7…` → `d890a53a…`），时间在 CODING_STANDARDS.md 改名恢复后约 28 秒、对 AGENTS.md 第一次点击后约 6 秒。`git ls-files --debug` 显示只有 CODING_STANDARDS.md 条目的 ctime 变成恢复后的 `1795721955`。

**证据：** `state-before/index.sha`、`state-after-reject/index.sha`、`state-before-c1b/index.sha`、`state-*-c1b*/index.sha`、`index-watch-c1b.log`、`index-copy-1795721983.bin`。

**已排除：**

- 宿主读 Git 状态用 `update_index(false)`（`apps/desktop/src-tauri/src/git_read/status.rs:62`），不写 index。
- git CLI 只在 `git_panel.rs` 的面板操作里调用；这次没有做面板操作。
- 情形 2 里执行者自己的 `state.sh` 已不写 index（AGENTS.md 恢复后又跑了一次，index 没有变）。
- 自动整链测试 `run_manager/tests/existing_project.rs` 断言了 index 字节不变，并且通过。

**未排除：** 应用里其他会碰 `.git` 的路径（例如 diff、历史读取，恢复本身），以及 macOS 上的外部进程（Spotlight、编辑器、Git 集成等）。

## 问题 2：整批拒绝后 Git 面板不自动刷新

**现象：** 中样本上整批拒绝完成后，Git 面板的「仓库未提交改动」2 分钟多一直显示 Run 写入后的状态：有 R CODING_STANDARDS-renamed.md、U agent-new.txt，缺 user-notes.txt。这期间有一次窗口聚焦。点改动区「刷新 Git」约 10 秒后才显示正确的状态。中样本上一次 Git 状态读取约 10 秒。

**证据：** `ax/c1-5-*`、`ax/c1-6-*`、`ax/c1-7-*`、`shots/c1-2-git-panel-stale-after-reject.png`。

**已排除：** 恢复本身没有问题。磁盘内容、HEAD、refs 都正确；手动刷新后的两类 diff 与磁盘一致（`expected-diff-sides.txt`、`ax/c1-8-staged-diff-*`、`ax/c1-9-worktree-diff-*`）。

## 完成条件

- [ ] 每项都查清原因，并留下证据（复现步骤、日志或测试）。
- [ ] 如果是 durio 的问题：给出修复方案，或另开修复票并链到这里。
- [ ] 如果不是 durio 的问题：记录下写入者或原因，以及判断依据。

## Scope and verification

只诊断，不在本票里改产品行为；修复另开票或经分诊后再定。诊断用的隔离实验按 [docs/agents/environment.md](../../../docs/agents/environment.md)，检查与证据按 [docs/agents/testing.md](../../../docs/agents/testing.md)。P2「既有项目改动保护」行维持「通过」，备注「index 字节存疑，见票 124」。

## Comments

- 2026-11-27：2026-11-27 用户在提问框中选择推荐项「两项一起开一张诊断票 124」，据此新建。面板刷新一项超出票 121 验收条目，用户批准额外查。未认领；未推送、未写 GitHub。
