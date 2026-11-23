# 106：index 被原地写坏时，Git 读取失败的原因文字如实

ID: 106
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-23 用户接受）
Assignee: none
Blocked by: none
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-23 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-23（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其范围、领域契约、测试接缝与授权边界；编号为本地编号。本票是 P2 Git 原生界面验收后的跟进票，不影响 87–100 的接受与 P2「Git 操作面」行的结果。

处理顺序：第 6／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 把 `.git/index` 原地覆写成无效内容后，界面显示「Git 读取失败：failed to read index: '…/.git/index' no longer exists; class=Index (10)」，文件其实存在（17 字节）；外部 git 报的是 `index file smaller than expected`。用原子替换写坏时原因是准确的（`invalid data in index - incorrect header signature`）。旧状态确实没有显示，问题只在原因文字。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part1 场景 3（`ax/s3-03…`、`ax/s3-07…`、`shots/s3-03-crop.png`）。

## Acceptance criteria

- [x] index 文件存在但内容无效时，原因文字不说文件不存在。（自动化覆盖，仅头部状态读取路径；2026-11-20 原生验收通过）
- [x] 读取失败时不显示旧状态这一点不回退（票 41 Q9 场景 3）。（自动化覆盖；2026-11-20 原生验收通过）

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：实现分支 `impl/106`，HEAD `cfd5f11a9`（修复 `c43d016cd`）。`git_read.rs` 的 `read_tree` 把已打开仓库读取中的错误交给 `index_error`：仅当 libgit2 以 `class=Index` 报「no longer exists」且 index 文件实际存在时，改写为「index 文件内容无效：'<路径>' 只有 <N> 字节，短于 Git index 的最小长度」；更长的无效 index 保留 libgit2 原因（如 `incorrect header signature`），读取失败仍为 `GitTreeStatus::Failed`、不带旧状态。证据 `.scratch/checks/106/`：RED `red/`（17 字节原地覆写复现原生验收报文，TEST_FAILED）、GREEN `green/`、`green2/`、并入集成分支尖端后的 `green-merged/`；变异 `class-ne` 与 `and-or` 均 KILLED（`mutant-and-or-report.json` 为预期诊断写错的 INVALID 比较，以 `mutant-and-or-report2.json` 为准）。
- 2026-11-18：实现者备注。①只修了头部状态读取路径（`git_read.rs` 的 `tree_status`）；diff、面板、冲突读取各自调用 `repo.index()`，遇短 index 仍会报「no longer exists」，未扩，待用户裁定。②原因文字用中文，带 index 路径与字节数。③原生界面未复验。
- 2026-11-18：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `edae87600`，无冲突，合并树与 `cfd5f11a9` 相同）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1264 通过／0 失败／26 ignored，Node 737 通过／0 失败（desktop 544、gateway 48、fixtures 145）；日志 `.scratch/checks/106/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。S2 `7c09a5c87`：`index_error` 只在 index 文件实际短于 Git index 最小长度（12 字节头＋20 字节校验和）时改写原因，不再看 libgit2 报错文本；正常长度但打不开的 index 保留原因。RED `s2-red`（137 字节不可读 index 被报为过短）→ GREEN `s2-green`（含 31／32 字节边界与原 106 用例）；新增 2 条 Rust 用例，合入总数由 1267 变为 1269。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。A 段结果：条目 1 通过（17 字节原地写入，显示「index 文件内容无效：…只有 17 字节，短于 Git index 的最小长度」）；条目 2 通过。抽查：638 字节 index 设为 chmod 000 时原因没有说「太短」，符合 S2，但仍显示「no longer exists」，文件实际存在、只是不可读，记为新观察。State 不变；未推送、未写 GitHub。
- 2026-11-23 用户裁定（用户回复「106 那条也并进 111 的验收」）：实现者备注①（diff、面板、冲突读取遇到过短的 index 仍报「no longer exists」）不在本票内做，并入[票 111](111-unreadable-index-reason-text.md) 的验收。本票的接受不变。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
