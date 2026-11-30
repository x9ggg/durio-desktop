# 124：既有项目恢复后 index 写入者与 Git 面板刷新

ID: 124
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 诊断完成，问题 1 确认非 durio，问题 2 转修复票 140）
Assignee: none
Blocked by: none
Parent: 114
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-27 本地新建；2026-11-30 诊断完成并本地 closed／completed，问题 2 与防御纵深转修复票 140；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（诊断完成关闭，问题 2 转修复票 140）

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

- [x] 每项都查清原因，并留下证据（复现步骤、日志或测试）。
- [x] 如果是 durio 的问题：给出修复方案，或另开修复票并链到这里（已转修复票 [140：恢复改动后 Git 面板自动刷新与文件监听负载修复](140-git-panel-refresh-and-watch-load-after-restore.md)）。
- [x] 如果不是 durio 的问题：记录下写入者或原因，以及判断依据（问题 1 确认为外部验收脚本执行 porcelain `git diff` 刷新 stat 缓存所致，见下方 2026-11-30 诊断评论）。

## Scope and verification

只诊断，不在本票里改产品行为；修复另开票或经分诊后再定。诊断用的隔离实验按 [docs/agents/environment.md](../../../docs/agents/environment.md)，检查与证据按 [docs/agents/testing.md](../../../docs/agents/testing.md)。P2「既有项目改动保护」行维持「通过」，备注「index 字节存疑，见票 124」。

## Comments

- 2026-11-27：2026-11-27 用户在提问框中选择推荐项「两项一起开一张诊断票 124」，据此新建。面板刷新一项超出票 121 验收条目，用户批准额外查。未认领；未推送、未写 GitHub。
- 2026-11-30，只读根因诊断（基于 `main` `09e824e4a` 与 `114b` 原始证据，完整记录见 `/Users/nineofour/.gemini/antigravity-cli/brain/d02915f8-3f56-4f5a-a3d5-40c63e672320/scratch/ticket-124-diagnosis.md`）：
  - **问题 1（不是 Durio 缺陷，外部探针／Apple Git 行为）：** 核对 Durio 全部碰 `.git`／`git2`／`git` CLI 的路径与随包 `libgit2-sys-0.18.8+1.9.7` C 源码（`git_index_write()` 全库仅 5 处，`git_diff_index_to_workdir` 严格要求 `GIT_DIFF_UPDATE_INDEX`），且 C-1 的 `core.db` 中 `git_panel_operation` 为 0 行，Durio 物理上无法写 `.git/index`。独立 `/tmp` 复现证实：`git version 2.54.0 (Apple Git-157)` 下，`GIT_OPTIONAL_LOCKS=0 git diff` 与 `git --no-optional-locks diff` 遇到原子恢复后新 inode／ctime 的干净跟踪文件（`CODING_STANDARDS.md`）**仍会刷新并原子重写 `.git/index`**（`GIT_OPTIONAL_LOCKS=0 git status --porcelain` 与 plumbing `git diff-files -p` 不会）。回溯 `114b` 证据：`c1` 中 `state-before` 至 `state-after-reject` 的 `.git/index` SHA 与 inode（`277867456`）完全一致，是 `state.sh` 哈希后执行的 `git diff` 触发重写；`c1b` 是在 `1795721981.661` 后验收侧执行 `git diff`／`state.sh` 于 `1795721983` 触发重写，此后对 `AGENTS.md` 重跑未变属假阴性（`CODING_STANDARDS.md` 已被刷新，`AGENTS.md` 仍为工作树脏文件）。建议：验收脚本改用 plumbing `git diff-files -p`，更正 `apps/desktop/src-tauri/src/run_manager/tests/existing_project.rs:25` 注释，并在 `apps/desktop/src-tauri/src/git_read/branches.rs:185` 显式补 `.update_index(false)` 作为防御。
  - **问题 2（确认是 Durio 缺陷，三项叠加）：** ① `apps/desktop/src/ReviewPanel.tsx:121-130` 的 `performRestore` 恢复后只调 `refresh()`，未调用 `control.git.reread()`，且 `restore.rs` 不发 UI 事件，完全依赖 `EVENT_FILE_WATCH`；② `ReviewPanel.tsx:67`（`useReviews`）与 `VerificationPanel.tsx:51`（`useVerification`）未对 `EVENT_FILE_WATCH` 防抖／合流，多文件原子恢复引发并发 `review_batches`（持全局 `Mutex<CoreStore>` 比对 106,926 行 `checkpoint_entry`）与 `verification_view`（即便 `checks` 与 `confirmations` 均为空也无条件对 44,898 文件／2.164 GB 跑 `manifest(root)` SHA-256），造成锁与磁盘 I/O 风暴；③ `apps/desktop/src/gitTreeView.ts:156-183` 在 `s.flight` 阻塞期间每次收到后续事件都改写 `s.revision`，导致第 179 行 `if (s.revision === work.revision)` 将同一 Workspace 已完成的读取静默丢弃。
  - **最小四步修复方案（待分诊与批准修复票后实施）：** ① `App.tsx` 向 `ReviewPanel` 传入 `rereadGit`，`performRestore` 含 `restored`／`unknown` 时触发 `rereadGit()`；② `gitTreeView.ts` 拆分仅在切 Workspace／detach 时递增的 `session` 与请求状态，不再丢弃同 Workspace 在途读取结果；③ `useReviews` 与 `useVerification` 增加 75ms 防抖＋单飞合流；④ `verification.rs:449` 在 `checks` 与 `confirmations` 均为空时跳过 `manifest(root)`，`review.rs:338-395` 读出 SQLite 数据后先释放 `Mutex<CoreStore>` 再做内存 BTreeMap diff，并在 `git_read/branches.rs:185` 补 `.update_index(false)`。
  - 本次仅记录诊断结论，未改产品代码；保持 `State: open`、`Status: needs-triage`，等待用户分诊与批准。未推送、未写 GitHub。
- 2026-11-30，关闭诊断票并转修复票：用户回复「全按推荐推进」批准上述诊断与修复方案。问题 1 已确认非 durio 缺陷，问题 2（四步修复）及问题 1 防御纵深已建并转入修复票 [140：恢复改动后 Git 面板自动刷新与文件监听负载修复](140-git-panel-refresh-and-watch-load-after-restore.md)。本票三项完成条件全部满足，本地置为 `State: closed`、`Resolution: completed`。未推送、未写 GitHub。
