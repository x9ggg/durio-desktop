# 96 fresh merger：提交

## 结论

96 已并入 `int/p2-git-86` 并**技术关闭**（State closed，Resolution `completed（技术关闭，待用户接受）`）。八条验收都有保存下来的自动证据，RED、GREEN、CRAP 和变异结果齐全；并入后在 INT 上经 heavy.sh 跑完整 `pnpm check`，exit 0。P2 场景 4、5、6 自动通过。

## 集成身份

- 起始 INT `a45751dce72af5fd70421fab493a85e50ed85c3e`，干净。
- 来源 `ticket/96-commit`／`86c05ad5c6fde0fa06a9eac15def53b4f090a86a`（交付文档提交）。产品提交 `5b1bd7d66105718b26a8acd56e3ffd26313ce4a0`（tree `00cc664a3f30bffc388c449aad5a214bfb7d7dfa`）。实现者已把 INT `a45751dce` 合入来源，合并提交为 `06a64d85e6639264a04b69be9aefa1387e1120bc`（tree `63e442f6bdf2bf3e6756e6add62c321c74e4fa9f`），所以来源已包含 INT tip，merger 不需要再合并。
- `git merge --ff-only` 把 INT 正常快进到 `86c05ad5c`，tree `3be27af1ada333fe8cb5fea691173a65745c0f15`。之后只追加记账提交。

## 检查：在 INT 重跑完整 `pnpm check`

合并提交的正常完整 hook（`EVIDENCE/96/merge-commit-2.log`，sha256 `5ee70c1e433ffb6e1c847f60831f3440cfadde7999baccfdb605b33b9c91ed34`）exit 0，stagedTree 为 `63e442f6b`。INT 快进后的 tree `3be27af1a` 与它不同，因为其后还有一笔交付文档提交（只改 `deliveries/86-p2-git/96/` 的五个文件），而这笔提交只跑了 hook 的文档检查。哈希不同，不能按 tree 复用，所以在 INT 上经 `scripts/agent-checks/heavy.sh pnpm check` 重跑。运行前可用空间约 99 GiB。

- 日志 `EVIDENCE/96/merger/int-full-check.log`，sha256 `c07d5aaadc10312e5e843c802cd22ae52f5b92a59c1ea98bd985f3daa7ed6580`；运行身份 `merger/int-full-check.identity`（HEAD `86c05ad5c`，tree `3be27af1a`）。
- 结果 exit 0：Rust **1243 passed／0 failed／26 既有 ignored**，desktop **518**、Gateway **48**、fixtures **145** 全部通过，协议、格式、文档、类型与 Clippy 通过。8 个 `git_panel::commit_tests::*` 与 3 个 CommitBox 视图用例都在其中，全部 ok。

## 关票审计

