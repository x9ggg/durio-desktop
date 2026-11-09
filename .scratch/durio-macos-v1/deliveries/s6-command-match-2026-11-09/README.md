# S6 命令不一致修复（2026-11-09）

实施者：Claude Code implementer 子 agent；worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-s6-command-match/Durio-desktop`，分支 `codex/p1-fix-s6-command-match`，基线 INT `28b17475`。未推送、未写 GitHub、未改 INT 与 main；未调用真实模型，未读写 Keychain。

## 缺陷与根因

[76 最终重跑](../76-final-2026-11-09/README.md) S6：计划 v2 的命令是 `npm run test`／`npm run build`，Pi 实际交给 bash 的是 `cd /Users/nineofour/Durio-artifacts/2026-11-09/76-ws-final && npm run test 2>&1 | tail -30; echo "EXIT=${PIPESTATUS[0]}"`（`real-run/tool-calls-run2.txt` 第 6、7 行）。这条命令的退出码属于 `echo`，不属于检查，宿主按精确命令拒绝记为证据是对的。根因在交给模型的计划摘要：它写「from the workspace root using exactly the command shown」，「from the workspace root」诱导了 `cd` 前缀；它也没说明包装会使证据无效，没说 durio 已保存完整输出（不需要 `tail`）。

## 方案与规格依据

- 保持精确命令匹配。67 实现要点：「命令与 Task 当前计划中未排除条目的命令相同（只归一空白）时……记为该 ToolCall 的证据」；68：「计划命令（归一空白比较）」。所以掩盖退出码的管道仍然不能成为通过证据。
- 只改 Agent 侧契约（摘要）。67：「摘要随项目事实交给模型，不增加审批」。摘要现在要求把所示命令作为整条 bash 命令，说明只有这样退出码才属于检查，并点名不要加 `cd`、`|`（接 tail／head）、`2>&1`、`;`、`&&`；同时说明 bash 已在 Workspace 根运行、durio 保存完整输出和退出码。
- 未采用：归一 `cd <dir> &&` 前缀（超出「只归一空白」，而且 S6 的命令还有管道，单独归一也修不好）；宿主自行运行计划命令（67 记录「宿主侧独立执行入口需另定」）；拒绝运行近似命令（68「Agent 仍可……运行计划外命令」）；在工具结果里附加提示（`ToolExecResult::Exited` 没有提示字段，需要协议变更）。
- 更正（2026-11-09 追加，上面原句保留）：代码做的是逐字比较，不归一空白。`plan.rs` 的 `matching` 只在条目未排除且 `item.command.as_deref() == Some(command)` 时命中；第 634 行注释写「命令身份使用原文。引号、转义或换行中的空白会改变 shell 的实际参数或行为」，已有测试也断言 `"  pnpm   run\ttest \n"` 不匹配。上面引用的 67／68「只归一空白」比代码宽松。本修复没有改变匹配，摘要里的「identical」与代码一致。

## 证据

| 阶段 | 目录 | 结果 |
| --- | --- | --- |
| RED | `.scratch/checks/s6-command-match-red/run` | TEST_FAILED：两条 S6 形状命令均不匹配（断言通过），摘要断言失败：`` `cd` is not ruled out `` |
| 无效 | `.scratch/checks/s6-command-match-green-INVALID-no-sidecars/run` | RUNNER_ERROR：本树缺 node sidecar（`pinned node; run pnpm sidecars:fetch`），属基础设施失败，保留不清洗 |
| GREEN | `.scratch/checks/s6-command-match-green/run` | PASS：`verification::` 52 项通过（含 run_manager 端到端 verification 用例） |
| 质量 | `.scratch/checks/s6-command-match-quality/` | CRAP：plan.rs 全部函数小于 10（`brief` 5.0，`matching` 2.0）；Dryer 0.8：无候选；mutator：改动行没有变异位置，`matching` 3／3 KILLED |
| 完整 hook（第 1 次） | `.scratch/checks/s6-command-match-hook-1-INVALID-no-codex-sidecar/` | 无效：本树缺 Codex sidecar，脚本夹具 20 项失败，cargo test 未运行；提交未产生 |
| 完整 hook（第 2 次） | `.scratch/checks/s6-command-match-hook-2/` | PASS，exit 0（Codex sidecar 从其他树 APFS 克隆，`--verify-only` 通过）：Rust 1123 通过／0 失败／26 ignored，desktop 423，gateway 48，脚本夹具 142；产品提交 `a86d449c` |

GREEN 之后只跑过 `cargo fmt`（只改测试排版）；完整 hook 在格式化后的源码上重跑全部测试。

## 原生复验需要核对

在重建签名的 A 上重跑 S4–S6：Pi 是否按原样运行计划命令（`npm run test`、`npm run build`，没有 `cd`／管道），VerifyReport 的 test／build 是否从「尚未检查」变为有证据。本修复只改提示，Pi 是否遵守取决于模型；若仍不遵守，确定性的方案（工具结果提示需要协议字段，或宿主自行运行计划命令）需要用户决定。

## 更正与补充（2026-11-09，评审 review-55d8fb51 之后；上文原句保留）

- RED 实际用的是共享 target `/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`，不是 `plan.json` 写的本树 `./target`。更正说明在 `.scratch/checks/s6-command-match-red/CORRECTION.md`，原记录未改。
- red-2：`.scratch/checks/s6-command-match-red-2/run`，结果 TEST_FAILED，失败原因与原 RED 相同（`` `cd` is not ruled out ``，两条 S6 形状命令的不匹配断言通过）。运行环境：
  - 临时检出：detached `28b17475`（= `a86d449c^`），只从 `a86d449c` 取 `verification/tests.rs`，`BRIEF_HEADER` 是修复前的原文。
  - target：本树私有 `./target`（stderr 中二进制为 `target/debug/deps/durio_desktop-b959a74dbc7cfee6`），`CARGO_INCREMENTAL=0`，在 heavy lock 下运行。
  - 临时检出用完已移除。
- 匹配规则的说法已在「方案与规格依据」末尾更正：代码做的是逐字比较。

## 补充：命令比较按规格归一空白（2026-11-09，协调者批准的追加任务）

上面「更正」指出代码逐字比较、规格写「只归一空白」。现在改为按规格比较，规则只在 `verification::plan::command_identity` 一处，计划命令与实际命令（`matching`）、条目命令与证据命令（`judge::stale`）两边都经过它：

- 首尾空白去掉。
- 引号外、未转义：空格／制表符连续段合并为一个空格；含换行的连续段合并为一个换行（换行在 shell 中分隔命令，`pnpm run\ntest` 仍不等于 `pnpm run test`）。
- 单引号、双引号内的字符和反斜杠转义的字符照原样保留。规格没提引号，这里取保守做法：引号内或转义的空白会改变实际参数。所以 `"a b"` 与 `"a  b"`、`e\ f` 与 `e\  f` 都不相同。
- `cd … &&`、`|`、`;`、`2>&1` 等包装仍不匹配。

| 阶段 | 目录 | 结果 |
| --- | --- | --- |
| RED | `.scratch/checks/s6-whitespace-red/run` | TEST_FAILED：3 项断言失败（原有的 `"  pnpm   run\ttest \n"` 断言已翻转，因为它固化了偏差） |
| GREEN | `.scratch/checks/s6-whitespace-green/run` | PASS：`verification::` 54 项 |
| 质量 | `.scratch/checks/s6-whitespace-quality/` | CRAP：`command_identity` 8.0、`after` 7.0、`matching` 2.0、`stale` 8.0；Dryer 0.8 无候选；mutator 18／18 KILLED |
| 完整 hook | `.scratch/checks/s6-whitespace-hook/` | PASS，exit 0：Rust 1125／0／26 ignored，desktop 423，gateway 48，脚本夹具 142；产品提交 `d38dcbf7` |

以上都在本树私有 `./target`、`CARGO_INCREMENTAL=0`、heavy lock 下运行。

## 补充：不解析的 shell 结构逐字比较（2026-11-09，评审 review-efba6d0c 之后）

评审发现上一条规则会误判相等：引号状态机只认 `'`、`"`、`\`，于是 `$(…)` 里的嵌套引号、`$'…'` 中的 `\'`、注释里的引号、heredoc 正文都被当成引号外处理，其中的空白被合并了。现在的规则：

