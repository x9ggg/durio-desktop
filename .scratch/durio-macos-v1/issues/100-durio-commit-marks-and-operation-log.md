# 100：提交历史的 durio 标记与操作记录

ID: 100
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-18 用户接受）
Assignee: none
Blocked by: 92, 94, 96
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-18 用户接受、本地 closed／completed 并合入 main；远端恢复并获授权后创建真实映射、同步实现／验收／关闭并回读；2026-11-19 追加票 102 规则 Comment，2026-11-20 追加函数位置更正 Comment，未同步）
Updated: 2026-11-18（用户接受，本地合入 main）

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 用户可以从提交历史追到是哪个 Run 的哪次工具调用产生了某个提交，并在一处列表里回顾这个工作目录的 Git 操作经过。

**Blocked by:** [92](92-git-effects-on-tool-calls.md)、[94](94-commit-history.md)、[96](96-commit.md)。

## Acceptance criteria

- [ ] 提交历史中，出现在某个 Run 期间的提交带 durio 标记；点击可跳到对应的 Run 与 ToolCall（P2 场景 13 的跳转部分）。
- [ ] 标记由提交 SHA 对照已记录的 Git 效果得出；用户在面板或终端做的提交不带标记。
- [ ] Git 面板提供「操作记录」列表，按时间合并两类条目：用户在面板发起的操作（含成功与失败）和 Run 期间观察到的 Git 效果。
- [ ] 面板操作条目显示操作、目标、结果与前后 HEAD；Git 效果条目可跳到对应的 ToolCall。
- [ ] Run 期间用户同时在面板提交时，重叠时段的 Git 效果标「归属不确定」（P2 场景 14 的归属部分）。
- [ ] Run 之外由终端或外部程序造成的变化不出现在「操作记录」里，列表对此有说明。
- [ ] 列表不另建存储：重开应用后由既有记录读回同样的内容。

## Scope and verification

