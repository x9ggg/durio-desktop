# 十五场景证据索引（协调草稿）

来源：票 41 Answer、规格 86 Testing Decisions、P2 清单 Git 操作面。此索引不修改场景定义或 P2 结果。只有组合所需证据完整才可将一整场景写为通过。

| 场景 | 责任切片 | 当前结论 | 证据 |
| --- | --- | --- | --- |
| 1 已暂存与未暂存并存及各自 diff 标签 | 90 | 自动通过 | [90 真实部分暂存、三版本读取与比较标签](90/MERGER.md)，INT 148 passed／1 原有 ignored＋76 passed |
| 2 宿主状态及 diff 不执行 hook/filter/fsmonitor | 88、90 | 自动通过 | [88 状态哨兵](88/MERGER.md)与 [90 真实 Diff 哨兵及 index 不变](90/MERGER.md)；当前 INT 聚焦回归通过 |
| 3 读取失败带原因且不显示旧状态 | 88 | 自动通过 | [88 宿主损坏元数据与视图失败清空](88/MERGER.md)，并入后 35/35＋13/13 GREEN |
| 4 部分暂存后仅提交 index，工作区余量保留 | 93、96 | 自动通过 | [93真实部分暂存、显式整文件动作与INT回归](93/MERGER.md)；[96 实现交付逐项绑定](96/README.md)与[集成记录](96/MERGER.md)：外部部分暂存后只提交已暂存部分、工作区余量与原样多行／非 ASCII 信息保留（`committing_preserves_partial_staging_and_the_users_verbatim_message`）；均在 INT 完整 `pnpm check` 中通过 |
| 5 提交不改变待审阅，不含未保存缓冲 | 96 | 自动通过 | [96 实现交付逐项绑定](96/README.md)与[集成记录](96/MERGER.md)：含待审阅文件提交后审阅状态不变、提交内容为磁盘版本且未保存草稿保留（`committing_pending_review_files_keeps_their_review_and_leaves_unsaved_buffers_out`），CommitBox 提示待审阅数量并列未保存清单（视图 `CommitBox warns about pending review and unsaved buffers…`）；均在 INT 完整 `pnpm check` 中通过 |
| 6 hook/身份/签名失败，原始输出/index/记录 | 87、96 | 自动通过 | [87 环境与缺身份项如实保留](87/MERGER.md)；[96 实现交付逐项绑定](96/README.md)与[集成记录](96/MERGER.md)：缺姓名／邮箱派发前拒绝并指引、仓库不变（`a_missing_author_identity_is_refused_with_guidance_before_dispatch`）；hook 失败与强制签名失败显示 git 原始输出、index 不变、记录为失败（`hook_and_signing_failures_keep_the_index_and_record_gits_raw_output`）；均在 INT 完整 `pnpm check` 中通过；[评审修复](review-fixes/README.md)／[集成](review-fixes/MERGER.md)（P-4，41 Q9）：缺身份仍派发前拒绝、git 不运行，同时每次拒绝各留一条「未启动」失败记录并带指引（同一用例，`red-p4`→`green-p4`），INT `e38975556` 完整 `pnpm check` 通过 |
| 7 创建分支保留未提交内容，切换被拒列阻塞文件 | 97 | 自动通过 | [97 实现交付逐项绑定](97/README.md)与[集成记录](97/MERGER.md)：真实仓库创建分支后工作区与 index 逐字不变（`creating_a_branch_switches_from_head_and_carries_uncommitted_work_exactly`）；切换被 Git 拒绝时列出阻塞文件、工作区与 index 不变（`a_switch_that_would_overwrite_uncommitted_work_lists_the_blocking_files_and_changes_nothing`），界面只给「取消」「先去提交」；均在合并提交完整 `pnpm check` 及 INT `ed84a4585` 完整 `pnpm check` 中通过；97 已技术关闭；[评审修复](review-fixes/README.md)／[集成](review-fixes/MERGER.md)（S-H3）：BranchPicker 行的可用性由宿主与切换预检同一处给出（`branch_rows_say_why_they_cannot_be_chosen_with_the_same_rule_the_switch_precheck_uses`），INT `e38975556` 完整 `pnpm check` 通过 |
| 8 未收束写入 Run 时切换和中止被拒 | 97、99 | 自动通过 | [97 集成记录](97/MERGER.md)：Agent 持有写入归属、停止未决两种原因下切换不可用并说明，切换执行期间他人取不到归属（`switching_is_unavailable_while_an_agent_writes_and_holds_write_ownership_while_git_runs`、`switching_is_refused_while_a_stopped_run_has_unsettled_processes`）；[99 实现交付](99/README.md)与[集成记录](99/MERGER.md)：同两种原因下「中止」不可用并说明，中止执行期间持有写入归属直到 git 结束（真实 reference-transaction 闸门），不自动建检查点（`aborting_is_unavailable_while_a_write_run_is_unsettled_and_holds_write_ownership_while_git_runs`、`aborting_holds_the_workspace_write_ownership_until_git_has_finished`）；均在 INT 完整 `pnpm check` 中通过；[评审修复](review-fixes/README.md)／[集成](review-fixes/MERGER.md)（P-2）补上规格指定接缝 ②：真实脚本化写入 Run 运行中切换与中止被拒并说明原因、不登记，写入者收束后两者成功（`run_manager::tests::git_log::a_scripted_run_writing_the_workspace_keeps_switching_and_aborting_unavailable_until_it_settles`；拒绝部分首跑即通过，记为回归证据非 RED，`p2-e2e`→`p2-e2e-2`），INT `e38975556` 完整 `pnpm check` 通过 |
| 9 切换后缓冲/审阅刷新，另一 HEAD 恢复明示/冲突暂缓 | 91、97 | 自动通过 | [91 捕获位置、HEAD/分支差异预检、文件冲突暂缓](91/MERGER.md)，两侧 125 passed／1 原有 ignored＋7 passed；[97 集成记录](97/MERGER.md)：真实切换后文件更新、批次与检查点不变、审阅读到新磁盘版本（`switching_branches_updates_files_keeps_unrelated_work_and_preserves_batches`），切换后干净缓冲重载、脏缓冲进入冲突（`green-switch-buffers`／`green-panel-switch-flow`）；合并提交完整 `pnpm check` 通过 |
| 10 merge/rebase 冲突含无标记类型 | 95 | 自动通过 | [95 真实 merge/rebase、二进制与删除／修改、七种阶段类型、外部中止／完成](95/MERGER.md)；INT 27宿主＋22视图全部通过 |
| 11 块级动作、标记警告、继续、中止 | 89、99 | 自动通过 | [89 块级动作与残留标记查询](89/MERGER.md)；[99 实现交付](99/README.md)与[集成记录](99/MERGER.md)：标记即暂存（删除同样适用），磁盘文本仍含冲突标记时先警告、确认后才执行（宿主 `marking_resolved_stages_files_and_deletions_and_committing_the_prepared_message_completes_the_merge`，视图 `marking resolved warns about remaining conflict markers and needs an explicit confirmation`）；rebase／cherry-pick／revert 非交互继续、继续后再冲突如实回到冲突呈现（`continuing_a_rebase_accepts_gits_messages_and_a_later_conflict_returns_to_the_conflict_view`、`continuing_a_cherry_pick_or_a_revert_commits_with_gits_prepared_message`），merge 经 CommitBox 完成；中止需确认并写明后果，确认后 HEAD／index／工作文件逐项回到开始前（`aborting_returns_the_repository_to_before_the_operation_and_drops_the_resolutions`）；均在 INT 完整 `pnpm check` 中通过。RED 过程偏差 R1 与子目录 Workspace 限制见集成记录；[评审修复](review-fixes/README.md)／[集成](review-fixes/MERGER.md)（P-1）后子目录 Workspace 的标记／继续／中止由宿主判为不可用并引导打开仓库根，99 子目录继续用例改为打开仓库根后断言可继续，INT `e38975556` 完整 `pnpm check` 通过 |
| 12 辅助解决产出待审阅，可拒绝恢复，实际请求四项约定 | 98 | 自动通过 | [98 实现交付逐项绑定](98/README.md)与[集成后检查](98/MERGER.md)：真实 Gateway／Pi／中继／假上游的实际 system 指示含不暂存、不继续、不提交、不中止；Run 写入进入待审阅批次（基线为带标记磁盘版本），整批拒绝后逐字恢复标记，index／MERGE_HEAD 不变；INT 完整 `pnpm check` 中 `conflict_resolution_*` 全部通过。不验证真实模型遵守 |
| 13 Run 提交/切换/改写效果及历史跳转 | 92、94、100 | 自动通过 | [92 真实 Run、对应 ToolCall 与 SHA](92/MERGER.md)，INT 339 passed／4 原有 ignored＋41 passed；[94 只读历史列表、文件与第一父 Diff](94/MERGER.md)，INT35宿主＋48视图PASS；[100 durio 标记与跳转](100/README.md)：真实脚本化 Run 提交、切分支、改写历史后，由 SHA 查到对应 Run 与 ToolCall，面板与终端提交不带标记（`run_commits_carry_durio_marks_back_to_their_tool_calls_and_the_log_merges_panel_operations`），视图跳转选中 Run／Task 并聚焦 ToolCall；[集成记录](100/MERGER.md)，均在 INT 完整 `pnpm check` 中通过 |
| 14 并发面板提交归属不确定及快照失败未采集 | 92、100 | 自动通过 | [92 前后快照失败带原因且保留真实工具结果](92/MERGER.md)及终端交叠归属；[100 面板并发归属](100/README.md)：ToolCall 进行中由面板真实提交，该 ToolCall 的 Git 效果标「归属不确定」、面板提交不带标记、之后的 ToolCall 恢复确定（`a_panel_commit_during_a_tool_call_makes_its_git_effects_uncertain_and_leaves_the_commit_unmarked`），结果没能记下的面板操作之后仍不确定；限制 A4（收束 pending 时交叠不延长）见[集成记录](100/MERGER.md)；均在 INT 完整 `pnpm check` 中通过 |
| 15 普通 Run 实际系统指示 Git 约定 | 87 | 自动通过 | [87 集成稳定 GREEN](87/MERGER.md)：真实 Gateway／Pi／中继／假上游捕获的实际请求含 Task 范围 Git 约定；不验证真实模型遵守情况 |

## 当前结论一览（2026-11-18，评审修复并入后）

| 场景 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 结论 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 | 自动通过 |

15 个场景都有自动证据支持的通过结论，均为自动层面；12、15 不验证真实模型遵守约定，全部场景都没有原生 UI 验收。两轴评审已完成，需修复项经评审修复并入（INT `e38975556`，完整 `pnpm check` 通过）；P2「Git 操作面」行由用户判定，本索引不改 p2.md。

RED/GREEN/度量/变异/并入后检查是各票关闭条件；其中某项通过不替代本表的完整行为证据。

## 原生界面验收（2026-11-18，开发构建 `main` `fd6ab757a`）

| 场景 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 原生 | 通过 | 通过 | 通过 | 通过 | 通过 | 6a、6b 通过；缺身份未验证 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 | 通过 |

逐场景观察、未修的界面现象与限制见 [原生验收记录](native-20261118/README.md)。场景 12、15 仍只证明约定已送达。上表之前的「全部场景都没有原生 UI 验收」是当时的事实。
