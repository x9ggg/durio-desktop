# 票 67 重开：verification.rs 存活变异的复核与补用例

分支 `codex/p1-fix-67-mutants`，基线 `7aa35827`。只改了两个测试文件，产品代码没动：提交 `eb48da53`。没有新增迁移，没有改协议。

## 结论

- 票 67 在 `verification.rs` 里的函数（`draft`、`Verification::problems`、`Verification::adjust`、`latest`、`impact`）共有 9 个变异位置。低负载下逐个手工施加，**6 个真存活**：76、593、639（两种变异）、680 `==`、695；3 个真杀死：607、633、680 `delete !`。
- mutator 第一轮把其中 5 个真存活报成 KILLED（76、593、639×2、680 `==`），这些是**误报**；只有 695 报对了。原因不是负载：变异体工作副本里第一次冷编译超时，被算成了 KILLED（见「误报的原因」）。
- 补了 5 处行为断言（共杀死 6 个存活）后，9 个位置手工复核全部 KILLED（`check:evidence compare`），换用修正后的口径重跑 mutator 也是 9／9 KILLED。
- 没有发现产品缺陷。补用例时 `impact` 曾给出「写入者尚未收束」：Run 结束后，批次结果是在阻塞线程池里异步记下的，这是正常的过渡状态，不是缺陷。用例改为先等批次结果落盘（复用已有夹具 `Fx::settled`）再读视图。
- 没有等价变异。

## 复核方法

1. 负载：每次运行前都用 `uptime` 记录负载，保存在 `checks/manual-*/<id>.uptime.txt`。手工复核时 1 分钟负载在 6–9 之间，主要来自本任务自己刚跑完的 mutator；当时没有其他高负载进程。
2. 手工变异（`scripts/manual.py`）：直接改 worktree 里的 `verification.rs` 某一行，用 `pnpm check:evidence run` 记录 `phase: "mutant"`，然后按原字节写回并 `touch`，最后断言内容一致。测试命令是 `cargo test -p durio-desktop verification -- --test-threads=4 --color never`，覆盖 43 个用例（`checks/tests-at-7aa35827.txt`，用例数量与名称在补用例后没有变化）。每轮先跑一次未变异的基线（`baseline/`）。
3. 判定（`scripts/compare.py`）：对每个变异运行 `pnpm check:evidence compare`，声明的改动文件是 `verification.rs`，并检查失败用例里应出现的诊断文本。比较结果在 `<id>.compare.json`，报告在 `<id>.report.json`（`killedBy` 列出实际失败的用例）。
4. mutator：第一轮沿用票 67／68 的口径；第二、三轮改用修正后的口径（见下）。

## 每个变异的结论

| 位置 | 函数 | 变异 | mutator 第一轮（票 67／68 口径） | 手工 `manual-1`（补用例前） | 结论 | 补用例后 `manual-2` | 杀死它的用例 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 76 | `draft` | `i + 1` → `i + 0` | KILLED | SURVIVED | 真存活，mutator 误报 | KILLED | `a_user_save_between_runs_…` |
| 593 | `problems` | 条目查找 `==` → `!=` | KILLED | SURVIVED | 真存活，mutator 误报 | KILLED | `an_adjusted_check_classifies_…` |
| 607 | `problems` | 版本比较 `==` → `!=` | KILLED | KILLED | 真杀死 | KILLED | `an_adjusted_check_classifies_…` |
| 633 | `adjust` | `!=` → `==` | KILLED | KILLED | 真杀死 | KILLED | 6 个端到端用例和 `an_adjustment_is_refused_…` |
| 639 | `adjust` | `+` → `-` | KILLED | SURVIVED | 真存活，mutator 误报 | KILLED | `an_adjustment_is_refused_…` |
| 639 | `adjust` | `1` → `0` | KILLED | SURVIVED | 真存活，mutator 误报 | KILLED | `an_adjustment_is_refused_…` |
| 680 | `latest` | 删除 `!` | KILLED | KILLED | 真杀死 | KILLED | `an_adjusted_check_…`、`repair_reruns_…` |
| 680 | `latest` | `==` → `!=` | KILLED | SURVIVED | 真存活，mutator 误报 | KILLED | `repair_reruns_…` |
| 695 | `impact` | `run_id ==` → `!=` | SURVIVED | SURVIVED | 真存活 | KILLED（`manual-3` 复核了改写后的断言） | `repair_reruns_…` |

票 68 记录的「`adjust` 首轮存活」指的是 639 的两种变异，与上表一致；它的第二轮 KILLED 同样是误报。

## 补的用例

都加在已有用例里，断言的都是界面或调用方能看到的事实，不新增用例。

