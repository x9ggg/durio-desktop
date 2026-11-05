# 票 67：修正口径变异复核的 12 个真存活——核对与补测

分支 `codex/p1-fix-67-mutants-2`，基线 `72ec8c84`。只改了一个测试文件 `apps/desktop/src-tauri/src/verification/tests.rs`（提交 `0a795dc7`），产品代码未动；没有新增迁移，没有改协议。

## 结论

- 12 个存活逐项核对产品行为：**都没有产品缺陷**。11 个是行为正确但测试没看到，补断言后手工施加全部 KILLED；1 个（`outcome.rs` 242 `1 -> 0`）是**等价变异**，不写测试，理由见下。
- 补测后按修正口径重跑 mutator：`outcome.rs` 47 个位置 46 KILLED、1 SURVIVED（即 242）；`plan.rs` 37 个位置 37 KILLED；超时 0。按 `pick.py` 抽样的 6 个 KILLED 手工复核全部成立。
- 加上 `795aa5e6` 已复核的 `verification.rs` 9/9 与 sweep 中其余文件的结论，本票在这两个文件上的最终结论是：除 1 个等价变异外全部杀死。
- 原报告的 107/107 KILLED、`795aa5e6` 的修复记录、`72ec8c84` 追加的证伪事实都未改动；`verification.rs` 的 9 个位置本轮不重做。

## 方法

- 手工复核：`scripts/manual.py`（复制自 sweep 的同名脚本，只把 worktree 路径换成本 worktree）在 worktree 原地施加单个变异，用 `pnpm check:evidence run` 记 `phase: "mutant"`，按原字节写回并 `touch`，再 `pnpm check:evidence compare`；`failureContains` 取变异体第一个失败用例 panic 的首行。命令 `cargo test -p durio-desktop verification -- --test-threads=4 --color never`（43 个用例，`manual-1/tests.txt`）。`CARGO_TARGET_DIR=<本 worktree>/target/mutator-target`，由 sweep 的 `target/mutator-target` 以 APFS 克隆（`cp -cRp`）得到，原目录未写。每次运行前记 `uptime`（1 分钟负载约 8–12）。
- 基线：`manual-1/baseline/`、`manual-2/baseline/`，HEAD `0a795dc7`，43/43 通过。
- mutator：`--no-coverage --mutate-all --timeout-factor 60 --max-workers 1`，`--lines` 与 sweep `checks/b1-67/` 相同（`tests.rs` 之外没有改动，行号不变），测试命令带同一个共享 `CARGO_TARGET_DIR`；输出 `mutator-outcome.txt`、`mutator-plan.txt`（已去 ANSI）。

## 逐项处置

失败用例与断言取自 `manual-1/<id>/stdout.txt` 的 libtest 捕获段，与 `<id>.report.json` 的 `killedBy` 一致；每个变异都只有这一个用例失败（42 通过、1 失败）。用例前缀 `verification::tests::`。

