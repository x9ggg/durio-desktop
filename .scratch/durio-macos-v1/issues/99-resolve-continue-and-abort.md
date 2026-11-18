# 99：标记已解决、继续与中止

ID: 99
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 89, 95, 96
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 合并冲突处理完后，用户在 durio 内把文件标记为已解决并继续完成这次操作；也可以中止，回到操作开始前。

**Blocked by:** [89](89-editor-conflict-blocks.md)、[95](95-merge-conflict-detection.md)、[96](96-commit.md)。

## Acceptance criteria

- [ ] 「标记为已解决」暂存该文件，对被删除的文件同样适用；文件仍含冲突标记时先警告，由用户确认后才执行（P2 场景 11）。
- [ ] 文件仍待审阅时可以标记，只提示不阻塞。
- [ ] merge 进行中且冲突已全部解决时，CommitBox 预填 git 准备好的合并信息，提交即完成合并。
- [ ] rebase、cherry-pick、revert 提供「继续」：以非交互方式执行并接受 git 准备好的信息；继续后出现新的合并冲突时如实回到冲突呈现。
- [ ] 仍有未解决的合并冲突时「继续」不可用并说明原因。
- [ ] 「中止」需确认，确认框写明工作区与 index 将回到操作开始前、期间的解决结果会丢失；确认后仓库回到开始前的状态（P2 场景 11）。
- [ ] 该 Workspace 有未收束的写入 Run 时「中止」不可用并说明原因；执行期间持有写入归属（P2 场景 8 的中止部分）。中止前不自动建检查点。
- [ ] 继续与中止都留下两段式记录；造成的文件变化按既有的外部修改规则进入编辑器与审阅。

## Scope and verification

不从面板发起 merge、rebase、cherry-pick、revert。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 8、11。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record

- 实现分支：`ticket/99-resolve-continue-and-abort`；产品提交 `99c8ccc21`（tree `177ec7239`，正常完整 hook）；合入 INT `a05b065ab` 的合并提交 `01caa266b`（tree `1cff61860`，正常完整 hook exit 0）；交回文档提交 `4c36d99399b4de71708d7806b617fe8188734910`（tree `896577fe3`）；起点 INT `0c3accb68`。
- `int/p2-git-86` 正常快进到 `4c36d9939`。INT tree 与 hook 验证过的合并树不同（多交付文档与 Comments），不按哈希复用，在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust 1255／0／26 既有 ignored，desktop 537、Gateway 48、fixtures 145；协议、格式、文档、类型与 Clippy 通过）。日志 `/Users/nineofour/Durio-artifacts/p2-git-86/99/merger/int-pnpm-check.log`。
- 证据：[实现交付](../deliveries/86-p2-git/99/README.md)（八条验收逐项绑定；9 份计入的有效 RED 与对应 GREEN；41 个变更函数 CRAP 最高 9.0；dryer 无新增 ≥0.8 重复；变异 74 K／4 等价／2 语法无效不计）；[merger 记录](../deliveries/86-p2-git/99/MERGER.md)；原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/99/`。
- 覆盖 P2 场景 8 的「中止」部分与场景 11 的标记警告、继续、中止部分；与 89、97 的切片合起来，场景 8、11 自动通过。不宣告 P2「Git 操作面」整行通过。
- 过程偏差 R1：继续／中止的测试与实现同一轮写成，RED 由临时换入只去掉被测行为的源事后取得（输入哈希可证，见 Comments 的 merger 审计）。不冒称测试先行。
- 已披露的限制：
  - 子目录 Workspace（仓库根在上级）时，面板标记／继续／中止在 Seatbelt 边界内读不到上级仓库，需打开仓库根执行（与 96 同一边界）；界面显示 git 原始失败，没有主动给出「打开仓库根」提示。继续的全仓库门控照样生效。
  - 继续产生的提交若发生在 Run 的 ToolCall 期间，会带 durio 标记，同时标「归属不确定」；票 100 只排除面板 Commit 的 SHA。
  - cherry-pick／revert 子命令互换的等价判定依赖本机 git 2.54 的共用 sequencer。
  - 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名／TCC。
- 自主裁定 A1–A7 见下方 Comments。
- 评审修复（2026-11-18）：`fix/86-review-fixes` 经 fresh merger 正常快进并入 INT `e389755560afac61b390202084320ba1f19d8c18`（tree `1700c2887`），INT 经 heavy.sh 完整 `pnpm check` exit 0；S-H1 `ccdf9a807`（继续不取写入归属，沿用 A5）；P-1 `61ab8bcd3` 后子目录 Workspace 的标记／继续／中止由宿主判为不可用并引导打开仓库根（上方「界面显示 git 原始失败」限制随之消除），子目录继续用例末段改为打开仓库根后断言可继续；P-2 `7b5e067ee` 补场景 8 经接缝 ② 的用例（首跑拒绝部分即通过，回归证据非 RED）；证据 `/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/`，[实现交付](../deliveries/86-p2-git/review-fixes/README.md)、[集成审计](../deliveries/86-p2-git/review-fixes/MERGER.md)。State 不变。

## Comments

- 2026-11-18 自主裁定（实现者 A1，依据：票 41 Q6 → 86 §3／§8 → 93/95/97 既有做法 → 最小可逆）：
  - A1 一处判定：继续与中止此刻能否执行由宿主 `GitPanel::in_progress` 与派发前检查共用同一组纯函数（`continuation`／`subcommand`）给出原因，界面只呈现（新增只读命令 `git_in_progress` → `GitInProgress`），与 97 BranchPicker `unavailable` 的做法一致。继续按整个 Repository 的未合并条目门控（95 边界：子目录 Workspace 过滤后的空列表不代表已全部解决）；merge 的「继续」不可用并说明「在 CommitBox 提交即完成」。
  - A2 合并信息预填：取 git 写下的 MERGE_MSG，按 git 经编辑器提交时的默认清理去掉 `#` 注释行（`# Conflicts:` 等），只在 merge 进行中提供；用户改动后不再回填。CommitBox 提交仍原样（`--cleanup=verbatim`，票 96）。
  - A3 合并的解决结果与 HEAD 相同（例如全部采用当前侧）时 index 对 HEAD 无差异；合并进行中不再以「没有已暂存的改动」拒绝，提交即完成合并。范围外已暂存／冲突的预检（票 96 A1）不变。
  - A4 残留标记警告：标记暂存的是磁盘版本，所以经既有 `open_file` 只读取磁盘文本，用票 89 的 `conflictView` 识别；文件已删除或不是文本时不警告，直接暂存（删除也随之暂存）。警告后须明确确认，取消不执行。仍待审阅时只在冲突行给提示，不阻塞、不改变审阅状态。
  - A5 中止与切换共用写入归属门控（同一 `ownership`），原因按动作写「暂不能中止」／「暂不能切换分支」；执行期间持有归属直到结果记下。继续不取归属（86 §3 只列切换与中止），但继续与中止结束后都按磁盘核对打开的缓冲（外部修改规则）；未保存门控只在切换前触发（86 §3），中止不另加门控。中止前不建检查点。
  - A6 继续、中止的 git 子命令不接受 `--` 之后的参数（本机 git 2.54 实测 usage 129），这两条命令不追加 `--`；`--continue` 在面板既有的非交互环境（`GIT_EDITOR=/usr/bin/true`）下接受 git 准备好的信息。
  - A7 合入 INT 时票 100 的操作记录名称对三种新动作无分支：补「标记为已解决 <路径>」「继续进行中的 Git 操作」「中止进行中的 Git 操作」，并把名称 switch 改为按 kind 的类型化表（新增动作时类型检查强制补名称）。继续产生的提交是否在提交历史上带 durio 标记属票 100 的范围，未改动。
