# 99 fresh merger：标记已解决、继续与中止

## 结论

99 已并入 `int/p2-git-86` 并**技术关闭**（State closed，Resolution `completed（技术关闭，待用户接受）`）。八条验收逐条有保存的自动证据；RED 齐全，但继续／中止两组 RED 有一处过程偏差，如实记为偏差（见下文 R1）；GREEN、CRAP、dryer 已核对；74 个 K 都有 receipt 和 KILLED compare，4 个等价存活的理由成立；并入后在 INT 跑的完整检查通过。两项已披露限制不违反 99 或 100 的验收、规格明文。场景 8、11 自动通过，至此 15 个场景都有自动通过的结论。

## 集成身份

- 起始 INT `a05b065ab82257b4714cb5aed170a48431a46797`（tree `03be0270a`），干净；派发后没有前进。
- 来源 `ticket/99-resolve-continue-and-abort`／`4c36d99399b4de71708d7806b617fe8188734910`。产品提交 `99c8ccc21`（tree `177ec7239`）走正常完整 hook；合入 INT `a05b065ab` 的合并提交 `01caa266b`（tree `1cff61860`）也走正常完整 hook，exit 0（`EVIDENCE/merge-commit-1.log`）。之后的 `4c36d9939` 只加交付文档和票据 Comments。
- INT 是来源的祖先，`git merge --ff-only` 正常快进到 `4c36d9939`，tree `896577fe3a7b559e2633e0d777b29dcfb0d667ef`。之后只追加记账提交。

## 检查

INT tree `896577fe3` 与 hook 验证过的合并树 `1cff61860` 不同（多了交付文档与票据 Comments，`docs:check` 会检查它们），所以不按哈希复用，在 INT 经 heavy.sh 跑完整 `pnpm check`：**exit 0（Rust 1255／0／26 既有 ignored，desktop 537、Gateway 48、fixtures 145；协议、格式、文档、类型与 Clippy 通过）**。日志 `EVIDENCE/merger/int-pnpm-check.log`（sha256 `70c7c50c910972f641b9e99e470cb514f52798eb7dcfc3b3075ed7f9013831d4`），首尾记有 HEAD `4c36d9939` 与 tree `896577fe3`。检查开跑后 merger 才写记账文档；格式与文档检查在开跑后几秒内完成，早于这些改动，产品源码与测试输入都与 HEAD 一致。提交记账后又在最终 HEAD 上单独跑了 `pnpm format:check` 和 `pnpm docs:check`（见提交说明）。

## 审计一：RED 有效性

逐份回读 receipt（`EVIDENCE/red-*`）：

- 全部 9 份计入的 RED 都是 `TEST_FAILED`，输入前后哈希相同、`snapshotError` 为空，失败来自预期断言或预期的「尚未实现」错误，没有编译失败、超时或零命中。
- **按测试先行写出的**：red-mark（宿主桩返回「尚未实现」）、red-merge-empty、red-view（6 例）、red-commit-view-2、red-log-names。ACTIONS 时间线写明先写测试和桩，再实现。
- **R1 偏差：继续／中止**。ACTIONS 自述「继续／中止的实现与其测试在同一轮写成」，测试没有先于实现写出。RED 是事后取得的：把实现原样存为 `git_panel.impl.rs`，临时换入只去掉被测行为的源再跑。逐项核对：
  - receipt 里 `git_panel.rs` 的输入哈希：red-continue-abort 与 red-continue-gate 为 `872e63fa…`，等于 `git_panel.red-a.rs`；red-abort-ownership 为 `40224250…`，等于 `git_panel.red-b.rs`。换入确实发生在运行时。
  - `diff impl red-a` 只有三处：可用性两项改为 `None`，`Continue | Abort` 派发返回「尚未实现」。这和 red-mark 的桩写法一样，等于还原了测试先行时本该有的状态。`diff impl red-b` 只删去一行：`Abort` 不再参与归属门控。
  - 失败原因：red-continue-abort 的 5 例分别失败于「two conflicts are unresolved」「an Agent write blocks aborting」，以及派发返回「尚未实现」，都是预期断言。第 6 例（归属）在 red-a 下是闸门超时，用例自己报「a timeout is not behavioral RED」，实现者没有计入，另用 red-b 取得断言失败「an Agent write or a restore must wait while the abort runs」。
  - 换回后与 `git_panel.impl.rs` 字节一致：green-host-5 的 `git_panel.rs` 哈希 `b58bc948…` 与 `mutation-summary.json` 记的变异时源码相同，产品提交即此版本。
