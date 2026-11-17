# 99：标记已解决、继续与中止

实现分支 `ticket/99-resolve-continue-and-abort`，起点 INT `0c3accb688570636978a00422878446ccfc9e2f9`。原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/99/`（下称 `EVIDENCE/`）；每个 evidence 目录含计划、Git 身份、输入前后哈希、原始 stdout／stderr 与回执。行动与理由见 [ACTIONS.md](ACTIONS.md)，自主裁定 A1–A7 写在[票 99 的 Comments](../../../issues/99-resolve-continue-and-abort.md#comments)。

## 实现

- 协议：`GitPanelAction::{MarkResolved{path}, Continue, Abort}`，只读 `GitInProgress { operation, mergeMessage, continueUnavailable, abortUnavailable }`，Tauri 命令 `git_in_progress`。全部沿用票 93 的两段式记录、真实执行监督器与 Seatbelt 边界。
- 宿主：标记＝`git add -- <path>`（只接受当前 Workspace 内仍未解决的冲突，删除同样暂存）；继续＝`<rebase|cherry-pick|revert> --continue`（无 `--`，面板非交互环境接受 git 准备好的信息）；中止＝`<op> --abort`，执行期间持有写入归属。继续／中止的可用性由同一组纯函数判定，查询与派发前预检共用；继续按整个 Repository 的未合并条目门控（票 95 边界）。merge 经 CommitBox 完成：预填 MERGE_MSG 去注释行，解决结果等于 HEAD 时也可提交。
- 前端：`gitOperationView`（继续／中止及原因、中止确认文案）、`markerConfirm`（磁盘文本仍有冲突标记时先确认，复用票 89 `conflictView`）、冲突行「标记为已解决」与待审阅提示、`followGitPanel` 的通用确认（`ask`/`continue`）、继续与中止后按磁盘核对缓冲；薄组件 `GitOperationBar`、`GitConfirmDialog`。

## 逐项验收

| 票 99 条目 | 自动证据（`EVIDENCE/`） |
| --- | --- |
| 标记即暂存，删除同样适用；仍含冲突标记先警告、确认后才执行（场景 11） | 宿主 `marking_resolved_stages_files_and_deletions_and_committing_the_prepared_message_completes_the_merge`（red-mark → green-mark／green-host-5）；视图 `marking resolved warns about remaining conflict markers and needs an explicit confirmation`、`the marker check reads the text on disk…`（red-view → green-view-4） |
| 仍待审阅时可以标记，只提示不阻塞 | 视图 `conflict rows offer marking resolved and only hint when the file still awaits review`（red-view → green-view-4） |
| merge 冲突全部解决后 CommitBox 预填合并信息，提交即完成合并 | 宿主同第一行（双亲提交、信息为 git 准备的去注释信息）与 `a_merge_resolved_to_the_current_version_is_still_completed_by_committing`（red-merge-empty → green-host-4/5）；视图 `during a merge CommitBox offers git’s prepared message…`（red-commit-view-2 → green-commit-view-4） |
| rebase／cherry-pick／revert「继续」非交互并接受 git 的信息；继续后新冲突如实回到冲突呈现 | `continuing_a_rebase_accepts_gits_messages_and_a_later_conflict_returns_to_the_conflict_view`、`continuing_a_cherry_pick_or_a_revert_commits_with_gits_prepared_message`（red-continue-abort → green-host-5）；视图 `continuing runs at once and rechecks the files git changed` |
| 仍有未解决冲突时「继续」不可用并说明 | `continuing_is_unavailable_until_every_conflict_in_the_repository_is_resolved`（子目录 Workspace 已无冲突、范围外仍有时照样拒绝；red-continue-gate → green-host-3/5）；视图 `an in-progress operation offers continue and abort and shows why…` |
| 「中止」需确认并写明后果；确认后回到开始前（场景 11） | 视图 `aborting names what will be lost, runs nothing when cancelled and aborts once after confirmation`；宿主 `aborting_returns_the_repository_to_before_the_operation_and_drops_the_resolutions`（merge 与 rebase，HEAD／index／工作文件逐项相同） |
| 未收束写入 Run 时「中止」不可用并说明；执行期间持有写入归属；不自动建检查点（场景 8 中止部分） | `aborting_is_unavailable_while_a_write_run_is_unsettled_and_holds_write_ownership_while_git_runs`（Agent 持有归属、停止未决两种原因）、`aborting_holds_the_workspace_write_ownership_until_git_has_finished`（真实 reference-transaction 闸门；red-abort-ownership → green-host-5）；检查点行数不变见中止用例 |
| 继续与中止留下两段式记录；文件变化按外部修改规则进入编辑器与审阅 | 宿主用例回读 `records()`：每步意图与结果俱在，被拒的不登记；视图：继续与中止结束后先刷新再 `moved`（编辑器按磁盘核对，沿用 97 的路径），审阅沿用文件监听与刷新 |

覆盖 P2 场景 8 的「中止」部分与场景 11 的标记警告、继续、中止部分（块级动作由 89 已通过）。本票不宣告 P2「Git 操作面」行通过。

## 检查与度量

- 有效 RED（均为 TEST_FAILED 且命中预期断言）：red-mark、red-continue-abort（5 例）、red-abort-ownership、red-continue-gate、red-merge-empty、red-view（6 例）、red-commit-view-2、red-log-names。继续／中止的 RED 用只去掉被测行为的源（`git_panel.red-a.rs`／`red-b.rs`）取得，实现原样保存为 `git_panel.impl.rs`，换回后 `cmp` 一致。不计的失败：red-commit-view（TypeError）、green-host／green-host-2（子目录 Workspace 的 Seatbelt 边界，见 ACTIONS 的 Attack the Premise）、coverage-rust-2（无关 94 历史用例 `object not found`，原样重跑通过）。
- CRAP（coverage-rust-3、coverage-ts-2、coverage-protocol 的实测 LCOV；`crapper-final.txt`，[changed-functions-final.json](changed-functions-final.json)）：41 个变更函数全部 <10，最高 `gitOperationView` 9.0；合并后改写的 `actionText` 为 1.0（`crapper-merged-log-view.txt`）。薄组件 CC≤2。
- dryer 0.8（`dryer-final.txt`）：本票变更函数无候选；涉及变更文件的两条（`showPanel`、`CommitFiles`）是基线已有且未改的函数。
- 变异（[mutation-summary.json](mutation-summary.json)）：80 个候选，74 KILLED（每个有 receipt 与 `check:evidence compare` 的 KILLED），4 等价（`?? ''`／`|| ''` 两处；cherry-pick 与 revert 子命令互换两处，git 共用 sequencer，见 `sequencer-equivalence.log`），2 个语法无效不计。
- 正常完整 hook：产品提交与合并提交均经 heavy.sh 跑完整 `pnpm check` 通过，提交 tree 等于 hook 前冻结的暂存 tree（`product-commit-1.log`、`merge-commit-1.log`）。

## 提交

| 提交 | 说明 |
| --- | --- |
| `99c8ccc21c413485f567560282a95ccde1c13e01`（tree `177ec7239a2d8eb7271533cb6c66a47b3ba75497`） | 产品提交，正常完整 hook |
| `01caa266ba5fceed6814848a154f8f08d40d9b5d`（tree `1cff61860cab6fc4cc021ee9e0e115787fd098f7`） | 合入 INT `a05b065ab82257b4714cb5aed170a48431a46797`，正常完整 hook |

之后只有本目录与票据的文档提交。

## 限制与下游注意

- 子目录 Workspace（仓库根在上级）时，面板命令在 Seatbelt 下读不到上级仓库，标记／继续／中止需打开仓库根执行（与 93／96 同一边界）；继续的全仓库门控照样生效。
- 票 100 的提交历史 durio 标记只由面板 Commit 记录得出；继续（rebase／cherry-pick／revert）产生的提交目前不带面板标记，未在本票改动。
- 未运行原生 UI、真实模型／Provider、默认应用数据区、真实 Keychain／签名身份／TCC。未推送、未写 INT／main、未写 GitHub。
