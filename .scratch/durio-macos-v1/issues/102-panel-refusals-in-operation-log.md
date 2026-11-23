# 102：被拒或未启动的面板 Git 操作在「操作记录」里的去留一致

ID: 102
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

处理顺序：第 2／9。协调者推荐的处理顺序，用户 2026-11-18 回复「9 条都开票，按你推荐排优先级」批准。编号即顺序。

**现象：** 面板操作在派发前被拒时，进不进「操作记录」不一致。提交失败、缺作者身份的「未启动」各成一条；项目工具链未登记的「未启动」（`workspace_execution.rs` 的「项目工具链未登记或与登记不一致，未启动」）、分支名非法或已存在的拒绝不留记录。

**来源：** [P2 Git 原生验收记录](../deliveries/86-p2-git/native-20261118/README.md)的观察；证据在 `/Users/nineofour/Durio-artifacts/p2-git-86/native-20261118/`：part1 场景 11.3（`ax/s11-14-ui-after-confirm.tsv`）；part2 补点 B（`ax/b-03-after-stage.tsv`、`ax/s7a-03-invalid-name.tsv`、`ax/s7a-06-existing-name.tsv`）与 6a／6b／6c 的对照。

## Acceptance criteria

- [x] 工具链未登记或不一致、隔离自检未通过时发起的面板写操作，在「操作记录」里留一条「未启动」及原因，git 不运行，仓库不变。（自动化覆盖；2026-11-20 原生验收：工具链未登记通过，隔离自检未通过的子情形原生不可构造、未验证）
- [x] 缺作者身份的提交继续留「未启动」记录（票 96 的现行为）。（自动化覆盖；2026-11-20 原生验收未验证，属预期：105 已在点击前禁用按钮，正常操作产生不了这条记录）
- [x] 分支名非法或已存在、提交信息为空等输入校验类拒绝不留记录，界面仍显示原因。（自动化覆盖；2026-11-20 原生验收通过）
- [x] 这条规则写进票 100 的 Comments，判定只在宿主一处（CODING_STANDARDS「一个决定只放一处」）。（判定在 `git_panel.rs` 的 `Environment::hand_over`，原写 `recorded_refusal`，2026-11-20 更正见 Comments；规则 2026-11-19 写入票 100 Comments；2026-11-20 原生验收文档核对通过）

## 裁定（2026-11-18）

用户 2026-11-18 回复「待裁定的都按你推荐，不开始实施」，按协调者建议裁定：用户已明确发起、因环境前提没能运行的操作留「未启动」记录：项目工具链未登记或不一致、隔离自检未通过、缺作者身份。纯输入校验类拒绝不留记录：分支名非法或已存在、提交信息为空、目标不存在等。两类都要在界面给出可见原因。

裁定前的问题与选项：票 41 Q8 写「操作记录只含面板发起的操作与 Run 期间的 Git 效果」，没有区分输入校验类拒绝与环境前提类拒绝。协调者建议：用户已经明确发起、因环境前提没能运行的（工具链未登记、隔离自检未过、缺身份）留「未启动」记录；纯输入校验（分支名非法、已存在、空提交信息）不留。

## Scope and verification

按 [docs/agents/testing.md](../../../docs/agents/testing.md)：行为变化先取得有效 RED，再做最小实现；复用既有用例与真实入口夹具。只改本票描述的现象，不顺手调整相邻行为。

## Comments