- **判定**：testing.md 对 RED 的要求是保存下来、指定用例确实失败、命中预期行为，并排除编译失败、超时、零命中和运行中源码变化。这 3 份都满足。「最初未保存的失败不能靠后来变异追认」针对的是用变异 compare 冒充当初没保存的 RED；这里是单独计划、`phase: red` 的运行，被测源码状态由输入哈希固定，不是变异追认。没有满足的是原始请求里「先写失败的测试，再做最小实现」这一**顺序**。前序票没有同类先例可循：97 A3 是只补测试、没有 RED 的情况，处理方式是如实记录、不冒称 RED。参照这一做法，本票如实记为过程偏差，不改写成测试先行。这 3 份 RED 证明了测试会因预期原因失败，关票条件里的「RED 齐全」按证据成立。偏差写进了票 99 的 Comments 和 Delivery record，交用户接受时裁定。
- 不计入的失败都已保留：red-commit-view（TypeError）、green-host／green-host-2（子目录 Seatbelt）、coverage-rust-2（无关的 94 用例 `object not found`，原样重跑 coverage-rust-3 通过）。为杀变异补的断言没有另取 RED，属于变异补测，与先例一致。

## 审计二：变异

- 逐行回读 `mutation-summary.json` 的 80 行：74 行 KILLED，每行 receipt 存在，`plan.phase` 为 `mutant`，verdict 为 `TEST_FAILED`；同目录 `comparison-result.json` 的 verdict 是 `KILLED`，其中 mutant 文件及其 sha256、baseline 的 sha256 都与磁盘上的一致（脚本逐行核对，0 处不符）。三个 baseline 都是 `PASS`：TS 两个（`1794950102288682000-15653` 承担 50 行，`1794951732479027000-75220` 承担第二轮 4 行，各 110 项输入），Rust 一个（`1794950125835900000-16436`，20 行，238 项输入）。
- 2 个 INVALID（`a || b ?? c` 不加括号在 TS 里是语法错误）不计入，成立。
- 4 个等价：
  - t39／t40：把 `?? ''` 改成 `|| ''`。`continueUnavailable`／`abortUnavailable` 的协议类型是 `string | null`，两种写法只在值为 `''` 时可能不同，而那时结果都是 `''`。等价成立。
  - s10／s11：cherry-pick 与 revert 的子命令互换。`sequencer-equivalence.log` 在本机 git 2.54.0（Apple Git-157）上实测了四种交叉组合：cherry-pick 进行中执行 `revert --abort`／`--continue`，以及 revert 进行中执行 `cherry-pick --abort`／`--continue`。四种都是 exit 0，中止回到原 HEAD，继续得到原操作的提交（「pick me」／「Revert "pick me"」）。git 的这两条命令共用 sequencer 状态，互换后行为相同，等价成立。限定条件是：这依赖 git 的 sequencer 实现，换 git 版本时应重验。
- 变异时 6 个源文件的哈希与产品提交逐字相同（实现者记录；`git_panel.rs` 已由上文 green-host-5 哈希交叉核对）。

## 审计三：已披露限制

- **继续产生的提交不带面板排除**。`git_panel/log.rs::panel_commit` 只把成功的面板 Commit 结束时的 HEAD 排除在 durio 标记之外。继续（rebase／cherry-pick／revert）产生的提交如果恰好发生在某个 Run 的 ToolCall 期间，会被该 ToolCall 的「新提交」效果标上 durio 标记；在 Run 之外不被观察，因而不会带标记。判定：
  - 99 的八条验收与 Scope 都不涉及提交历史标记，不违反 99。
  - 100 验收第二条「用户在面板或终端做的提交不带标记」：100 的 A2 已把它解释为「排除 durio 能确认是用户所做的 SHA」。Run 期间终端或外部程序的提交照样带标记并显示「归属不确定」，这一点经 100 merger 接受。继续的情形与之同类：`store/git_effects.rs::user_overlap` 把同一 Workspace 的**任何**面板操作计入交叠，所以这些提交所在的 Git 效果会标「归属不确定」，durio 不会把它们算到 Agent 头上（规格 86 用户故事 62、票 41 Q8「只表述发生在该 ToolCall 期间」）。不违反 100 已验收的行为和规格 86 明文，列为已披露限制。
  - 要补的话，rebase 继续可能产生多个提交，结果只记下最终 HEAD，精确排除需要新的记录；是否要做留给用户接受时决定。