- RED／GREEN：9 份 RED（red-index、red-blank、red-outside、red-conflicts、red-identity、red-commit-view、red-warnings-view、red-unmerged-view、red-literal）的 receipt 都是 `TEST_FAILED`；对应的 GREEN 都是 `PASS`。`green-conflicts` 是 `COMPILE_ERROR`，原样保留不计，有效 GREEN 是 `green-conflicts-2`。A5 所列的原生满足行为（hook 失败、强制签名失败、审阅状态不变、未保存缓冲不入提交）只有 GREEN，裁定理由记在票 Comments。
- CRAP：`changed-functions-final.json` 中 17 个变更函数，`atOrAboveTen` 和 `metricRowsMissing` 都为空，最高 `index_arguments` 9.0027。dryer 0.8 无候选（`EVIDENCE/96/dryer-final.txt`）。
- 变异（`mutation-summary.json` 共 43 项，逐项读取了原件）：
  - **41 KILLED**：每项都有 receipt，`comparison-result.json` 的 `verdict` 也都是 `KILLED`，0 项不一致。
  - **2 SURVIVED，判为等价，成立**：`git_read/panel.rs` 第 89、93 行 `add_file(..., false)` 改成 `true`。git2 0.21.0 的 `Config::add_file` 把 `force` 原样传给 `git_config_add_file_ondisk`；libgit2 中 `force` 只在同一 `ConfigLevel` 已经有文件时决定是否替换。`commit_identity` 每次新建空的 `Config::new()`，Global 和 Local 各只添加一次，从不重复同一级别，所以 true 和 false 行为相同，没有可观察的差异可供测试杀死。
  - **5 个无 receipt 的 overlay 结果不计，成立**：mutator overlay 自报的 KILLED 没有 receipt（wrapper-failure），不计为 K；同一位置（gitCommitView.ts 第 16、23、27、30 行）已由隔离 worker 重跑，得到有效 K（ts16、ts23、ts27a／b、ts30）。
  - **eof 一处未运行，理由成立**：`git_panel.rs` 中 `supervisor.input(exec_id, input(&record.action), true)` 的 `true`，在基线 `ff5eeda2e` 的 `supervisor.input(exec_id, vec![], true)` 里已有，逐字相同，属于票 93 的 stdin 收束，不是本票变更的 token。本行变更的部分 `input(&record.action)` 已被 r280-input 杀死；把它改成 false 会让 git 一直等 stdin，只会超时，形成不了有效证据。
  - 本票其余变更函数没有变异点的原因：`arguments`／`index_arguments` 只改了参数类型和传递（新增的 `Commit` 分支删掉后 match 不穷尽，无法编译）；`GitCommitBox`、`CommitFiles`、`ReviewPanel` 是薄 TSX 接线，CC≤2，与 97 等先例相同，逻辑已经抽到 `gitCommitView` 并被变异覆盖。
  - `mutation-applicability.json`：变异时的源码等于产品提交，43 个变异点所在的函数在合并后字节不变。
- 历史失败如实保留：`product-commit-1.log`（`literalInput.test.ts` 发现提交信息 textarea 未关闭文本替换，已按 RED／GREEN 修复）；`merge-commit.log` 中 `run_manager::tests::services::when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it` 失败一次（1110 passed／1 failed，`exitCode 101`）。实现者把它归因于 `free_port` 端口竞态，代码未改，原样重试通过；本次 INT 运行中该用例也通过。**根因未经证实，不当作已修复**，只作为历史失败记录。

## 场景

- 4：自动通过（外部部分暂存后只提交已暂存部分，工作区余量保留，提交信息原样）。
- 5：自动通过（提交后待审阅状态不变；提交的是磁盘版本，未保存草稿保留；CommitBox 提示待审阅数量并列出未保存清单）。
- 6：自动通过（缺身份时派发前拒绝并给出指引；hook 失败和强制签名失败时显示原始输出，index 不变，记录为失败）。
- 场景定义与 p2.md「结果」表未改。

## 原件保全与回收

来源树的 ignored 原件已复制到 `/Users/nineofour/Durio-artifacts/p2-git-86/96/merger/ignored-originals/`：`.metrics/` 3 份、`apps/desktop/src-tauri/gen/` 4 份、213 份 profraw，共 220 份文件，约 4.5 MiB，没有符号链接。逐文件 sha256 写入 `merger/ignored-originals.sha256`，回读比对 0 处不一致。`target/`、`node_modules/` 和 `sidecars/` 属于构建缓存或依赖，不作原件保留；LCOV 与覆盖运行原件已在 `EVIDENCE/96/coverage-*`。

来源树 tracked／untracked 都为空，内容已在 INT 中；lsof 只看到 merger 自己的 shell，没有其他进程占用。随后用正常的 `git worktree remove` 删除，没有使用 force；分支保留在 `86c05ad5c`。可用空间从 `106332155904` bytes 增至 `113997119488` bytes。

## 下游与边界

- `ReviewPanel` 不再接收 `editor` 属性，CommitBox 从 `buffers.state.tabs` 读取未保存标签；99、100 合入时保留这条接线。
- 99（89、95、96）与 100（92、94、96）的前置已全部满足。97 第八条「游离 HEAD 时可以提交」现在可以补自动用例。
- 本次没有新增产品裁定，自主裁定 A1–A5 沿用票 Comments。没有运行原生 UI、真实模型／Provider、默认应用数据区或真实凭证／Keychain／签名身份／TCC；没有推送、合并 main、写 GitHub 或开 PR。父票 86 只追加 Comments。