- 遇到下面任一结构，从它开始其余部分逐字保留，只去掉末尾未被反斜杠转义的空白：
  - 引号外或双引号内：第一个 `$(`、反引号、`${`；
  - 引号外：第一个 `$'`、`<<`、`#`。
- 任何引号外的 `#` 都停止归一，不只是词首的注释，比评审要求的更保守。
- 这个结构之前的部分仍按上一节的规则归一。
- `after` 改名为 `quote_state_after`；分隔符的选择提到 `separator`，以降低 `command_identity` 的复杂度。

| 阶段 | 目录 | 结果 |
| --- | --- | --- |
| RED | `.scratch/checks/s6-opaque-red/run` | TEST_FAILED：`$(…)` 那一对被判相等 |
| GREEN 第 1 次 | `.scratch/checks/s6-opaque-green-1-FAILED-test-pair-wrong/run` | 失败，原因在测试：`b\  ` 与 `b\ ` 在 bash 中等价。已改为 `b\ ` 对 `b\`（不相等），等价的那一对移到相等一侧 |
| GREEN | `.scratch/checks/s6-opaque-green/run`、`-green-2/run`（提取 `separator` 后） | PASS：`verification::` 55 项 |
| 质量 | `.scratch/checks/s6-opaque-quality/` | `crapper.txt` 中 `command_identity` 为 10.0，拆出 `separator` 后 `crapper-2.txt` 为 8.0（`quote_state_after` 7.0、`verbatim_from` 4.0、`separator` 3.0、`without_trailing_blanks` 3.0、`matching` 2.0）；Dryer 0.8 无候选；mutator 20／20 KILLED（`verbatim_from` 没有可变异的位置，由测试中的反例覆盖） |
| 完整 hook | `.scratch/checks/s6-opaque-hook/` | PASS，exit 0：Rust 1126 通过／0 失败／26 ignored，desktop 423，gateway 48，脚本夹具 142；产品提交 `d7509ca6` |

## 补充：只去掉 bash 的分隔空白（2026-11-09，复审 7a4c2243 之后）

复审发现 `without_trailing_blanks` 用的是 `char::is_whitespace`，逐字尾部末尾的 `\r`、NBSP、U+3000 会被去掉，但 bash 把它们当作参数内容。现在「空白」只在 `is_blank` 一处定义，指空格、制表符和换行。主循环（开头的空白也由它丢掉）和末尾修剪都用它。所以首尾的 `\r`、NBSP、U+3000 都保留；首尾的空格、制表符、换行仍去掉，因为 bash 本来就忽略它们。

| 阶段 | 目录 | 结果 |
| --- | --- | --- |
| RED | `.scratch/checks/s6-blank-red/run` | TEST_FAILED：`echo $(pwd)` 与 `echo $(pwd)\r` 被判相等 |
| GREEN | `.scratch/checks/s6-blank-green/run` | PASS：`verification::` 56 项 |
| 质量 | `.scratch/checks/s6-blank-quality/` | CRAP 最大 8.0（`command_identity`），`is_blank` 1.0；Dryer 0.8 无候选；mutator 20／20 KILLED（`is_blank` 没有可变异的位置，由 RED 中的字符覆盖） |
| 完整 hook | `.scratch/checks/s6-blank-hook/` | PASS，exit 0：Rust 1127 通过／0 失败／26 ignored，desktop 423，gateway 48，脚本夹具 142；产品提交 `daf6b7df` |
