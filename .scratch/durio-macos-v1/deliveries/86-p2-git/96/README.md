# 96：提交

实现分支 `ticket/96-commit`，起点 `ff5eeda2e6e283b605885abf4fb831d229b44023`。提交与合入记录见文末「提交」。原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/96/`（下文记作 `EVIDENCE/`）。每个 evidence 目录含计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)，自主裁定 A1–A5 写在[票 96 的 Comments](../../../issues/96-commit.md#comments)。

## 实现

- 协议 `GitPanelAction::Commit { message }`，生成的 TS 只多这一个变体。提交复用票 93 的 GitPanel 两段式记录、真实执行监督器与 Seatbelt 边界：`git commit --cleanup=verbatim -F -`，提交信息经 stdin 原样传入。没有 `--no-verify`、amend 或「生成提交信息」入口。
- 派发前预检（不写意图记录、不拉起 git）：`git_read::commit_scope` 扫描整个 Repository 的 index，范围外的已暂存内容／冲突（含重命名旧路径）引导打开仓库根，Workspace 内冲突引导先标记已解决；Workspace 内没有已暂存内容、提交信息为空白时拒绝；`git_read::commit_identity` 读取边界内 git 实际使用的生成账户配置与仓库配置，缺 user.name／user.email 时给出设置指引。
- 前端 `gitCommitView`（纯视图）与薄组件 `GitCommitBox`：列出将提交的已暂存文件、待审阅数量提示、未保存缓冲清单、「只提交磁盘版本」说明、必填信息；请求走既有 `followGitPanel`，成功或失败都刷新状态与历史，失败显示 git 原始输出。

## 逐项验收

| 票 96 条目 | 自动证据（`EVIDENCE/`） |
| --- | --- |
| 提交内容恰好是 index；外部部分暂存只提交已暂存部分，工作区余下修改仍在（场景 4） | `committing_preserves_partial_staging_and_the_users_verbatim_message`：red-index → green-index |
| 提交前列出将提交的文件；index 为空不能提交；信息必填并原样成为提交信息 | 视图 `CommitBox lists only staged files and submits the untouched required message`（red-commit-view → green-commit-view）；宿主 `blank_messages_and_empty_indexes_are_refused_before_any_operation_is_recorded`（red-blank → green-blank）；原样信息（多行、引号、非 ASCII、注释行与空白）见 green-index |
| 含待审阅文件可提交、提示数量、提交后审阅状态不变（场景 5） | 视图 `CommitBox warns about pending review and unsaved buffers…`（red-warnings-view → green-warnings-view）；宿主 `committing_pending_review_files_keeps_their_review_and_leaves_unsaved_buffers_out`（green-native-behaviors，A5 无 RED） |
| 未保存缓冲列出清单；提交内容是磁盘版本（场景 5） | 同上两条：视图列清单与说明；宿主提交内容为磁盘／index 版本，核心库草稿保留 |
| 缺作者姓名或邮箱时派发前拒绝并指引，仓库不变 | `a_missing_author_identity_is_refused_with_guidance_before_dispatch`：red-identity（边界内 git 推断身份 exit 0 提交）→ green-identity；补空白身份步骤后见 green-commit-tests-2 |
| hook 失败、强制签名失败：原始输出、index 不变、记录为失败（场景 6） | `hook_and_signing_failures_keep_the_index_and_record_gits_raw_output`（green-native-behaviors，A5 无 RED）；视图失败通知含原始输出见 green-commit-view 所在测试文件 |
| 成功提交的结果带 SHA；状态与历史随即刷新 | green-index 核对持久结果 `after.head` 为新 SHA 与状态回读；视图 `a CommitBox request uses the existing recorded operation flow and refreshes…` |
| 不提供 `--no-verify`、amend、生成提交信息 | 协议只有 `message`；视图测试断言 action 恰为 `{kind, message}`；hook 用例证明 hook 照常运行 |
| A1：范围外已暂存／冲突拒绝并引导仓库根；根目录继续 | `staged_content_outside_the_workspace_sends_the_commit_to_the_repository_root`（red-outside → green-outside，经 `root_to_open` 打开仓库根后同一提交成功）、`unresolved_conflicts_are_refused_before_dispatch_and_outside_ones_point_to_the_root`（red-conflicts → green-conflicts-2）、`a_staged_rename_from_outside_the_workspace_also_needs_the_repository_root`；视图 red-unmerged-view → green-unmerged-view |

本票只证明 P2 场景 4、5、6 的自动切片，不宣告 P2「Git 操作面」行通过。

## 检查与度量

- 有效 RED（均为 TEST_FAILED 且命中预期断言，非编译／超时）：宿主 red-index、red-blank、red-outside、red-conflicts、red-identity；视图 red-commit-view、red-warnings-view、red-unmerged-view；源级字面输入检查 red-literal。对应 GREEN 见同名 green-*（green-conflicts 首次为编译失败，保留，有效 GREEN 为 green-conflicts-2）。合并 INT 后 coverage-rust-final（git_panel:: 39 例，含 97 分支用例）与 coverage-ts-final 均 PASS。
- CRAP（合并后 LCOV，[changed-functions-final.json](changed-functions-final.json)，以 INT `a45751dce` 为比较基）：17 个变更函数全部 <10，最高 `index_arguments` 9.0027（合入 97 分支动作后的分派）、`dispatch` 9.0、`commit_scope` 9.0。薄 TSX 组件无覆盖但 CC≤2，CRAP≤6。
- dryer 0.8：变更产品文件与测试均无候选（dryer-final.txt）。
- 变异（[mutation-summary.json](mutation-summary.json)）：43 个候选，41 KILLED（TS 23、Rust 18），每个均有 receipt 与 `check:evidence compare` 的 KILLED；2 个存活为 `git2::Config::add_file` 的 force 标志，新建空 Config 上各级只添加一次，替换与否行为相同，判为等价。mutator overlay 的 5 个历史 TS 结果无 receipt，记为无效不计；`supervisor.input(..., true)` 的 eof 标志与基线逐字相同且只能超时，未运行，理由同文件。[mutation-applicability.json](mutation-applicability.json) 证明变异时的源码等于产品提交，且被变异函数在合并后字节不变。
- 正常完整 hook：产品提交与合并提交均经 heavy.sh 跑完整 `pnpm check` 通过（product-commit-2.log：desktop 506、Gateway 48、fixtures 145、Rust 1096／0 failed；merge-commit-2.log：desktop 518、Gateway 48、fixtures 145、Rust 1111／0 failed）。提交 tree 均等于 hook 前冻结的暂存 tree。
- 历史失败保留：product-commit-1.log（`literalInput.test.ts` 发现提交信息未关闭文本替换，已按 RED/GREEN 修复）；merge-commit.log（与本票无关的 `free_port` 端口竞态 `when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it`，未改代码原样重试通过）。

## 提交

| 提交 | 说明 |
| --- | --- |
| `5b1bd7d66105718b26a8acd56e3ffd26313ce4a0`（tree `00cc664a3f30bffc388c449aad5a214bfb7d7dfa`） | 产品提交，正常完整 hook |
| `06a64d85e6639264a04b69be9aefa1387e1120bc`（tree `63e442f6bdf2bf3e6756e6add62c321c74e4fa9f`） | 合入 INT `a45751dce72af5fd70421fab493a85e50ed85c3e`，正常完整 hook |

之后只有本目录与票据的文档提交。合并冲突的取舍见 ACTIONS；下游注意：`ReviewPanel` 不再接收 `editor`，CommitBox 从 `buffers.state.tabs` 取未保存标签。

## 限制

未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC；强制签名用例使用仓库内配置的失败签名程序。未推送、未写 INT／main、未写 GitHub。
