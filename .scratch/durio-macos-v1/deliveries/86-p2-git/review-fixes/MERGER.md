# 评审修复 fresh merger

## 结论

`fix/86-review-fixes`（`e389755560afac61b390202084320ba1f19d8c18`）已正常快进并入 `int/p2-git-86`。在 INT 经 heavy.sh 跑完整 `pnpm check`，exit 0。七条需修复项（S-H1..H4、P-1、P-2、P-4）各有对应提交和证据。四条行为变化（S-H3、S-H4、P-1、P-4）各有有效 RED；P-2 只加测试，拒绝部分首跑即通过，如实记为回归证据。两处改动的既有断言都由规格驱动，并写了自主裁定。变异的每个 K 都有 receipt 和 compare；s04 超时未判定，如实记录。审计发现两处记账瑕疵（见审计五），不影响结论，原件不改。子票 State 不变，票 86 只追加 Comments。

## 集成身份

- 起始 INT `88559eb7a10565ad21b4256ddc685ac0ff276e73`，干净，派发后没有前进。
- 来源 `fix/86-review-fixes`／`e38975556`，起点就是 `88559eb7a`，共 10 个提交：9 个产品／测试提交 `ccdf9a807`…`2c9986300`，加 1 个只改文档的提交 `e38975556`。
- `git merge --ff-only` 正常快进，INT HEAD `e38975556`，tree `1700c288733b71d1ff9afb6b51c7cc11cdf860b1`。之后只追加本次记账提交。

## 检查