不记录 Run 之外的仓库变化。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①②③；场景 13、14。领域依据：[票 41](41-git-operations-surface.md#answer) Q8。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Delivery record

- 实现分支：`ticket/100-durio-commit-marks-and-operation-log`；产品提交 `414ece7d7`（tree `a0bac5064`，正常完整 hook exit 0）；合入 INT `42fa0f33e` 的合并提交 `f6afbe281`（tree `e376f1c69`，合并树另经 heavy.sh 完整 `pnpm check` exit 0）；交回文档提交 `1c46de26b827cf1fd58d91ef07366b8d84e02b9f`（tree `2a81478db`，只多两份交付文档）；起点 INT `0c3accb68`。
- `int/p2-git-86` 正常快进到 `1c46de26b`。INT tree 与已验证的合并树不同（多两份交付文档），不按哈希复用，在 INT 经 heavy.sh 重跑完整 `pnpm check`：exit 0（Rust 1247／0／26 既有 ignored，desktop 529、Gateway 48、fixtures 145；三个 `git_log::*` 用例在其中通过）。日志 `/Users/nineofour/Durio-artifacts/p2-git-86/100/merger/int-pnpm-check.log`。
- 证据：[实现交付](../deliveries/86-p2-git/100/README.md)（七条验收逐项绑定，5 份有效 RED、对应 GREEN、40 个变更函数 CRAP 最高 9.01、dryer 无新增 ≥0.8 重复、变异 41 K／0 存活）；[merger 记录](../deliveries/86-p2-git/100/MERGER.md)；原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/100/`。
- 覆盖 P2 场景 13 的 durio 标记与跳转部分、场景 14 的面板并发归属部分；与 92、94 的切片合起来，场景 13、14 自动通过。不宣告 P2「Git 操作面」整行通过。
- 已披露的限制：
  - A4：面板命令的进程收束为 pending 时，归属交叠只按核心库 `ended_at`（收到结局的时刻）计算，不延长到之后；「操作记录」里这类条目显示「Git 命令已退出，进程收束未确认」，不冒称已收束。merger 审计认定它在验收条目与规格 86 明文之外（见 Comments）。
  - 跳转只在前端窗口事件内完成，Run 不在列表里时不跳转（A5）。
  - 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名／TCC。
- 自主裁定 A1–A5 见下方 Comments。

## Comments

- 2026-11-18 自主裁定（A1）：「操作记录」按时间合并时，面板操作取意图登记时刻（`started_at`），Git 效果取所在 ToolCall 的登记时刻（`requested_at`）。「无变化」的观察不列出；「未采集」列出并带原因（票 41 Q8「读取失败记 Git 效果未采集，不当作无变化」，CODING_STANDARDS「结果如实列出被跳过的对象」）。非 Git 时的 ToolCall 没有观察，不列出。两类条目都只读既有记录（`git_panel_operation`、`tool_call.git_effects`），不新增表或列。
- 2026-11-18 自主裁定（A2）：durio 标记取自 ToolCall 上记录的「新提交」效果（含改写历史后的新提交），指向记录它的 Run 与 ToolCall；用户在面板**成功**提交后结束时的 HEAD SHA 不带标记，失败的面板提交不排除任何 SHA。Run 之外由终端或外部程序做的提交本就不被观察，因而没有标记；Run 期间由终端或外部程序做的提交与 Agent 的提交无法区分，按票 41「只表述发生在该 ToolCall 期间」照样带标记，并随该 Git 效果显示「归属不确定」。同一 SHA 若出现在多条效果里，以时间最早的 ToolCall 为准（界面取第一条）。
- 2026-11-18 自主裁定（A3）：面板操作与 ToolCall 观察时段的交叠判定和终端交叠放在同一处 SQL（`store/git_effects.rs::user_overlap`）。条件为：同一 Workspace 的面板意图已登记，且其结果结束时刻不早于观察开始，或结果没能记下（`ended_at` 为空，按 93 契约视作仍在进行）。没有再核对「意图登记早于观察结束」：Git 效果在 ToolCall 结束时才写入，此前登记的意图都应计入；仅在观察结束与写入之间极窄的时间里登记的面板操作会被偏保守地算作交叠。
- 2026-11-18 自主裁定（A4，已披露限制）：93 交接要求 `collection: pending` 不能当作进程已收束。「操作记录」里，这类面板条目明确显示「Git 命令已退出，进程收束未确认」。但归属交叠只按核心库里的 `ended_at`（收到结局的时刻）计算，没有在收束 pending 时把交叠时段延长到之后：pending 只会在强制终止后仍有成员存活时出现，三处接缝都造不出这种情况，写出来的实现也没有诚实的测试能覆盖。若要支持，需要在核心库记下「已收束时刻」，这超出本票「不另建存储」的范围。
- 2026-11-18 自主裁定（A5）：跳转经前端窗口事件 `durio:focus-tool-call` 实现。Run 列表收到后选中该 Run 与 Task，并把对应的 ToolCall 卡片滚动到视野内、加高亮。Run 不在列表里时不跳转。判定在纯视图函数 `toolCallJump`／`followToolCallJumps` 中完成，组件只负责接线。
- 2026-11-18 merger 审计（A4）：结论为验收范围外的已披露限制，不构成缺口，技术关闭。理由：
  - 验收第五条只要求「Run 期间用户同时在面板提交」时，重叠时段的 Git 效果标「归属不确定」。`a_panel_commit_during_a_tool_call_makes_its_git_effects_uncertain_and_leaves_the_commit_unmarked` 用真实面板提交证明了这一点；结果没能记下的情形也由 `a_panel_operation_whose_result_was_never_recorded_keeps_later_git_effects_uncertain` 证明，仍视作进行中。
  - 规格 86 的明文是「同一时段内该 Workspace 有面板 Git 操作记录或运行中的终端实例时」标「归属不确定」。它按操作记录的时段界定，没有要求把交叠延长到进程收束为止。
  - 93 交付给下游的约束（见 93 MERGER「下游」）是：`result: null` 与 `collection: pending` 不能当作「无变化」或「进程已收束」。本票满足这两点：未记下的结果按进行中处理；pending 条目在「操作记录」里显示「进程收束未确认」，并且有视图测试 `a pending process collection is not presented as a settled panel operation`。93 README 里「后续交叠归属必须保留这种不确定性」一句只部分做到：交叠窗口的终点仍取 `ended_at`。这一点如实列为限制。
  - 现有同类做法一致：92 的终端交叠同样只用 `terminal_instance.ended_at`，没有看 `collection`。97 的 merger 也接受了同类限制（「面板自身收束未确认时不单独保留写入归属」）。
  - 后续若要补上，可以在交叠判定里把 pending 结果当作结束时刻未知、一律算作交叠。这不需要新表，但每次判定都要读结果 Blob；精确的做法则需要记下「已收束时刻」。是否要做，留给用户接受时决定。

- 2026-11-18 自主裁定（第二轮评审修复 F2，同 91 的同日 Comments）：「操作记录」的 HEAD 前后位置改用共用的 `gitCaptureText`，可见变化「main@aaaaaaaa」→「main @aaaaaaaa」。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f2` → `green-f2`。
- 2026-11-18 自主裁定（第二轮评审修复 F5，依据：规格 86 §6「同一时段内……有面板 Git 操作记录……标『归属不确定』」→ 票 72 启动核对对终端实例的既有做法 → 最小可逆）：结果没能记下的面板操作在发起它的那次应用运行里仍视作进行中（原用例保留）；宿主启动核对 `reconcile_last_run` 在同一事务里给这类记录写 `reconciled_at`（新列，CHECK 约束不允许只写 `ended_at`），交叠判定把它当作最晚结束，重启之后的 Git 效果不再因它标「归属不确定」。记录仍没有结果，「操作记录」仍显示「结果尚未记下，结局未确认」，不冒称成功或失败；措辞中的「尚未」未改。依据面板 git 不会跨重启运行：它由该操作专用的执行监督器启动，监督器在控制通道结束（宿主退出）时强制终止仍在运行的命令（`crates/supervisor/src/main.rs` 模块说明）；面板操作没有记下组长身份，若监督器本身被强杀而 git 侥幸存活，重启后无法核对，这一残余如实列为限制。交叠判定缺 `started_at <= ?3` 上界：已核实 `?3` 取自读完「之后状态」以后的 `now_millis()`，加上界不会漏掉真实交叠，但它只影响读完之后到落库之间毫秒级的窗口，与本条无关，按「不顺手」未加。A4 未动。证据：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/` `red-f5` → `green-f5`。本条只追加 Comments，不改 State。

- 2026-11-18 用户裁定（用户回复「裁定项目都按你推荐」；以下是协调者的推荐，经此批准）：P-3（A2）被接受：Run 期间由「继续」或终端产生的提交带 durio 标记，并随该 Git 效果显示「归属不确定」；验收第二条「用户在面板或终端做的提交不带标记」按「面板成功提交，以及 Run 之外的提交」理解，依据票 41 Q8「只表述发生在该 ToolCall 期间」。A4 被接受为已披露限制，不要求另建存储。Run 期间进入本地分支的他人提交同样带标记，见票 92 同日裁定。本条只追加 Comments，不改 State。

- 2026-11-19（票 102 规则，用户 2026-11-18 裁定）：面板 Git 操作在派发前被拒时，分两类决定是否进「操作记录」。用户已明确发起、因环境前提没能运行的操作，登记意图并记为「未启动」，带原因，git 不运行；环境前提指隔离自检未通过、项目工具链未登记或与登记不一致、提交缺作者身份。纯输入校验类拒绝不留记录，包括分支名非法或已存在、提交信息为空、没有已暂存内容、目标不存在等，原因只在界面显示。判定只在宿主一处：`apps/desktop/src-tauri/src/git_panel.rs::recorded_refusal`（CODING_STANDARDS「一个决定只放一处」）。输入校验先于环境前提执行，两类同时出现时按输入校验处理，不留记录。环境不满足时没有算出执行授权，记录的 `execution_grant` 为 JSON `null`，`access_sources` 为 `[]`。证据在 `impl/102` 的 `.scratch/checks/102-red` → `102-green`，变异见 `.scratch/checks/102/compare-*-report.json`（KILLED）。

- 2026-11-20 更正（文档漂移，原生验收 B 段发现，见[原生验收记录](../deliveries/p2-followups-101-107/native-20261120/README.md)）：本票 2026-11-19「票 102 规则」一条 Comment 写判定在 `git_panel.rs::recorded_refusal`。评审修复 T3（`67943453b`）后该函数已不存在；集成分支 `38e9bc2b8` 上判定在 `apps/desktop/src-tauri/src/git_panel.rs` 的 `Environment::hand_over`（约第 457 行）：`Environment::Unmet`（隔离自检未通过、项目工具链未登记或不一致，由 `GitPanel::environment` 依次核对）直接记未启动，`Met` 时经 `identity_refusal`（调用 `git_read::commit_identity`）判缺作者身份。规则与行为不变，旧 Comment 保留原文。未推送、未写 GitHub。

## Acceptance and main integration record（2026-11-18）

用户于 2026-11-18 回复「接受，合并」：接受本票，并授权本地合入 `main`。`main` 从 `02d829fcc949dd50e8da2da94be84eb95ce50741` 以 `git merge --ff-only` 快进到 `int/p2-git-86` 的 `7a33cf31902999efe886b536f2fcd917f7b57117`，无冲突。产品树与通过完整 `pnpm check` 的候选 `b20e2293b` 相同，复用该次检查，[合入回读](../deliveries/86-p2-git/main-merge.json)。证据全部是自动证据，没有原生界面验收。未推送、未写 GitHub。