- 2026-11-18：按用户「9 条都开票」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-18：用户裁定待裁定项按协调者建议。Status 改为 `ready-for-agent`；按用户指示不开始实施。
- 2026-11-19：实现分支 `impl/102`，HEAD `6d449909d`（已含集成分支 `1385a925f`）。修复提交 `2c28b4c8d`（派发前因环境前提被拒的面板操作登记为「未启动」），证据提交 `4ba667680`、`6d449909d`。改动在 `git_panel.rs`（判定 `recorded_refusal`）、`git_panel/tests.rs`、`store/git_panel.rs`、`workspace_execution.rs`。证据：`.scratch/checks/102-red`（TEST_FAILED）→ `102-green`（PASS），`102-module`（PASS），`.scratch/checks/102/baseline` 与 `green-after-merge`（PASS）；变异 `102/compare-m1-isolation-report.json`、`compare-m2-toolchain-report.json` 均 KILLED。规则全文已写入[票 100](100-durio-commit-marks-and-operation-log.md) Comments。
- 2026-11-19 备注：①行为变化：环境不满足时输入校验先生效（如工具链未登记再输非法分支名，显示分支名原因、不留记录）；隔离自检未通过时 Workspace 写入归属与 Git 状态读取失败也会先于它报出；工具链在判定与 prepare 之间被改的极窄竞态以不留记录的 Err 拒绝。协调者已接受。②`dispatch` CRAP 19（CC 19，覆盖 95.8%），留到评审修复阶段处理。③原生界面未验。
- 2026-11-19：merger 以 `--no-ff` 并入 `int/p2-followups-101-107`（合并 `971df9ea1`，无冲突，合并树与 `6d449909d` 只差 103 的票据提交）。经 `scripts/agent-checks/heavy.sh pnpm check` 运行合入检查，exit 0：Rust 1264 通过／0 失败／26 ignored，Node 741 通过／0 失败（desktop 548、gateway 48、fixtures 145）；日志 `.scratch/checks/102/merge/pnpm-check.log`。State 记为已实现，待用户接受；未推送、未写 GitHub。
- 2026-11-19：评审修复并入 `int/p2-followups-101-107`（合并 `b46761e13`，`impl/review-fix` HEAD `ea46d284d`，评审清单 `.scratch/checks/review-fix/review-findings.md`，证据与度量 `.scratch/checks/review-fix/`（汇总 `metrics/README.md`）；合入 `pnpm check` exit 0（Rust 1269／0 失败／26 ignored，Node 748））。T3 `67943453b`：环境前提由一个 `Environment::{Met, Unmet}` 枚举表达，去掉 `unreachable!` 兜底，`hand_over` 一处决定未启动还是交给 supervisor；检查与意图写入顺序不变，52 条 git_panel 用例前后均通过（`t3-pin-before`／`t3-pin-after`），手工变异 `m-env-*` 均 KILLED。`dispatch` CRAP 19 → 9，备注②了结。State 不变；未推送、未写 GitHub。
- 2026-11-20：在集成分支 `38e9bc2b8` 的开发构建上做了原生界面验收（`durio-desktop` sha256 `18e02790…da03b`，证据 `/Users/nineofour/Durio-artifacts/p2-followups-101-107/native-20261120/`，清单 `evidence-sha256.txt` 的 sha256 为 `a3f6abe7…f492df84e`），记录见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)。B 段结果：条目 1 工具链未登记时通过（暂存、创建分支各留「未启动」，index、HEAD、分支不变），隔离自检未通过的子情形原生不可构造、未验证；条目 2 未验证，属预期：105 已在点击前禁用按钮，正常操作产生不了这条记录，抢在刷新前点击也没能让请求到达宿主；条目 3 通过；条目 4 文档核对通过。新观察：最终判「未启动」的写操作也会先拉起执行监督器进程组再回收（git 未运行，记为现状）。State 不变；未推送、未写 GitHub。
- 2026-11-20 更正（文档漂移，原生验收 B 段发现，见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)）：本票 2026-11-19 的 Comment 写判定在 `git_panel.rs::recorded_refusal`。评审修复 T3（`67943453b`）后该函数已不存在；集成分支 `38e9bc2b8` 上判定在 `apps/desktop/src-tauri/src/git_panel.rs` 的 `Environment::hand_over`（约第 457 行）：`Environment::Unmet`（隔离自检未通过、项目工具链未登记或不一致，由 `GitPanel::environment` 依次核对）直接记未启动，`Met` 时经 `identity_refusal`（调用 `git_read::commit_identity`）判缺作者身份。规则与行为不变，旧 Comment 保留原文。未推送、未写 GitHub。

## Acceptance and main integration record（2026-11-23）

用户于 2026-11-23 回复「都按推荐」，批准协调者的推荐：接受本票，并授权本地合入 `main`。`main` 从 `78b5fb917e3a69853e0510477376ecf65f39498b` 以 `git merge --ff-only` 快进到 `int/p2-followups-101-107` 的 `462964546a96ad9e5ecc8af605b93d373b07d375`，无冲突。产品树与通过完整 `pnpm check` 的合并 `b46761e13` 相同，复用该次检查，[合入回读](../deliveries/p2-followups-101-107/main-merge.json)。原生界面验收见 [native-20261120](../deliveries/p2-followups-101-107/native-20261120/README.md)，其中未验证的条目与限制照原样保留。未推送、未写 GitHub。