- **子目录 Workspace 需打开仓库根**。面板命令在 Seatbelt 下读不到上级仓库元数据，这和 96 的已知边界一致：96 在子目录 Workspace 的范围外内容／冲突在派发前拒绝，并指引打开仓库根；96 的 red-outside 也是子目录派发后 git exit 128。93 没有子目录面板写操作的用例。99 沿用这一边界，继续的全仓库门控（95 边界）在子目录照样生效，并有真实用例。差别在于：99 在子目录执行标记／中止时，界面显示 git 的原始失败，不像 96 那样主动给出「打开仓库根」的提示。验收只要求「继续不可用并说明原因」，已满足，因此不构成缺口；作为可选改进留给最终评审。

## 审计四：A7 对票 100 操作名称的改动

`gitOperationLogView.ts` 把 12 分支的 switch 改成按 kind 的类型化表 `ACTION_TEXT`，新增三种名称。`gitOperationLogView.test.ts` 只在 `every panel operation is named with its target` 里**追加**三行期望，原有 8 种名称的期望一字未改，没有放宽。本次 INT 完整 `pnpm check` 中，100 的视图用例与三个宿主 `run_manager::tests::git_log::*` 用例都通过：视图 `every panel operation is named with its target` ✔，`git_log::run_commits_carry_durio_marks_back_to_their_tool_calls_and_the_log_merges_panel_operations`、`a_panel_commit_during_a_tool_call_makes_its_git_effects_uncertain_and_leaves_the_commit_unmarked`、`a_panel_operation_whose_result_was_never_recorded_keeps_later_git_effects_uncertain` 均 ok；99 的 8 个 `git_panel::tests::resolution::*` 也全部 ok。实现里的 `as (action: GitPanelAction) => string` 是表查找必需的收窄写法，类型检查仍强制每种 kind 都有条目；可作为可选评审意见。

## 场景

- 8：自动通过。97 证明切换被拒并说明原因；99 证明 Agent 持有写入归属、停止未决两种原因下「中止」不可用并说明，执行期间持有写入归属（真实 reference-transaction 闸门），且不自动建检查点。
- 11：自动通过。89 提供块级动作和残留标记查询；99 提供标记前的残留标记警告（需确认）、rebase／cherry-pick／revert 继续（继续后再冲突时如实回到冲突呈现）、merge 经 CommitBox 完成，以及中止后 HEAD、index、工作文件逐项回到开始前。
- 场景定义与 p2.md「结果」表未改。

## 原件保全与回收

来源树需要保留的 ignored 内容是 `.metrics/`、`apps/desktop/src-tauri/gen/` 和 667 份 profraw，共 673 份文件，约 13 MiB，没有符号链接。它们已复制到 `/Users/nineofour/Durio-artifacts/p2-git-86/99/merger/ignored-originals/`，逐文件 sha256 写在 `merger/ignored-originals.sha256`，回验 0 处不一致。`target/`、`node_modules/` 和 `apps/desktop/sidecars/` 属于构建缓存或依赖，不作原件保留；LCOV 与覆盖率原件本来就在 `EVIDENCE/coverage-*`。

来源树 tracked 与 untracked 都为空，HEAD `4c36d9939` 已包含在 INT 中，没有锁定，lsof 也没发现占用。用正常的 `git worktree remove` 删除，没有加 force，随后 `git worktree prune`；分支 `ticket/99-resolve-continue-and-abort` 保留在 `4c36d9939`。可用空间从 `105263906816` bytes 增至 `112948666368` bytes。

## 边界

本次没有新增产品裁定，只做了上述四项审计并记录 R1 偏差。没有运行原生 UI、真实模型／Provider、默认应用数据或真实凭证／Keychain／TCC；没有推送、合并 main、写 GitHub 或开 PR。父票 86 只追加了 Comments。