- 已披露限制：子目录 Workspace（仓库根在上级）时，面板命令在 Seatbelt 边界内无法读取上级仓库（git `unable to get current working directory: Operation not permitted`），与 93／96 的既有边界相同，需改为打开仓库根执行标记、继续与中止；继续的全仓库门控在子目录 Workspace 中照样生效（派发前拒绝）。未做原生界面验收。
- 2026-11-18 merger 审计（关票）：
  - R1（RED 过程偏差）：ACTIONS 自述继续／中止的实现与测试同一轮写成，测试没有先于实现。red-continue-abort、red-continue-gate 的 `git_panel.rs` 输入哈希等于 `git_panel.red-a.rs`（只把可用性置空、派发返回「尚未实现」，与 red-mark 的桩相同），red-abort-ownership 等于 `git_panel.red-b.rs`（只去掉中止的归属门控）；失败均为预期断言，归属用例在 red-a 下的闸门超时未计入；换回后的源码与 green-host-5、变异时源码、产品提交相同。这些 RED 符合 testing.md 对有效 RED 的要求（保存、指定用例、预期原因、非编译／超时／零命中），也不是用变异 compare 追认，因此「RED 齐全」成立。原始请求要求的「先写失败测试」顺序未遵守，如实记为偏差，交用户接受时裁定。
  - 等价存活 4 个成立：`?? ''`→`|| ''` 作用于 `string | null`；cherry-pick／revert 子命令互换经 `sequencer-equivalence.log` 在 git 2.54 实测四种交叉组合结果相同。74 个 K 均有 `phase: mutant`／`TEST_FAILED` receipt 和哈希一致的 KILLED compare。
  - 继续产生的提交在 Run 期间带 durio 标记：不违反 99；对 100 验收第二条，与 100 A2 已接受的「Run 期间终端提交照样带标记并标归属不确定」同类（`user_overlap` 计入任何面板操作），列为已披露限制。
  - 子目录 Workspace 引导打开仓库根：与 96 边界一致；99 没有主动提示仓库根，验收「说明原因」已满足，列为可选改进。
  - A7：票 100 的 `gitOperationLogView.test.ts` 只追加三种名称的期望，原有期望不变；INT 完整 `pnpm check` 中 100 的视图与 `git_log::*` 宿主用例全部通过。

- 2026-11-18 自主裁定（评审修复 P-2，依据：规格 86 Testing Decisions 场景 8 落点「①②」→ 最小可逆）：补一条经接缝 ②（真实 Gateway／Pi SDK／宿主中继／假上游脚本化 Run／真实监督器）的用例 `run_manager::tests::git_log::a_scripted_run_writing_the_workspace_keeps_switching_and_aborting_unavailable_until_it_settles`：Run 的 bash 在 Workspace 写入、仍在运行时，BranchPicker 与进行中操作栏给出「正在写入」原因，面板切换与中止派发前被拒、不登记，合并仍在进行；Run 写入者收束（批次结果记下、归属释放）后中止与切换都成功。只加测试、未改产品：拒绝部分首跑即通过，记为回归证据而非 RED。首跑整体失败在测试自身把「Run 状态为 Completed」当作收束（归属在批次结果记下之后才释放，票 62），改为等批次结果并给有界时间后通过。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes/p2-e2e`（首跑）→ `p2-e2e-2`。本条只追加 Comments，不改 State。

- 2026-11-18 用户裁定（用户回复「裁定项目都按你推荐」；以下是协调者的推荐，经此批准）：过程偏差 R1 被接受：继续／中止的 RED 是有效 RED，「先写失败测试」的顺序没有遵守这一点记录在案，不要求重做。本条只追加 Comments，不改 State。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