| 位置 | 变异 | 产品行为核对 | 处置 | 手工 | 失败用例 | 失败的断言（期望 / 实际） |
| --- | --- | --- | --- | --- | --- | --- |
| outcome 82 | `\|\| -> &&` | 126（不可执行）、127（找不到）是基础设施失败，符合票 67 的分类；原测试只有带 `command not found` 标记的 127，变异后走标记分支仍得到同一分类 | 表格补「not executable」（126，`Permission denied`，无标记）、「interpreter missing」（127，`env: node: No such file or directory`） | KILLED | `outcomes_separate_assertion_failures_infrastructure_missing_output_zero_tests_and_required_skips` | `not executable: AssertionFailed { detail: "退出码 126；没有可解析的报告，按退出码判为失败" }`；期望 `"infrastructure"`，实际 `"assertion"` |
| outcome 175 | `delete !` | detail 引用首个非空行，正确 | 断言 127 的完整 detail（输出首行为空行） | KILLED | 同上 | `the detail quotes the first non-empty line`；期望 `…（退出码 127）：env: node: No such file or directory`，实际 `…（退出码 127）：` |
| outcome 196 | `true -> false` | 识别到 node spec／TAP 汇总时按其计数，正确；原用例的 node 汇总是失败且退出码 1，退回按退出码也得到「断言失败」 | 表格补「node spec reporter zero」（`ℹ tests 0`，exit 0） | KILLED | 同上 | `node spec reporter zero: Passed { counts: None }`；期望 `"zero"`，实际 `"passed exit"` |
| outcome 209 | 第 2 个 `+ -> -` | 没有 `tests` 行时总数 = 通过＋失败＋跳过，正确 | 断言没有 `# tests` 行的 TAP 汇总（pass 2、skipped 1） | KILLED | 同上 | ``without a `# tests` line the total is the sum of the counts``；期望 `total: 3`，实际 `total: 1` |
| outcome 242 | `1 -> 0` | 正确 | **等价**，不写测试（见下） | SURVIVED（43/43 通过） | — | — |
| outcome 274 | `>= -> >` | 每份证据至多 500 条问题，正确 | 断言 501 条可定位问题只留 500 条，最后一条是第 500 行 | KILLED | `problems_are_located_in_workspace_files_from_common_output_formats` | `at most 500 problems are kept per check`；期望 `(500, Some(500))`，实际 `(501, Some(501))` |
| plan 203 | `false -> true` | README 提及只加来源、不提为必需（模块文档第 6–8 行），正确 | 样本加 lint 脚本与 README 的 `npm run lint`：lint 仍为补充、理由为默认文字，README 是第 2 个来源 | KILLED | `project_text_adds_sources_but_never_lowers_or_removes_a_check` | `a README mention adds a source; only the instruction file makes a check required`；期望 `(Supplementary, "package.json 的 lint 脚本：补充检查")`，实际 `(Required, "项目说明（README.md:1）要求运行")` |
| plan 278 | `&& -> \|\|` | 只认说明文件中同名的提及，正确 | 同上 | KILLED | 同上 | 同一断言；实际 `(Required, "项目说明（AGENTS.md:1）要求运行")`——AGENTS.md 提到的是 `npm test`，被算到 lint 上 |
| plan 383 | `0 -> 1` | 找不到字面 `"scripts"` 行时从首行找，正确 | 样本 `{"scripts":{"test":"node --test"}}`（单行、键名转义），断言来源行为 1 | KILLED | `the_plan_comes_from_the_requirement_scripts_instructions_readme_and_config_with_sources` | `without a literal "scripts" line the script is looked up from the first line`；期望行 `Some(1)`，实际 `None` |
| plan 483 | `0 -> 1` | 排除理由引用完整的提及命令，正确 | 断言 e2e 的排除理由含 `提到 pnpm run e2e，` | KILLED | 同上 | `the reason quotes the whole mentioned command`；实际理由 `README.md:7 提到 pnpm，但 package.json 没有 e2e 脚本：不执行，来源分歧待核对` |
| plan 588 | `false -> true` | 没有命令的条目不选入，正确 | 没有 package.json 的计划遇代码改动：`script:test` 不选入 | KILLED | `checks_are_selected_by_the_impact_of_the_latest_changes` | `a test item without a command is not selected`；实际 `selected: true, reason: "没有可执行的命令：…"` |
| plan 609 | `> -> >=` | 恰好 5 项全列、不加计数，超过 5 项才写「等 N 项」，正确 | 断言 5 项与 6 项改动的理由全文 | KILLED | 同上 | `five changes are all shown, with no count`；期望 `改动涉及 src/1.ts、…、src/5.ts`，实际多出 ` 等 5 项` |

证据（`manual-1/` 下）：`<id>/`（运行）、`<id>.diff.txt`（施加的变异）、`<id>.plan.json`、`<id>.compare.json`、`<id>.report.json`、`<id>.uptime.txt`；`<id>` 为 `outcome-82-or_to_and-1`、`outcome-175-delete_not-1`、`outcome-196-true_to_false-1`、`outcome-209-plus_to_minus-2`、`outcome-242-1_to_0-1`、`outcome-274-ge_to_gt-1`、`plan-203-false_to_true-1`、`plan-278-and_to_or-1`、`plan-383-0_to_1-1`、`plan-483-0_to_1-1`、`plan-588-false_to_true-1`、`plan-609-gt_to_ge-1`。运行日志 `manual-1.log`。

## outcome.rs 242 为什么等价

`segments` 在 vitest／jest 汇总行的匹配 `capture` 里找 `SEGMENT`（`(\d+) (failed|passed|skipped|todo)`，无锚点）的全部匹配。变异把搜索范围从第 1 组换成整段匹配。整段比第 1 组多出的只有：

