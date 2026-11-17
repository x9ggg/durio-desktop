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

见下文「最终度量」，数值以最终合入 INT 后的重测为准。

## 限制

未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC；强制签名用例使用仓库内配置的失败签名程序。未推送、未写 INT／main、未写 GitHub。
