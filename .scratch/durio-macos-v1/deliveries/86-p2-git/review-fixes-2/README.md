# 票 86 最终候选第二轮评审修复

修复分支 `fix/86-review-fixes-2`，起点 INT 最终候选 `d3f630f173de6045c018aa26dff35387a2af8865`。修复清单 F1–F6 由协调者在该 HEAD 核实后下发。原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/review-fixes-2/`（下称 `EVIDENCE/`）；每个证据目录含计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)。清单「不在范围内」各项未动。

## 逐条结论

| 条目 | 结论 | 提交 | 证据（`EVIDENCE/`） |
| --- | --- | --- | --- |
| F1 提交可用性两处判定 | 已修：宿主 `git_read::panel::commit_unavailable` 一处判定，随状态下发 `GitRepository.commitUnavailable`；派发前预检用派发时读到的同一份状态里的这一句拒绝；CommitBox 只呈现，本地只留状态未到／操作进行中／信息为空。连带「能否暂存」未收敛（理由见 ACTIONS） | `473896144` | RED `red-f1-host`、`red-f1-view` → GREEN `green-f1-host`、`green-f1-view`；`f1-rust`、`f1-ts` |
| F2 位置文案与短 SHA 多处定义 | 已修：`gitCaptureText` 一处写捕获位置（「分支 @短 SHA」「分支（尚无提交）」「游离 HEAD @短 SHA」「不是 Git 仓库」），恢复预检与操作记录复用；`shortSha` 一处定义 8 位，状态头与提交历史复用；`?? ''` 去掉 | `996a3cc97` | RED `red-f2` → GREEN `green-f2`；`f2-ts` |
| F3 Delta→状态映射三份 | 部分属实，已收敛（结构，无 RED）：提交历史的 `file_status` 是 `delta_status` 的子集副本，改为复用；按标志位的 `letter` 读的是 index＋工作区合并标志，入口不同，保留。`Copied`／`Typechange` 结果不变 | `f3d9369ec` | 钉住：既有 history／status 用例，`f3-rust` 122 passed |
| F4 阻塞文件读取失败静默 | 属实，已修：`GitPanelResult.switchBlockersUnread`「阻塞文件未读出：原因」，面板结果文字在 git 原始输出之后列出 | `5cb423fe2` | RED `red-f4-host`、`red-f4-view` → GREEN `green-f4-host`、`green-f4-view`；`f4-rust`、`f4-ts` |
| F5 孤儿面板记录永久污染归属 | 已修：启动核对给结果未记下的面板操作写 `reconciled_at`（新列），交叠判定以它为最晚结束；同一次运行内仍视作进行中 | `75189c4a9`（度量收尾 `8f94629a1`） | RED `red-f5` → GREEN `green-f5`（新旧两个用例） |
| F6 边界内 git 推断作者 | 属实，已修：生成配置写 `user.useConfigOnly = true` | `a4265b53b` | RED `red-f6` → GREEN `green-f6`（新用例＋三个既有身份用例＋面板缺身份用例） |
| 度量收尾（不改行为） | F5 的核对步骤由 `reconcile_last_run` 移到 `end_runs` 末尾，前者回到 CRAP 9 | `8f94629a1` | `crapper-2.txt`、`changed-functions-2.json` |

自主裁定写在对应子票 Comments：F1 → 96，F2 → 91、100，F4 → 97（无新裁定，只记录），F5 → 100，F6 → 87。F3 没有裁定。

## 度量与变异

- CRAP（`coverage-rust-2` 125 passed 与 `coverage-ts` 的实测 LCOV；`crapper-2.txt`、`changed-functions-2.json`）：28 个变更函数全部 <10，最高 8.0（`index_arguments`、`gitCommitView`）。1 个缺行是测试辅助 `test_support::git_environment::assert_visible`（测试代码，无覆盖行，不计）。第一轮 `crapper-1.txt` 里 `reconcile_last_run` 为 10.01，由度量收尾提交解决。
- dryer（`dryer-1.txt`）：唯一候选 `showPanel`／`showGit`（1.00）是基线已有、未改的代码。
- 变异（`mutation-summary.json`）：只做语义变异，在 APFS 克隆副本里施加，经 `check:evidence run`（mutant）与 `compare`，只认 compare 的 KILLED。Rust 15 个（`mutants-rust.json`）全部 KILLED；TS 11 个（`mutants-ts.json`）全部 KILLED。其中 t08／t09 第一轮为 INVALID（RUNNER_ERROR：杀死它们的 `gitHistoryView` 用例未列入计划的 expectedTests），补列后第二轮 KILLED；第一轮原件在 `mutation-ts-runs-round1/`。没有存活、等价或未判定。未跑 `mutator --scan` 的工具点。

## 检查

七个产品提交（`473896144` → `8f94629a1`）都经 heavy.sh 跑正常完整 hook（完整 `pnpm check`），每次 PASS，提交 tree 等于 hook 前冻结的暂存 tree（`staged-tree-*.txt`、`commit-*.log`）。最后一次（`commit-metrics.log`）即本分支产品代码的最终完整 `pnpm check`。本轮没有遇到失败或偶发。

## 改动过的既有断言

- `gitCommitView.test.ts`：「没有已暂存」「合并冲突」「打开仓库根」三处夹具改为由宿主的 `commitUnavailable` 给出原因（F1：视图不再自行推断，结论取自宿主），期望文本未变。
- `gitOperationLogView.test.ts`：6 处「main@…」改为「main @…」；`restoreGitView.test.ts`：「new 尚无提交」改为「new（尚无提交）」（F2 统一写法）。
- `git_read/tests.rs`：仓库状态的期望值加入新字段 `commit_unavailable: Some("没有已暂存的改动")`（F1 新字段，干净仓库确实无可提交）。
- `test_support/git_environment.rs` 的 `assert_visible`：期望清单加入 `user.useconfigonly=true`（F6，票 87「不编造身份」）。
- 其余 TS 夹具只补新字段（`commitUnavailable`、`switchBlockersUnread`），期望不变。

## 限制

- 「操作记录」里孤儿记录的文字仍是「Git 操作结果尚未记下，结局未确认」，重启后「尚未」字面不准确；未改，留给用户。面板操作没有记下组长身份：若监督器本身被强杀而 git 存活到重启之后，宿主无法核对（监督器设计是控制通道结束时强制终止命令）。
- F5 未加 `g.started_at <= ?3` 上界（已核实可安全添加，只影响读完「之后状态」到落库之间的毫秒窗口，按不顺手处理）。
- F6：仓库自身配置里的身份在 `useConfigOnly` 下仍可用，这是 git 语义，未单独测试；终端实例的拒绝走同一份生成配置，没有单独的终端 RED。
- 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC。未推送、未写 INT／main、未写 GitHub。