- `run_manager::tests::verification::a_user_save_between_runs_makes_the_evidence_stale_while_a_document_change_keeps_it_reusable`：第二个 Turn 之后，计划中需求条目的来源依次是 `("Turn 1 输入", 第一轮输入)`、`("Turn 2 输入", 第二轮输入)`。经过真实 RunManager 受理路径，杀死 `draft`。
- `…::an_adjusted_check_classifies_a_failing_report_and_the_problems_panel_tracks_its_files`：问题条目的 `kind` 是来源条目的种类 `Test`。问题面板把它显示为「种类 · 命令 · 被测版本」。杀死 593。
- `verification::tests::an_adjustment_is_refused_without_a_plan_on_a_superseded_version_or_when_it_does_not_hold`：调整后得到 v2，被调整条目的 `adjustment.version` 也是 2。界面显示为「v2 用户调整」。杀死 639 的两种变异。
- `…::repair_reruns_stop_on_unchanged_inputs_and_without_progress_and_a_new_turn_does_not_reset_them`：
  - 同一条目检查了 3 次，`view.latest` 只保留最近一次，杀死 680 `==`。
  - 等批次结果落盘后（`Fx::settled`），这个 Run 里 Pi 改过 `src/a.js`，测试条目被选入，理由提到 `src/a.js`。变异体会去读其他 Run 的批次，于是得出「最近一个 Run 没有改动」。杀死 695。

## 误报的原因（mutator 口径的更正）

- 现象：第一轮（`--max-workers 2 --timeout-factor 5`）报 8 KILLED、1 SURVIVED。单独跑第 76 行（`--max-workers 1 --verbose`，负载 3）照样报 KILLED（`checks/mutator-rust-diag-76.txt`），可是手工施加时它存活。所以负载不是主因。
- 原因：读 mutator 源码（`~/.local/share/uv/tools/mutator/lib/python3.12/site-packages/mutator/workers.py`）可知，它在 `target/mutation-workers/run-<uuid>/worker-N` 下建立符号链接副本，而 `SKIP_LINK` 里有 `target`，所以每个副本都要从零编译。时限是「基线耗时 × 系数」。基线是在已编译的项目根目录测得的，只有约 5 秒，乘以 5 只有 25 秒左右，冷编译达不到。`_execute` 把 `timed_out` 一律记为 `killed`。同一副本里后面的变异体会沿用前面没编完的产物，所以排在最后的 695 编译完成、测试跑通，报成 SURVIVED。这正是票 68 看到的现象：靠前的位置「KILLED」，`impact` 存活。
- 修正口径：测试命令加 `CARGO_TARGET_DIR=<worktree>/target/mutator-target`，让基线和各变异体共用一个持久的目标目录，同时用 `--timeout-factor 60 --max-workers 1`。用这个口径重跑补用例前的代码（`checks/mutator-rust-2.txt`），结果是 3 KILLED、6 SURVIVED，与手工复核逐项一致。补用例后再跑（`checks/mutator-rust-3.txt`），结果是 9／9 KILLED。

## 对票 67「107／107 KILLED」的更正

票 67 的 `deliveries/67-verification-plan/checks/mutator-rust-1.txt` 用的是 `--no-coverage --max-workers 3 --timeout-factor 5`，没有共享目标目录，正是上面那种会把冷编译超时记成 KILLED 的口径。其中 `verification.rs` 部分已经确认：「全部 KILLED」不成立，补用例前真存活 6 个。因此「107／107 KILLED」不能作为杀死率的证据，应改为：「`verification.rs` 部分经低负载手工复核，原有 6 个真存活，已补用例，9／9 KILLED（本目录）；`verification/{plan,outcome,inputs}.rs` 与 `store/verification.rs` 的其余约 98 个位置尚未用修正口径复核」。票 68 的 `mutator-rust-1/2.txt` 用的也是这个口径，其中没有手工复核过的 KILLED 同样可能是误报；它的 `mutator-rust-manual*.txt` 是在主工作区手工施加的，不受影响。本次没有复核票 67 其余文件和票 68 的这些位置（不在本次任务范围），建议协调者决定是否用修正口径补跑。

## 检查

- pre-commit（提交 `eb48da53` 的暂存树）：`pnpm check` PASS，见 `checks/pre-commit-1.txt`。
- crapper（cargo llvm-cov，全部 Rust 测试）：`checks/crapper-rust-1.txt`，以及断言改写后的 `checks/crapper-rust-2.txt`。票 67 的产品函数都低于 10：`adjust` 9.0、`view` 8.0、`impact` 7.8、`draft` 7.0、`start` 5.0、`problems` 5.0、`latest` 3.0；本次都没有改动。改动的测试函数里，`repair_reruns_…` 的 CRAP 显示为 12。原因是 llvm-cov 把测试函数体记为 0% 覆盖，而它的圈复杂度在 HEAD 上已经是 3（用 `crapper --no-coverage` 量 HEAD 版本得出），本次没有提高；另外三个改动的测试函数是 2.0。
- dryer：两个测试文件没有重复候选，见 `checks/dryer-1.txt`。
- 证据目录：
  - `checks/manual-1/`：补用例前，基线和 9 个变异；
  - `checks/manual-2/`：补用例后（7aa35827 加未提交的测试改动，内容与 `eb48da53` 相比只差 `repair_reruns_…` 中一处断言写法）；
  - `checks/manual-3/`：断言改写后（内容等于 `eb48da53`）的基线和 695。
  - mutator 原始输出：`checks/mutator-rust-1.txt`、`-2.txt`、`-3.txt`、`-diag-76.txt`。

## 收尾

收尾时用 `lsof` 逐个查看 PPID 为 1 的进程的 cwd，并核对命令行：本 worktree 与 `target/mutation-workers/` 下没有残留进程，`target/mutation-workers/` 已为空，没有需要结束的 PID。机器上其他路径（主工作区、其他 worktree）的残留假 Gateway 不属于本任务，没有处理。本任务不需要原生界面观察，没有取 GUI 锁。
