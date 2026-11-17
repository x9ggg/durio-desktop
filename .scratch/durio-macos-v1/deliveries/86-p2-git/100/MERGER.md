# 100 fresh merger：提交历史的 durio 标记与操作记录

## 结论

100 已并入 `int/p2-git-86` 并**技术关闭**（State closed，Resolution `completed（技术关闭，待用户接受）`）。七条验收逐条有保存的自动证据；5 份 RED 有效；GREEN、CRAP、dryer 已核对；41 个变异候选都有 receipt 和 KILLED compare；并入后在 INT 跑的完整检查通过。实现者披露的限制 A4 经审计属于验收范围外的已披露限制，不是缺口（理由见下文与[票 100 Comments](../../../issues/100-durio-commit-marks-and-operation-log.md#comments)）。场景 13、14 自动通过。

## 集成身份

- 起始 INT `42fa0f33e55610fafb727e712fa75ee7fff34ef7`（tree `f8f5fa1bb`），干净；派发后没有前进，99 尚未并入。
- 来源 `ticket/100-durio-commit-marks-and-operation-log`／`1c46de26b827cf1fd58d91ef07366b8d84e02b9f`。产品提交 `414ece7d7`（tree `a0bac5064`）走的是正常完整 hook，exit 0。实现者已把 INT `42fa0f33e` 合入来源，得到 `f6afbe281`（tree `e376f1c69`），并在合并树上经 heavy.sh 跑过完整 `pnpm check`，exit 0（`EVIDENCE/merged-pnpm-check.log`，sha256 `12bc0199…85fa`，回读一致）。之后的 `1c46de26b` 只加了两份交付文档。
- INT 是来源的祖先，`git merge --ff-only` 正常快进到 `1c46de26b`，tree `2a81478db1be1d9f352b9b154fa65735915b9e4d`。之后只追加记账提交。

## 检查

INT tree `2a81478db` 与已验证的合并树 `e376f1c69` 不同（差在 `100/README.md` 和 `100/ACTIONS.md` 两份文档，而 `docs:check` 会检查文档），所以不按哈希复用，改为在 INT 经 heavy.sh 跑完整 `pnpm check`：exit 0，Rust **1247 passed／0 failed／26 既有 ignored**，desktop **529**、Gateway **48**、fixtures **145** 全部通过，协议、格式、文档、类型与 Clippy 也通过；三个 `run_manager::tests::git_log::*` 用例都是 ok。日志 `EVIDENCE/merger/int-pnpm-check.log`（sha256 `66ef12ab0b4638aa41d1bdf8dd718cef93e7b0a72f782d62ecfce620bff2b094`），末尾记有 HEAD `1c46de26b` 与 tree `2a81478db`。检查期间 merger 在 `.scratch/` 写记账文档，工作区因此有 8 处文档改动。格式检查和文档检查在开跑后几秒内就已完成，早于这些改动；产品源码与测试输入都与 HEAD 一致。提交记账后又在最终 HEAD 上单独跑了 `pnpm format:check` 和 `pnpm docs:check`（见下文）。

## 证据核验（只读）

- RED：`red-log`、`red-uncertain`、`red-unrecorded`（宿主）以及 `red-log-view`、`red-log-flow`（视图），receipt 都是 `phase: red`、`TEST_FAILED`。失败都来自预期断言：宿主是 `assertion left == right failed`，例如 effect 列表为空、归属仍为 false；视图是 `AssertionError`，另有一例因桩没有发起读取而失败。都不是编译失败、超时或零命中。对应的 `green-*` 都是 `PASS`；`coverage-rust-2`（`git_` 109 例）、`coverage-ts`（73 例）、`coverage-protocol`（5 例）也是 PASS。
- CRAP：`changed-functions-final.json` 列出 40 个变更函数，全部 <10，`atOrAboveTen` 和 `metricRowsMissing` 为空，最高 9.01（`workspace_git_effects`）。dryer 0.8 的唯一候选是 `main.rs` 中原有、未改动的一对（1.00），本票没有引入重复。
- 变异：逐行回读 `mutation-summary.json` 的 41 行。每行的 receipt 都存在，`plan.phase` 为 `mutant`，verdict 为 `TEST_FAILED`；同目录的 `comparison-result.json` verdict 都是 `KILLED`，并列出实际失败的用例。合计 41 K、0 存活、0 等价、0 无效（Rust 6 个工具点＋11 个语义候选，TS 18 个工具点＋6 个语义候选）。
- 适用性：比较只引用了两个 baseline。Rust baseline（`1794949958409316000-12561`，244 项输入）与 INT HEAD 只差 `git_panel/commit_tests.rs` 一个文件，这是 97 合入的测试，不属于本票。TS baseline（`1794949382821682000-82999`，109 项输入）只差 `gitOperationLogView.ts` 和它的测试：候选副本与 HEAD 去掉空白后完全相同，差别只是 Prettier 把 `logTime` 的链式调用拆成了多行，与实现交付的说明一致。
- 验收逐条对应：见[实现交付](README.md#逐项验收)。宿主的三个 `git_log::*` 用例都在本次 INT 完整检查中通过。

## A4 审计

问题是：面板命令的进程收束为 pending 时，归属交叠只算到 `ended_at`，不往后延长。这是否违反验收或规格？

- 验收第五条：「Run 期间用户同时在面板提交」时，重叠时段的 Git 效果标「归属不确定」。真实面板提交的用例已经证明；结果没能记下（`ended_at` 为空）的面板操作也按进行中处理，有单独用例。
- 规格 86（Git 效果・归属）：「同一时段内该 Workspace 有面板 Git 操作记录或运行中的终端实例时」标「归属不确定」。它按操作记录的时段界定，没有要求按进程收束界定。
- 93 给下游的约束（93 MERGER「下游」）：`result: null` 与 `collection: pending` 不能当作「无变化」或「进程已收束」。本票满足：未记下的结果按进行中处理；pending 条目显示「Git 命令已退出，进程收束未确认」，并有视图测试证明。93 README 里「后续交叠归属必须保留这种不确定性」一句只部分做到，交叠的终点仍取 `ended_at`，因此如实列为限制。
- 同类做法：92 的终端交叠同样只用 `terminal_instance.ended_at`，不看 `collection`。97 的 merger 已接受同类限制（面板自身收束未确认时不单独保留写入归属）。

结论：A4 不违反任何验收条目或规格明文，属于已披露的限制，已写进票 100 的 Delivery record。后续如要补上：只把 pending 当作结束时刻未知、一律算作交叠，不需要新表，但判定时要读结果 Blob；精确的做法需要记下「已收束时刻」。是否要做，留给用户接受时决定。

## 场景

- 13：自动通过。92 把 Git 效果记在对应 ToolCall 上；94 提供只读历史；100 由 SHA 查到 Run 与 ToolCall，面板与终端提交不带标记，视图点击后选中 Run／Task 并聚焦 ToolCall。
- 14：自动通过。92 覆盖快照读取失败时的「未采集」与终端交叠；100 覆盖 Run 期间并发的面板提交导致的「归属不确定」。限制 A4 如上。
- 场景定义与 p2.md「结果」表未改。

## 原件保全与回收

来源树里需要保留的 ignored 内容是 `.metrics/`、`apps/desktop/src-tauri/gen/` 和 profraw，共 410 份文件，约 8.2 MiB，没有符号链接。它们已复制到 `/Users/nineofour/Durio-artifacts/p2-git-86/100/merger/ignored-originals/`，逐文件 sha256 写在 `merger/ignored-originals.sha256`，回验 0 处不一致。`target/`、`node_modules/` 和 `apps/desktop/sidecars/` 属于构建缓存或依赖，不作原件保留；LCOV 与覆盖率原件本来就在 `EVIDENCE/coverage-*`。

来源树 tracked 与 untracked 都为空，HEAD `1c46de26b` 已包含在 INT 中，没有锁定，lsof 也没发现占用。用正常的 `git worktree remove` 删除，没有加 force；分支 `ticket/100-durio-commit-marks-and-operation-log` 保留在 `1c46de26b`。可用空间从 `97654530048` bytes 增至 `105598951424` bytes。

## 边界

本次没有新增产品裁定，只做了 A4 审计。没有运行原生 UI、真实模型／Provider、默认应用数据或真实凭证／Keychain／TCC；没有推送、合并 main、写 GitHub 或开 PR。父票 86 只追加了 Comments。