- vitest（`^\s*Tests\s+(.*)\((\d+)\)\s*$`）：前面的空白与 `Tests`，后面的 `(`、数字、`)` 与空白；
- jest（`^Tests:\s+(.*?)(\d+) total\s*$`）：前面的 `Tests:` 与空白，后面的数字、` total` 与空白。

`SEGMENT` 的匹配必须以数字开头、以四个词之一结尾。前缀里没有数字，匹配不能从前缀开始；后缀里没有这四个词，匹配不能在后缀里结束；也不能跨过第 1 组末尾：vitest 第 1 组后紧跟 `(`；jest 第 1 组是惰性的，不会以数字结尾（否则更短的第 1 组同样能匹配，惰性量词选更短的），后缀的 `total` 也不在词表里。所以两种范围里 `SEGMENT` 的匹配序列完全相同，计数和 `?` 提前返回都一样，不存在能区分的输入。手工施加后 43/43 通过（`manual-1/outcome-242-1_to_0-1`、`manual-2/outcome-242-1_to_0-1`），与此一致。

## 补测后的 mutator 与抽样复核

- `mutator-outcome.txt`：47 个位置，46 KILLED、1 SURVIVED（242，等价）、0 UNCOVERED，耗时 436 s。
- `mutator-plan.txt`：37 个位置，37 KILLED，耗时 359 s。
- 抽样：`pick.py` 的规则（全部 SURVIVED/UNCOVERED；KILLED 不足 10 个则全取，否则取首、中、尾）选出 `pick-1.txt` 的 7 项。因为 mutator 输出表头含「`--lines 与 sweep`」，`pick.py` 的正则会先命中这一处，所以喂给它的是去掉第 1 行表头的副本（原输出未改）。`manual-2/`：242 SURVIVED（与等价结论一致）；outcome 82 `== -> !=`、193 `0 -> 1`（第 3 个）、285 `1 -> 0`，plan 75 `delete !`、479 `+ -> -`、635 `== -> !=` 全部 KILLED（`killedBy` 见各 `report.json`）。日志 `manual-2.log`。

## 其他检查

- 提交 `0a795dc7` 的 pre-commit（暂存树）：`pnpm check` PASS，`pre-commit-1.txt`。
- crapper（自行运行 `cargo llvm-cov`，全部 Rust 测试 633 通过、15 ignored）：`crapper-rust-1.txt`。`outcome.rs`、`plan.rs` 的产品函数最高 9.0（`by_output`、`adjust`），都 < 10。改动的测试函数中 `outcomes_separate_…` 显示 90.0：llvm-cov 把测试函数体记为 0% 覆盖，CRAP 只取决于圈复杂度；它在 `72ec8c84` 与 `0a795dc7` 上都是 9（`crapper-rust-2-test-cc.txt`，`--no-coverage` 对比），本次只往用例表里加了行，没有提高复杂度。其余改动的测试函数复杂度 1。
- dryer：`dryer-2.txt`（`tests.rs`、`outcome.rs`、`plan.rs`，`--threshold 0.8`）没有重复候选。

## 首次失败与无效运行

- `dryer-1.txt` 无效：zsh 不对 `$F` 分词，三个路径成了一个参数，没有分析任何文件；表头的「已暂存待提交」也不对（当时 `tests.rs` 已提交为 `0a795dc7`）。重跑为 `dryer-2.txt`。
- 编写时一处夹具被写错：编辑工具把 `i` 转成了 `i`，样本变成普通的 `"scripts"` 键（单元测试照样通过）。提交前发现并改回转义写法，没有进入任何证据运行；`plan-383` 的 KILLED 证实提交的是转义版本。
- 没有依赖计时的用例偶发失败。

## 观察（未处理）

- `first_line` 取整段输出的首个非空行。经 `npm run`／`pnpm run` 运行时，首行通常是包管理器的横幅（`> name@1.0.0 test`），126／127 分支与基础设施标记分支的 detail 显示的会是横幅而不是真正的诊断行。分类不受影响，父规格与票 12 没有规定 detail 取哪一行，本轮不改，交协调者判断。

## 收尾

- 删除了本 worktree 新建的 `target/mutator-target`（克隆）、`target/mutation-workers`、`target/llvm-cov-target`、`.metrics/`，以及覆盖率运行在 `apps/desktop/src-tauri/` 留下的 334 个 `*.profraw`。sweep 的 `target/mutator-target` 未写、未删。worktree 原有的 `target/debug` 保留（pre-commit 的构建在其中）。
- PPID 为 1、cwd 在本 worktree 下的进程：无。