- 9 个产品／测试提交都走正常完整 hook，结果 PASS，提交 tree 等于 hook 前冻结的暂存 tree（`EVIDENCE/commit-*.log`、`staged-tree-*.txt`）。S-H1 前两次 hook 失败，原件保留：一次是 Clippy `large_enum_variant`（已修）；一次是 94 的历史偶发用例 `history_pages_show_real_commit_metadata…` 报 `could not parse HEAD`，不改代码重试后通过。
- 文档提交 `e38975556` 没有 stagedTree 绑定，INT tree 也和最后一次 hook 验证的 tree 不同，所以不按哈希复用，在 INT 重跑。跑前磁盘可用约 93.9 GiB（不少于 4 GiB）。命令 `scripts/agent-checks/heavy.sh pnpm check`，**exit 0**：
  - 协议、格式、文档、类型与 Clippy 都通过。
  - Rust 合计 1258 passed／0 failed／26 个既有 ignored；desktop 541、Gateway 48、fixtures 145，全部通过。
  - 日志：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/merger/int-pnpm-check.log`，sha256 `77c9d77218c08bcf89f6feb7cce144f67e1f9e3f22da1b2b9d79eebb7799a120`。日志首尾都记了 HEAD `e38975556` 和 tree `1700c2887`。
- **已知偶发这次没有出现**：`git_read::history_tests::history_pages_show_real_commit_metadata_without_duplicates_and_reject_changed_head ... ok`，一次通过，没有重跑。
- 记账文档在检查结束后才写。提交前在最终树上单独跑了 `pnpm format:check` 和 `pnpm docs:check`（见提交说明）。

## 审计一：每条修复对应提交与证据

| 条目 | 提交 | 证据（`EVIDENCE/` = `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`） | 类别 |
| --- | --- | --- | --- |
| S-H1 | `ccdf9a807` | `sh1-ts`、`sh1-rust-2`；用既有用例钉住行为，另加 movedFiles 断言 | 结构收敛，可见行为不变 |
| S-H2 | `5baf8ad69` | `sh2-rust`；用既有提交冲突与子目录继续门控用例钉住行为 | 结构收敛 |
| S-H3 | `87c0e9654` | `red-sh3-host`、`red-sh3-view` → `green-sh3-host-2`、`green-sh3-view` | 行为变化 |
| S-H4 | `3bc06f538` | `red-sh4` → `green-sh4` | 可见文案变化 |
| P-1 | `61ab8bcd3` | `red-p1-host-2`、`red-p1-view` → `green-p1-host`、`green-p1-view` | 行为变化 |
| P-2 | `7b5e067ee` | `p2-e2e`（首跑失败在测试自身的收束前提）→ `p2-e2e-2` | 只加测试 |
| P-4 | `c570fbd9f` | `red-p4` → `green-p4` | 行为变化 |
| 度量收尾 | `5265fcd65` | `crapper-3`、`changed-functions-3.json`、`dryer-2` | 只调结构 |
| 变异补测 | `2c9986300` | `mutation-summary.json`、`mutation-tests-rust` | 只加测试 |

## 审计二：RED 有效性

逐份回读了 receipt：`plan.phase` 都是 `red`，`snapshotError` 为空，输入前后哈希相同。

- `red-sh3-host`：TEST_FAILED，`branch_rows_say_why_they_cannot_be_chosen_with_the_same_rule_the_switch_precheck_uses` 在 `branch_tests.rs:115` 断言失败。
- `red-sh3-view`：TEST_FAILED，`a row the host cannot switch to is disabled…` 报 AssertionError（disabled 为 false）。
- `red-sh4`：TEST_FAILED，三例都是文案 deepEqual 失败：文件树状态头、操作记录、时间线 Git 效果。
- `red-p1-host-2`：TEST_FAILED，有两例失败。一例是新用例 `a_subdirectory_workspace_points_every_panel_write_to_the_repository_root`（`tests.rs:1401`）。另一例是 99 的子目录继续用例，失败在新末段 `expect("the subdirectory cannot run git …")`。
- `red-p1-view`：TEST_FAILED，三例 AssertionError，分别是「改动」页签头、CommitBox 原因和文件动作。
- `red-p4`：TEST_FAILED，失败信息 `every refused commit is recorded: []`。
- `red-p1-host` 是 COMPILE_ERROR（结构体字面量缺新字段），**不计入**，原件保留；计入的是 `red-p1-host-2`。
- 对应的 GREEN 都是 PASS，输入前后稳定。

## 审计三：改动的既有断言

- **P-1：99 的子目录继续用例末段**（`git_panel/tests/resolution.rs` 的 `continuing_is_unavailable_until_every_conflict_in_the_repository_is_resolved`）。原来的期望是全部冲突解决后，子目录里 `unavailable == None`。现在的期望是：子目录里不可用的原因不含「未解决」、含「打开仓库根」；打开仓库根后，同一操作的 `continue_unavailable == None`。原来「全仓库冲突全部解决后可以继续」这一点仍然被断言，只是改在仓库根上断言；子目录额外要求引导打开仓库根。依据是票 22「Git 识别」、规格 86 US2／§1，以及 96 的同类做法。自主裁定写在票 93 的 Comments。判定：由规格驱动，没有降低测试。
- **P-4：`records().is_empty()`**（`commit_tests.rs` 的 `a_missing_author_identity_is_refused_with_guidance_before_dispatch`）。现在断言三次拒绝各有一条 `NotStarted` 记录，记录里带缺失项和设置指引，而且都是 Commit 动作。「派发前拒绝、index 不变」的既有断言保留。依据是票 41 Q9 场景 6 的原文：缺作者身份「记录为失败」，41 优先于 86 §3。自主裁定写在票 96 的 Comments。判定：由规格驱动，断言比原来更强。
- 其余对既有期望的改动：`gitTreeView.test.ts`、`gitOperationLogView.test.ts`、`runView.test.ts` 只是把游离 HEAD 文案改成 41 Q2 的写法，就是 S-H4 的 RED（裁定写在票 88）。`branches.rs` 的远端跟踪用例在原来的 `TrackBranch` 之前多加了一段被 git 拒绝、列出阻塞文件的断言，属于补强。`resolution.rs` 里继续／中止加了 `moved_files` 断言，revert 继续加了「Agent 写入时继续可用」（99 A5），都是补强。没有删除或放宽断言。

## 审计四：CRAP、dryer 与变异

- `changed-functions-3.json`：44 个变更函数，`atOrAboveTen` 和 `metricRowsMissing` 都是空的，最高 9.0。`dryer-2.txt` 里没有涉及变更代码的 ≥0.8 候选。
- 变异：用脚本逐行核对了 `mutation-summary.json`，**108 个 K 全部成立**（Rust 43、TS 65）。每一行都有 receipt，`plan.phase` 是 `mutant`，verdict 是 `TEST_FAILED`；compare 的 verdict 是 `KILLED`；compare 里记的 mutant 和 baseline receipt 的 sha256 与磁盘上的一致；`actualChanges` 正好是被变异的那一个文件。三个 baseline 都是 PASS：
  - TS `1794959313675018000`，承担 65 行，112 项输入，与 HEAD 逐字相同。
  - Rust 第一轮 `1794960216008365000`，承担 40 行，245 项输入。与 HEAD 相比只有 3 个测试文件不同，它们后来由 `2c9986300` 补强；产品源码与 HEAD 逐字相同。
  - Rust 第三轮 `1794963031704637000`，承担 m03、m06、m13 三行，245 项输入，与 HEAD 逐字相同。
- 2 个等价存活：`gitBranchView.ts:16`、`restoreGitView.ts:7` 的 `?? ''` 改成 `|| ''`。操作数类型是 `string | null`，两种写法结果相同，判等价，与 99 的同类先例一致。
- **s04 未判定**：`start` 里的 `supervisor.input(..., true)` 改成 false 后，标准输入不关闭，10 个提交用例一直挂起，直到 300 秒时限，receipt 的结果是 TIMEOUT。它不是等价变异，但证据工具不把超时算作 KILLED，摘要里记为 INVALID。这个站点是基线已有的代码，从 `dispatch` 移到了 `start`。如实记为未判定，既不计作 K，也不计作等价。

## 审计五：发现的瑕疵（不影响结论）

1. `mutation-summary.json` 里 Rust 第一轮 40 行的 `receipt`／`compare` 路径写的是 `mutation-rust-runs/…`，原件实际在 `mutation-rust-runs-round1/…`（目录事后改过名）。审计时按改名后的目录逐个找到并核对通过，原件不改。
2. Rust 第一轮的 40 个 K 是在补测之前的测试字节上得到的。补测提交只追加断言、没有删除任何断言，所以这些 K 在最终测试下仍然成立；第三轮只重跑了受补测影响的 3 个变异点。

## 场景

- 6：缺身份的拒绝现在会留下失败记录，与 41 Q9 一致。
- 7：分支行的可用性由宿主给出。
- 8：补上了接缝 ② 的端到端用例。
- 11：子目录 Workspace 的标记、继续、中止改为引导打开仓库根。

SCENARIOS 里这四个场景已补上证据路径，结论仍是自动通过。场景定义和 p2.md 的「结果」表没有改。

## 原件保全与回收

- 来源树里需要保留的 ignored 内容是 `.metrics/`、`apps/desktop/src-tauri/gen/` 和 profraw，共 777 份文件，约 15 MiB，没有符号链接。已复制到 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/merger/ignored-originals/`；逐文件 sha256 写在 `merger/ignored-originals.sha256`，对来源和副本各回验一遍，都是 0 处不一致。
- `target/`、`node_modules/`、`apps/desktop/sidecars/` 属于构建缓存或依赖，不作原件保留。
- 来源树 tracked 与 untracked 都为空，HEAD `e38975556` 已包含在 INT 中，没有锁定。用正常的 `git worktree remove` 删除，没有加 force；分支 `fix/86-review-fixes` 保留。

## 边界

本次没有新增产品裁定。没有运行原生 UI、真实模型／Provider、默认应用数据区，也没有用真实凭证、Keychain 或 TCC。没有推送、写 main、写 GitHub 或开 PR。FINDINGS 里「不修」一节的条目原样转给用户。
