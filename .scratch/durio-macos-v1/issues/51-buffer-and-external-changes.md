# 51：保护脏缓冲与外部修改

ID: 51
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 76 最终重跑原生步骤 1–8 全部通过后再次本地关闭）
Assignee: none
Blocked by: 48, 50
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，以及 WebKit 文本检查改写另存为路径后的重开、76 最终重跑原生核验后的再次关闭；保留原关闭、重开、修复与复审历史；未同步远端）
Implementation commits: 5a57ba8f（宿主＋协议＋界面：监听、核对、另存为、保存意图与结果记录、草稿与恢复、两种未保存门控）、d511238f（提示语气、并排比较、变异补测；最终代码）；记录 ce2a19e1；合并 caed4949、合并树检查记录 8b8f8ab8（集成分支快进至此）；重开修复 17f1f7cc9b65d686f88c97b2b32553e64daf1ac5（恢复／另存为／监听入口补测，删除无用草稿删除返回值）
Updated: 2026-11-09（76 最终重跑在签名 A 上原生步骤 1–8 全部通过，重开条件满足，再次本地关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 处理外部修改／删除、监听失步、未保存门控及异常退出后的缓冲恢复。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[50：打开、编辑并保存文件](50-edit-and-save.md)。

## Acceptance criteria

- [ ] 文件外部变化时重新核对版本：干净缓冲可重载，脏缓冲保留两边内容并提供比较、替换或另存，外部删除后仍保留未保存标签内容。
- [ ] 监听事件丢失、合并或重新连接触发重扫与重新同步提示；不以未收到事件证明磁盘没有变化，也不据事件猜测写入归属。
- [ ] 发送任务与可协调的宿主覆盖写入分别执行已定未保存门控；用户未选择时不自动保存、丢弃或超时替其选择。
- [ ] 强制退出后可恢复当期要求的未保存缓冲及其磁盘版本依据；恢复内容不自动覆盖新磁盘内容，材料损坏或缺失明确显示。
- [ ] 自动覆盖外部修改／删除、脏缓冲门控和事件缺口，并验证异常退出后的恢复与冲突；保存决定和实际落盘结果分别记录。

## Scope and verification

只补 P1 的缓冲保护与恢复场景，不扩成完整草稿管理或跨项目恢复界面。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 22](22-project-workbench.md)、[票 9](09-file-git-recovery.md)、[票 19](19-storage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-03，本地提交、未推送；待整合核对）

实施者：Claude Code implementer 子 agent（`ub-mode`），worktree `/Users/nineofour/.codex/worktrees/durio-p1-t51/Durio-desktop`，分支 `codex/p1-51-buffer-and-external-changes`，基线 `a14d164f`。只用隔离 HOME、合成项目目录与临时数据区；未调用真实模型、未读写 Keychain／凭证、未调整 TCC／证书／签名；未推送、未写 GitHub。交付材料：[deliveries/51-buffer-and-external-changes](../deliveries/51-buffer-and-external-changes/README.md)。父票 47 未改。

**提交：** `5a57ba8f`（hook `pnpm check` 第三次通过：第一次 clippy `result_large_err`，第二次无关的 `gateway::tests::the_log_writer_finishes_once_both_streams_close` 在负载 ~18 下失败，见 `checks/hook-commit-a-1..3.txt`）、`d511238f`（最终代码，hook 一次通过，`checks/hook-commit-b-1.txt`；输入为暂存树，工作区另有未跟踪的交付材料）。

### 实现

| 部分                 | 内容                                                                                                                                                                                                                                                                                                                                                                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 宿主 `file_watch.rs` | notify 8.2.1（crates.io，FSEvents 后端）递归监听当前 Workspace。信号只有「核对这些路径」与「全部重新同步」：系统丢事件（Rescan）、根目录变化、监听报错、说不出路径的事件、监听（重新）开始都要求重新同步。换 Workspace 先停旧监听；建立失败为「监听不可用」                                                                                                                                                  |
| 宿主 `editor.rs`     | `check`：按路径重新解析并读取，给出此刻的版本／已删除／指向别处／读不到，只读；`save_as`：上级目录须已存在、目标须在 Workspace 内且不在禁区，`O_EXCL` 新建，不覆盖；保存与另存为先登记意图、写后记录实际结果，意图登记失败不写（`FileRefusal::NotRecorded`），结果记不下保持未知                                                                                                                             |
| 宿主 `buffers.rs`    | 草稿存取与恢复（材料按摘要核对，损坏不恢复内容，读取失败为错误）；发送门控决定的登记；`before_overwrite`：目标有草稿时登记、通知 UI、无超时等待「保存并继续／放弃我的修改／让 durio 先写」，写入方放弃等待记为撤回并通知 UI，登记失败不放行                                                                                                                                                                  |
| 核心库迁移           | 新增 1 条（`-- 票 51：`）：`buffer_draft`（每 Workspace 每真实路径一份，含依据版本、编码、行尾、内容与摘要）、`buffer_decision`（sendTask／hostWrite、选择、文件与依据、可选 Run）、`file_save`（意图与结果分开，结果可为空＝未知）                                                                                                                                                                          |
| 协议                 | 新增 `CheckFile`、`DiskState`、`SaveAs`、`SaveAsOutcome`、`FileWatchEvent`、`ResyncCause`、`WatchState`、`BufferDraft`、`RecoveredDraft`、`DraftContent`、`GateChoice`、`GateFile`、`GateDecision`、`BufferGateEvent`、`BufferGateRequest` 与事件名 `EVENT_FILE_WATCH`、`EVENT_BUFFER_GATE`；修改 `SaveFile`（加 `decision`）、`FileRefusal`（加 `NotRecorded`）                                             |
| Tauri 命令           | `check_files`、`save_file_as`、`watch_workspace`、`put_draft`、`drop_draft`、`recover_drafts`、`record_gate_decision`、`answer_buffer_gate`                                                                                                                                                                                                                                                                  |
| 界面                 | 控制器（`editorView.ts`）：事件命中的标签按真实读取核对，干净缓冲静默重载，脏缓冲标出并三选（比较／用磁盘版本替换／另存为），删除保留内容并可原位重建或另存；重新同步时核对全部标签；保存中或依据已变的标签不采用旧核对，保存后再核对；草稿 400 ms 去抖；恢复标签为「未保存的恢复内容」；发送门控（全部保存／逐文件另存为／只用磁盘版／取消）与宿主写入门控对话。编辑器控制器提升到工作台，Composer 经它发送 |

### 验收逐项

| 验收条目                                                                                             | 结论                                                 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ---------------------------------------------------------------------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 外部变化重新核对版本：干净缓冲重载，脏缓冲保留两边并可比较、替换或另存，外部删除后保留内容         | 已证明                                               | 宿主 `a_check_reports_what_the_disk_holds_now_and_never_writes`、`a_check_through_a_link…`、`a_check_aimed_at_control_data…`、`save_as_*`、`a_file_deleted_on_disk_can_be_recreated…`；前端 `a clean tab changed on disk…`、`a dirty tab changed on disk…`、`a file deleted on disk…`、`compare reads the disk version…`、`replacing with the disk version…`、`save as never overwrites…`、`save as moves the buffer…`；实机 51-02～08、51-17～19                               |
| 2 事件丢失／合并／重连触发重扫与重新同步提示；不以无事件证明未变，不据事件猜写入者                   | 已证明（真实丢事件未实机触发）                       | `file_watch::tests` 四项事件映射＋三项真实 FSEvents（开始即重新同步、换 Workspace 重启并停旧监听、停止后无信号、建立失败为不可用）；前端 `a resync checks every open tab…`、`only tabs at or under the changed paths…`、`a check answered while the tab is saving…`、`a check answer that arrives after…`、提示文本「来源未知」；保存仍由宿主按版本核对（票 50 用例）。实机 51-01                                                                                               |
| 3 发送任务与可协调的宿主覆盖写入分别执行门控；不自动保存、丢弃或超时代选                             | 部分：发送门控已实机证明；宿主写入门控只有自动化证据 | 宿主 `a_host_write_over_an_unsaved_buffer_waits_for_the_user_without_a_timeout`（暂停时钟推进 24 小时）、`answers_that_do_not_belong…`、`a_host_write_that_stops_waiting…`、`a_host_write_gate_that_cannot_be_recorded…`、`a_host_write_over_clean_files…`；手工变异②KILLED；前端发送门控 6 项与宿主门控 4 项；实机 51-09～11。当前构建没有可协调的宿主写入者，对话框未在 WebView 中出现（首个调用方为票 61／63）                                                               |
| 4 强制退出后恢复缓冲及其依据版本；恢复不覆盖新磁盘内容；材料损坏或缺失明确显示                       | 已证明                                               | 宿主 `an_unsaved_buffer_survives_a_forced_exit…`（子进程以 SIGKILL 结束自己）、`a_recovered_draft_shows_a_newer_or_deleted_disk…`、`damaged_recovery_material…`、`recovery_material_that_cannot_be_read…`、`a_draft_that_cannot_be_saved_is_reported`；前端 `after a forced exit, drafts come back…`、`damaged or unreadable recovery material is shown…`；实机 `kill -9` 后 51-13～15，`desktop/run1-after-kill-records.txt` 与 `run2-after-recovery-disk.txt`（磁盘哈希不变） |
| 5 自动覆盖外部修改／删除、门控、事件缺口，验证异常退出后的恢复与冲突；保存决定与实际落盘结果分别记录 | 已证明                                               | 上列用例；`every_save_records_its_intent_and_then_what_actually_reached_the_disk`、`a_save_whose_intent_cannot_be_recorded_writes_nothing`（手工变异①KILLED）、`a_result_that_cannot_be_recorded_stays_unknown…`、`a_send_decision_is_recorded_apart_from_what_its_saves_actually_wrote`、`store::buffers::tests::a_host_write_decision_names_the_run…`；实机核心库记录 `desktop/run3-after-quit-records.txt`                                                                   |

RED／GREEN、crapper、dryer、mutator 与手工变异的结论见交付 README；`checks/red-host` 为无效运行（计划错误＋桩上挂起），有效 RED 为 `checks/red-host-2`、`checks/red-ts`。

### 未覆盖与缺口

- **宿主写入门控的实机对话**：等第一个可协调写入者（票 61 受管写入、票 63 恢复）接入后验证。接入方式：写入前 `host.buffers.before_overwrite(workspace_id, Some(run_id), &targets).await`，`Ok(None)` 无未保存缓冲；`Ok(Some(Save|Discard))` 时 UI 已保存或已重载；`Ok(Some(WriteFirst))` 缓冲保留，写后由监听标出；`Err` 不写。Run 进入「用户处理未保存缓冲」等待态由票 58／61 表达。
- **真实 FSEvents 丢事件**：不可控触发，只有合成事件证据。Workspace 外的只读标签不在监听范围，只在重新同步与保存时核对。
- **草稿**：去抖 400 ms 内的编辑在强制退出时会丢；草稿总量 200 MB／保留 30 天（票 23）未实施；⌘Q 正常退出不询问并保留草稿，下次启动恢复（退出协调属票 73）。
- **门控与 Run 的关联**：发送门控的决定在 Run 受理前登记，不带 Run 身份；与 Turn／上下文快照的绑定属票 60。Provider 原生写入的「未协调写入」记录与混合来源标示属票 62；用户保存记录（`file_save`）可供 62 判断「含你的修改」。
- **界面**：外部重载后 Monaco 沿用原滚动位置；全键盘与 VoiceOver 走查未做。
- 未运行：Tier A 稳定签名构建（票 74）。无待授权事项。

## Closeout record（2026-11-03，本地关闭）

- 整合：合并提交 `caed4949`（迁移第 15 条；票 53 升级用例统一撤除第 12–15 条后重做），集成分支快进至 `8b8f8ab8`；合并提交 pre-commit `pnpm check` 一次 PASS，见 `deliveries/51-buffer-and-external-changes/checks/merge-1/pre-commit.txt`。
- 协调者核对：验收 1、2、4、5 有宿主／控制器测试与实机观察（20 张截图、`kill -9` 后恢复与磁盘哈希核对）；第 3 项两种门控均在产品代码中执行——发送门控实机证明，宿主覆盖写入门控以宿主测试（暂停时钟 24 小时仍等待）、控制器测试与被杀手工变异证明。协调者 TS CRAP 扫描（`deliveries/p1-coordinator/metrics-sweep-1/`）中本票新函数均 < 10。
- 交接而非缺口：当前构建尚无会调用 `Buffers::before_overwrite` 的宿主写入者；把受管 write／edit 与恢复写入接入该门控、并在原生 WebView 中观察门控对话框，登记为[票 61](61-pi-coding-tools.md)与[票 63](63-checkpoint-restore.md)的交接；发送门控与 Turn 的绑定交[票 60](60-turn-context-snapshots.md)；退出协调交票 73。
- 保留：首个无效 RED（`checks/red-host`）、hook 失败、26 处 TS 等价变异、真实 FSEvents 丢事件仅合成证据、草稿 400 ms 窗口与容量／保留期未实现、Monaco 滚动位置等事实原样保留。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 50 交接（协调者登记）：⌘Q／关窗不检查未保存缓冲、无缓冲草稿与重启恢复；外部修改监听、脏缓冲三选、另存为、外部删除后的重建；核对与写入间无 OS 文件锁，此间外部写入须由本票监听发现。
- 2026-11-03：前置 48、50 均已关闭，认领实施；本票分支 `codex/p1-51-buffer-and-external-changes`。未推送、未写 GitHub。
- 2026-11-03：实施提交 `5a57ba8f`、`d511238f`（最终代码，hook `pnpm check` 通过）；记录见 Delivery record。State 保持 open，待协调者整合核对；未推送、未写 GitHub。
- 2026-11-03：合入集成分支 `codex/p1-remaining`（含票 50、53、54、69、55），合并提交 `caed4949`。票 69（第 13 条）、票 55（第 14 条）的迁移保持原位原文；本票迁移移到其后，最终为 `MIGRATIONS` 第 15 条（升级后 `user_version` 为 15）。票 53 的升级用例 `store::batches::tests::upgrading_the_previous_core_store_keeps_its_runs_and_makes_up_no_baseline` 采用集成分支的写法（按「-- 票 53：」定位，显式撤掉其后各迁移的表与列），再加撤 `file_save`、`buffer_decision`、`buffer_draft`，升级时第 12–15 条依次重做；其余升级用例按序号前缀或迁移注释定位，不受影响。`main.rs` 协议导入取并集，本票的阻塞命令 `check_files`／`save_file_as`／`watch_workspace`／`recover_drafts` 改用集成分支的 `off_main`（行为不变）；`App.tsx` 同时保留 `useEditor` 与 `ModelServicePanel`；`Cargo.lock` 自动合并，只多出 notify 8.2.1 及其依赖，`--locked` 构建通过；`pnpm protocol:gen` 无额外改动。合并 pre-commit `pnpm check` 一次 PASS（cargo desktop 338 通过／9 忽略，desktop 152、gateway 24、fixtures 36），见 [checks/merge-1](../deliveries/51-buffer-and-external-changes/checks/merge-1/pre-commit.txt)。
- 2026-11-03：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

- 2026-11-06：候选 `1d17fb81` 的有效基线运行后，旧用例允许恢复草稿的混合换行标志由 false 变成 true，也允许监听器在仅 Workspace id 或仅根路径相同时跳过重建。对照目录 `deliveries/p1-coordinator/mutator-sweep-1/checks/manual-50-51-resume1-valid/`（原始材料当前保存在独立 sweep worktree），报告 `buffers-205-false_to_true-1.report.json` 和 `file_watch-50-and_to_or-1.report.json` 均为 SURVIVED。复核各自真实入口与可达性；相邻票 50 重开，按原依赖推进。 原交付与 Closeout 保留。补测通过且整合核对后再关闭。

- 2026-11-06：50 再次本地关闭后，按依赖认领修复。7 个存活及 3 个真杀抽样已冻结在 `70c82114`（集成 `a0b5bd0e`）；逐点依据见[原始对照](../deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/50-51-manual.md)。
- 2026-11-09：协调者重开（此前全部 Closeout record、接受记录与证据保留不改）。缺陷：编辑器的「另存为路径」「文件路径」输入框（`EditorPanel.tsx`）是普通 `<input>`，没有关闭 WebKit 文本检查。WKWebView 会按 macOS「智能引号和破折号」设置，在用户逐键键入时把 `--` 替换成破折号、把直引号替换成弯引号，另存为的目标路径会被改写。这与 76 Tier A 运行中命中[64](64-interactive-terminal.md)终端命令输入框的是同一根因。修复：`7c6fdd20`（分支 `codex/p1-repair64-smart-dash`，`1664d014` 已以 `--no-ff` 并入 INT，合并 `0ecbe7ad`），所有字面量输入改为展开共享的 `LITERAL`（`apps/desktop/src/literalInput.ts`：`autoCapitalize="off" autoCorrect="off" spellCheck={false}`），并新增扫描测试 `literalInput.test.ts`：`apps/desktop/src/*.tsx` 中每个非复选框的 `<input>`／`<textarea>` 都必须展开 `LITERAL` 或写明 `spellCheck={false}`，否则须列入自然语言白名单。RED `03-red`、GREEN `04-green`，手工变异 17/17 KILLED，提交 hook desktop 423、gateway 48、脚本 142、Rust 1122/0/26 通过（[交付说明](../deliveries/repair64-smart-dash-2026-11-09/README.md)、[整合记录](../integrations/repair64-smart-dash-2026-11-09/README.md)）。WebKit 的替换本身无法在单测中复现。继续条件：最终候选重新冻结、重签后完整重跑 76 时，完成交付说明中的原生核验步骤 7、8 并通过，再核对关闭。认领已清除。未推送、未写 GitHub。

## Reopened repair delivery（2026-11-06，本地提交、待整合）

Codex implementer 在 `codex/p1-fix-51-sweep`、独立树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-51-sweep/Durio-desktop` 从固定 `59bef0148fc3189129a661533e177ef9785439c9` 推进；代码提交 `17f1f7cc9b65d686f88c97b2b32553e64daf1ac5`。详情及逐项原始证据见 [repair-sweep-1/RESULT.md](../deliveries/51-buffer-and-external-changes/repair-sweep-1/RESULT.md)，操作记录见 [LOG.md](../deliveries/51-buffer-and-external-changes/repair-sweep-1/LOG.md)。State 保持 open，Assignee 保留，待协调者整合复核；未推送或写 GitHub，未改其他票、README／SYNC 或父规格。

原七个存活中的五处行为变异已由正常宿主入口断言有效杀死；`drop_draft` 的两个仅返回值变异仍为原 SURVIVED，按 ub-mode 删除无人使用的布尔值与丢弃映射，公开 Buffers／Tauri 仍为 `Result<()>`。删除失败、幂等删除和恢复材料保留先在原实现上固定行为后再清理。原产品在新行为用例上即 PASS，不制造产品缺陷 RED。没有新增迁移，没有协议／跨进程接口变化；内部 `CoreStore::drop_draft` 返回值变为 unit。

| 验收条目                                   | 本轮结论与证据                                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 外部变化、冲突与另存为                   | 补强已证明：`a_draft_opened_through_a_link_keeps_its_path_and_target_when_the_link_moves` 经真实打开／草稿／恢复区分 symlink 路径与原目标，改向后保留缓冲并报告 Retargeted；`save_as_classifies_an_image_header_like_opening_the_written_file` 核对字节、签名分类与版本。最终 `checks/manual-2/` 三份对应 compare 为 KILLED。                                                             |
| 2 监听跟随当前 Workspace 与重新同步        | 补强已证明：`reopening_a_replaced_directory_watches_its_new_workspace_identity_at_the_same_path` 经真实 Workbench 登记、目录替换与 FSEvents 核对新身份；`following_the_same_workspace_again_does_not_restart_and_switching_restarts_with_a_resync` 每步核对 Started。`&&` 改为逻辑或 及两处 `== → !=` 三份手工 compare 均 KILLED，该行实际工具复跑 3/3 KILLED。真实丢事件未新增原生证据。 |
| 3 两种未保存门控、不自动选择               | 既有自动回归通过：最终相关 66 项及完整 hook 包含发送与宿主覆盖写入门控；未改门控产品行为。当前构建的原生门控界面未重跑，不扩大历史原生证据的适用范围。                                                                                                                                                                                                                                    |
| 4 异常退出恢复、依据与材料错误             | 补强已证明：`a_draft_restores_the_normalized_buffer_line_endings_and_keeps_its_encoding` 固定规范化 LF／CRLF、BOM 编码、mixed_eol=false 和原版本，磁盘不变；上述 symlink 用例保留原路径／目标；标准自有子进程强退恢复、损坏／不可读材料等现有宿主用例在最终 66 项与完整 hook 中通过。未执行原生 app 强退。                                                                                |
| 5 自动回归、恢复与冲突、决定和结果分开记录 | 本轮相关自动回归通过：`manual-2/final` 66/66 PASS，七份有效手工 KILLED（原五处行为加监听两处相等比较）；145 个输入恢复后与基线哈希一致。新增删除失败用例证明错误不吞、草稿仍可恢复；原保存意图／实际结果记录回归通过。详见 `restoration-and-comparisons.json` 及最终 hook 原始输出。                                                                                                      |

工具首轮另发现监听根路径比较变异存活：旧汇总允许重复 Started 与漏发 Started 抵消；保持产品逻辑，改为每次 follow 后即时核对，最终手工与实际工具都杀死。初始 6 KILLED／1 SURVIVED 输出保留。crapper 对本轮改动函数与测试 CC ≤ 2，在缺新 Rust 插桩报告时按 0% 覆盖保守计 CRAP 上界 ≤ 6；未声称该覆盖率为实测。dryer 阈值 0.8 只报告两处未改动的 version helper 重复，新／改动函数无候选；未借此扩成其他票重构。

代码提交的第二次 hook 完整 `pnpm check` PASS（宿主 695 passed／15 默认 ignored，前端 320、Gateway 48、工具夹具 106）；原始输出 `repair-sweep-1/checks/pre-commit-code-2.txt`，输入暂存树 `0dbc37cb8dc65692ddc6ab6af56013ef076439cb`。首次 hook 的未改动 Gateway 收束断言失败保留在 `pre-commit-code.txt`，失败后 PID 已不存在、聚焦复跑 PASS；未证明根因，未改 Gateway。收尾一个本树 `sleep 60` 夹具在逐 PID 身份复核前自然退出，未发清理信号，最终孤儿审计为 0。

本轮没有启动原生应用、触碰默认开发数据区或真实模型／凭证／Keychain／签名／TCC；签名分类样例不证明图片体解码，规范化草稿样例不替代本轮 Monaco／WebView 观察。原生、系统面板、真实事件丢失、完整草稿管理等既有适用限制继续保留；本轮无待授权操作。

## Closeout record（2026-11-06，重开后再次本地关闭）

修复提交 `17f1f7cc` 和证据交付 `f4006884` 经合并 `fd60f000` 进入集成，核对记录为 `a92b22cd`。五项验收沿用原生观察并补充受影响的宿主入口自动证据。[修复报告](../deliveries/51-buffer-and-external-changes/repair-sweep-1/RESULT.md)。

- 原 7 个存活中的 5 个行为差异均由有效断言捕获。另 2 个只改变所有调用方都丢弃的 `drop_draft` 返回值；保留原 SURVIVED，并删除了冗余返回值。对监听的两个同位点比较另加了逐次观察，最终 7 份手工 compare 全部 KILLED。
- 首次代码 hook 的 Gateway 退出断言失败，原始日志保留；该进程已退出，定向用例通过，同一暂存树的完整重试通过，根因未证明。合并 hook 的完整 `pnpm check` 通过，包括 desktop Rust 698 项通过、15 项默认忽略。没有迁移、协议或现有 UI 行为变化。[合并证据](../deliveries/51-buffer-and-external-changes/checks/merge-repair-20261106-1/RESULT.md)。

## Workspace owner regression（2026-11-06，重新打开）

73退出准备发现旧标签在切换Workspace后仍使用当前Workspace身份写入和删除草稿。协调者在未修改的集成9a7e产品、原有普通关闭入口再次取得精确有效RED：[证据与范围](../deliveries/51-buffer-and-external-changes/workspace-owner-20261106/README.md)。这是51的缓冲保护与恢复缺口，当前重新打开；原接受、关闭及全部证据保留。后续由fresh implementer修复明确归属及相关在途窗口，验证真实持久化/恢复；不自动切Workspace、不放宽外部文件写入保护、不新增跨项目恢复界面。73完成前须核对修复交叉。

## Closeout record（2026-11-07，Workspace草稿归属修复）

修复代码 `0ac2dbd645e5f958e030666a19ed5a14617d460f`、来源候选 `6c57712f00d85c6a5511920d9d30f32230c7ef32` 经 fresh merger 正常FF进入集成；核对记录 `02d27359ed764c26fc08996c66e3cec4d9e19ffc`。协调者回读实际分支、clean状态、六份源与代码检查树、独立报告及源树保留后，按本轮50–75技术交付授权再次本地closed/completed，清除认领。前置48、50仍已关闭，父47正文及18行验收不变。

新缓冲在打开/恢复时固定Workspace owner；迟到打开、恢复、保存、另存、改名和门控按选择代数与buffer generation/文件身份核对。切换Workspace不把旧草稿写入或删除到新Workspace；当前内容和新revision不被旧回包覆盖。保存旧Workspace文件仍由宿主当前root保护，不自动切换、静默保存/丢弃或扩展跨项目恢复界面。

| 验收适用范围             | 本轮依据                                                                                                                                                                    |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 外部版本、删除与冲突保护 | 原宿主实现/真实FSEvents证据保持；最终Buffers 19、Editor 39相关回归及完整hook覆盖，owner/身份变化的控制器回归补充迟到核对与另存保护。                                        |
| 监听失步与重同步         | 没有修改生产监听或宿主版本核对，复用仍适用的既有真实事件与合成失步证据；未把本轮自动回归称为新增实机丢事件观察。                                                            |
| 发送与宿主覆盖门控       | 当前Workspace归属、异步选择失效、同路径新buffer及逐文件等待重验经真实控制器入口RED/GREEN；不匹配时不代选、不放行。                                                          |
| 草稿持久化与恢复         | pinned Node实际followEditor的put/drop请求交给真实Buffers/CoreStore，释放并重开后w1仅恢复最新保留内容、丢弃不复活、w2无外来草稿、磁盘不变；inactive save仍OutsideWorkspace。 |
| 自动验证与实际落盘事实   | 最终Node353/48/106与正常平台完整Rust923 PASS/0 FAIL/25 ignored，类型/协议/格式/Clippy通过；实际保存成功与采用迟到回包分开报告。                                             |

[修复结果](../deliveries/51-buffer-and-external-changes/workspace-owner-20261106/repair/RESULT.md)、[质量与复用](../deliveries/51-buffer-and-external-changes/workspace-owner-20261106/repair/QUALITY.md)及[独立整合核对](../deliveries/51-buffer-and-external-changes/workspace-owner-20261106/merge-20261107-1/RESULT.md)保留所有真实RED、首FAIL/INCOMPLETE、旧SURVIVED、两次共享平台缓存污染及正确平台重建后的完整hook。实际CRAP全文件最高9.6、本轮最高9.3；dryer 0.8无候选，当前有限自动15K与手工17个适用点均有对应范围，未宣称全文件375候选全部执行。

这次跨层证据是合成临时数据上的真实请求顺序回放与库重开，没有启动完整Host/Tauri/WebView；原生历史按未变边界复用，不冒称新原生观察。73仍须按[交叉清单](../deliveries/51-buffer-and-external-changes/workspace-owner-20261106/repair/INTEGRATION-73.md)整合draftTask与close/quit屏障并验证改变部分；本票关闭不代替73/Tier A/P1验收。旧原生、事件失步、容量/保留期及400ms窗口等历史限制保留。未读写真实默认data/cache、真实凭证/Keychain、签名/TCC或真实模型；未推送、合并主线、写GitHub。

## Model identity regression（2026-11-07，重新打开）

73的模型边界检查发现同路径clean关闭/重开在一次模型同步前完成时，generation1被重复使用，旧模型可能被当作新buffer模型。原Node两项有效失败与作用域见[模型身份回归](../deliveries/51-buffer-and-external-changes/model-identity-20261107/README.md)。fresh实现者先在当前集成源重现，再修复模型身份与迟到回调；未声称原生React时序已验收。原owner修复和Closeout完整保留，本缺口不取消其仍适用的通过结果。

## Closeout record（2026-11-07，模型生命周期身份修复）

产品提交 `b59a254dcf991c16483cfde7345e537ea5a0080f`、完整来源 `2847f584c16ae495067d942389e8accb0c233bde` 经 fresh merger 正常 FF 进入集成。协调者已读实际产品差异、真实 Binding 接线用例及原始失败；独立整合核对确认九个产品／测试文件、71个当前检查输入、42份receipt／126份raw与30份最终compare一致，旧22900个档案条目及父47不变。来源与集成均clean，前置48／50已关闭，据本轮50–75技术交付授权再次本地closed／completed。见[修复结果](../deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/RESULT.md)、[质量范围](../deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/QUALITY.md)及[独立整合审计](../deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/merge-audit-20261107/merge.json)。

同一控制器内的新开、重载、恢复、改名及另存模型使用不复用的generation；旧模型的loaded／edited／snapshot／selection不能初始化、保存、持久化或丢弃同路径新缓冲。保存后草稿删除与磁盘核对的迟到返回也绑定原Tab，保留实际文本、行尾、Workspace owner与既有revision语义。原产品上的合并状态close/reopen、旧回调／快照／选区、关闭丢弃及保存完成等待窗口均有有效RED，最终受影响回归和完整检查通过。

正常提交hook第32轮完整`pnpm check`通过：前端367／Gateway48／工具夹具125；Rust923 passed、0 failed、25 ignored（desktop791 passed／21 ignored），协议、格式、类型和Clippy通过。实际覆盖率对应的检查函数CRAP最高9.6，dryer 0.8无候选；所选实际mutator19点与额外11个接口条件均经严格compare有效K，未把未选扫描范围、早期存活或超时外推为全杀。FF没有相关源、配置或环境变化，整合复用这些检查。

最初正常hook的pnpm工作区元数据拒绝、随后缺固定Codex资产导致7个夹具失败及次生chmod失败均保留。私有offline安装和本地catalog资产复制后才有完整通过；安装未保存包／shim／元数据完整before摘要，不补造比较证据。早期12轮九个超时运行原本无完成receipt，逐PID确认后的回收不追认K；其余已完成receipt/raw仍相符。未新增真实React／Monaco／WebView／原生退出验收，没有真实模型或凭证操作。

[73交叉清单](../deliveries/51-buffer-and-external-changes/model-identity-20261107/repair/INTEGRATION-73.md)仍须由73在其最终源上合并草稿串行队列、flush与退出屏障并验证；这不改变73当前open。72默认开发区自动启动事故影响未知、历史两份INVALID原始哈希不符及旧native binary覆盖限制继续保留。父47／76不关闭，18行验收不变；未推送、未合主线、未写GitHub。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 6：未持久脏状态门控及退出承诺前保留持久草稿。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

[Spec 6 修复交付](../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/RESULT.md) 固定产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9`，包含首修 `12face33b36b69d2ce7449d6bd435d62522ba4f2`。真实在途 Pi file-write 和真实 Restore 在原产品可覆盖去抖尚未落库的新脏缓冲；修复后使用现有门控，重叠 Workspace 的不同 owner 不会被错误当作无脏缓冲。真实写入归属、基线和授权等待后再次核对：新脏状态会重新执行既定门控，保存后仅重捕尚未封存的基线。退出草稿的取消与持久证明见同一交付和 73。原始失败、相关质量和完整普通 hook 证据已保留；真实 file-write 和 Restore 的脏缓冲门控已进入集成候选，复用固定产品的正确平台组合检查。该次整合时 q2 仍待隔离原生补验。见[本地整合报告](../integrations/51-review-buffers-2026-11-07/README.md)。

## q2 隔离原生补验（2026-11-07）

[固定产品 `51298c75` 的 q2 原生档案](../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/OBSERVED.md)已本地整合。真实 Pi 通过合成 HTTPS 上游请求写入；同一份读回显示 SQLite 门控待选择、目标尚无草稿，磁盘仍是旧字节。门控比首个持久草稿修订早 202 ms。两条 `writeFirst` 决议后监督器实际交出，写入退出 `0`，磁盘变成 Agent 内容，Monaco 仍保留 `z` 并显示磁盘已改变。未记录实时模型 token，第二次门控的原因未判定。

本票保持 open，待受影响独立复审。原生观察范围、失败原件和合入核对见[整合报告](../integrations/51-review-buffers-2026-11-07/README.md)。

## 编辑器写入交接复审修复（2026-11-07）

受管 Pi write／edit 在实际写入结束前持有目标编辑器交接。宿主选择依然绑定具体未保存版本，等待用户选择时目标可编辑。测试覆盖 clean 回执后的真正派发、同路径重开、Workspace owner、保存与行尾、重挂和 IPC 异常。真实 Monaco 0.57 浏览器还证明跨文件重命名在任一目标保护时整组等待。

本地产品 `8301138226cbfc1a89b77c69ccbabf085e866073`。两个宿主 RED 已复现，最终宿主定向 20/20，正常完整 hook 通过。真实浏览器验证限 Monaco，原生 App 和真人 IME 未复测。修复已整合，保持 open，待独立复审。[整合与原始证据](../integrations/51-editor-handoff-2026-11-07/README.md)

真实 Tauri/WebView 长 IPC 待最终适用 74 候选原生核验。旧 q2 对应此前的交接。核验方案见[最小原生复核](../deliveries/51-63-editor-handoff-2026-11-07/NATIVE-PLAN.md)。

## 另存为目标与首次写前基线修复整合（2026-11-08）

另存为与原位重建会为实际目标取得写入交接。真实 Pi 占用目标时返回可重试的 Busy，保留源标签和草稿，独立目标仍可保存。定向证据覆盖实际 Node 编辑器入口和大小写别名。Tauri 回调与反向竞争中已打开异名分支未被本次覆盖命中。

产品 `453b7826271bbdd2a3210067ffb587c0bc2ee907` 与来源档案 `639afe5b` 已本地整合。沿用来源业务 RED、最终 4 项 GREEN 和普通产品 hook。当前保持 open，待受影响独立复审及适用的 51／63 最终原生长 IPC 核验。[整合报告](../integrations/51-53-61-save-as-target-2026-11-08/README.md)

2026-11-09：发布／捕获协调产品 `beab473c` 及归档 `13811a94` 已随 69 产品 `5bdf4c00` 快进进入 INT。非 `.scratch/` 字节和执行位与 `5bdf4c00` 一致，归档 59 项哈希复核匹配。该修复只证明半写内容不再进入扫描；扫描之后的用户新保存仍可能被归为 Agent 修改，这一残余 P1 待 53／62 实现者修复。本票保持 open。[整合记录](../integrations/69-53-admission-2026-11-09/README.md)

2026-11-09：53／62 批次来源与 Agent 写入范围修复（交付 `8cb9509b`）经合并提交 `c66b8f92` 进入 INT。合并后普通 hook 通过：Rust 1106／0／26 ignored，前端／Gateway／夹具 421／48／136。产品字节与执行位已核对。整批恢复把范围外改动作为保留项写入既有 `restore_item` 表的 JSON 结局列，不新增迁移。三条已知限制按协调者裁定不改：Terminal／shell 外部写入无法区分，毫秒窗口取保守判定，旧保存记录按请求路径。本票保持 open，待最终独立复审。[整合记录](../integrations/53-62-provenance-2026-11-09/README.md)

2026-11-09：a9928e98 最终复审缺陷修复整合。产品 `8b15659e` 与交付记录 `8b14d6d6` 从 INT `a9928e98` 快进进入 INT。非 `.scratch/` 字节与执行位与 `8b15659e` 一致，来源普通 hook PASS 按字节绑定复用：Rust 1117／0／26 ignored，前端／Gateway／夹具 421／48／136。与本票相关的是 C-1：写到一半失败的保存（`writeFailed`）算作结果未知的用户写入，在范围内时整批恢复暂缓。本票保持 open。[整合记录](../integrations/review-fix-a9928e98-2026-11-09/README.md) · [交付](../deliveries/review-fix-a9928e98-2026-11-09/README.md)

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                       | 适用证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 外部变化重核；脏缓冲保留两边；删除后保留标签               | 多轮交付用例；当前 hook；review-a9928e98 Spec 回归表 51:25–29 通过                                                                                                                                                                                                                                                                                                                                                                                                                       |
| 2 监听丢失、合并、重连触发重扫，不据事件猜归属               | 同上；当前 hook                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| 3 发送任务与宿主覆盖写入执行未保存门控                       | [编辑器交接](../integrations/51-editor-handoff-2026-11-07/README.md)、[另存为目标](../integrations/51-53-61-save-as-target-2026-11-08/README.md)、[发布／捕获协调](../integrations/69-53-admission-2026-11-09/README.md)；当前 hook。**原生（最终候选）**：[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md) normal-1 中 Monaco 脏标记 → Restore 真实门控（磁盘未变）→ 选「让 durio 先写，我的缓冲保留待合并」后缓冲保留 → 磁盘回到基线 → 缓冲可再编辑，四步 PASS |
| 4 强退后恢复未保存缓冲及其磁盘依据                           | 自动用例在当前 hook 通过；旧 q2 原生只绑定 `51298c75`，身份过时。验收项不要求原生，本轮没有对强退恢复做原生走查                                                                                                                                                                                                                                                                                                                                                                          |
| 5 自动覆盖外部修改、门控、事件缺口与异常退出；决定与落盘分记 | 当前 hook；原生 normal-1 回读中 `buffer_decision.choice=writeFirst` 与 `restore_item` 结局分列（`state-restored.json`）                                                                                                                                                                                                                                                                                                                                                                  |

- 票内继续条件「适用的 51／63 最终原生长 IPC 核验」已满足：N 为从最终候选 `78ce373d` 构建的未签名隔离测试壳，不是 Tier A 稳定签名，Tier A 上的复核属 74／76。
- 复审：[review-a9928e98](../deliveries/p1-coordinator/review-a9928e98-20261109/)、[review-8b14d6d6](../deliveries/p1-coordinator/review-8b14d6d6-20261109/)、[review-72438546](../deliveries/p1-coordinator/review-72438546-20261109/) 均报告 51 无回归。
- 残余（非阻塞）：Tauri 回调与反向竞争中已打开的异名分支未被覆盖命中；真人 IME 未测，验收不要求。
- 前置：48、50 已关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。

## Closeout record（2026-11-09，76 最终重跑原生核验后再次本地关闭）

重开原因是 WebKit 文本检查改写字面量输入，继续条件是在最终候选上重新冻结、重签并完整重跑 76 时通过原生步骤。该条件已满足：最终候选 INT `9c8d8c95`（产品字节与 `7c6fdd20` 一致）经 R3 final 冻结，并以 Apple Development（Team `4WSZ5T33CY`）签名为 A（CDHash `5dfe72ac…`）；在 A 上完整重跑 76 时，repair64 交付说明的原生步骤 1–8 全部通过。系统「智能引号和破折号」为默认开启，步骤 4 的对照证明替换当时确实生效，所以其余步骤有判别力。[64 原生核验](../deliveries/76-final-2026-11-09/repair64/README.md) · [76 最终重跑](../deliveries/76-final-2026-11-09/README.md) · [R3 final](../deliveries/r3-final-2026-11-09/README.md)

- 本票相关：步骤 7 在编辑器「另存为…」键入 `it's--a.txt` 并另存，Workspace 文件名字节为 `697427732d2d612e747874`（直引号 27、两个 2d）；在「文件路径」键入同名后「打开文件」，标签 `it's--a.txt` 打开且无错误（`step7-saveas-typed.png`、`step7-ls-bytes.txt`、`step7-open-by-path.png`）。另存为的目标路径按键入原样落盘。
- 当前字节上的 hook：R3 final 在 `9c8d8c95` 上用独立 `./target` 跑普通 hook `pnpm check`，exit 0（Rust 1122／0／26 ignored，desktop 423、gateway 48、scripts 142），见 [01-ordinary-hook](../deliveries/r3-final-2026-11-09/01-ordinary-hook/)。之后 INT 只快进了 `.scratch/` 证据（`82a69de1`、`9ebaf99f`），本次关票复用该结果，不重跑。
- 其余验收项沿用重开前最近一次 Closeout record 的逐项证据。重开后的产品改动只给字面量输入加上 `LITERAL` 属性和扫描测试，不涉及这些项。
- 显示观察（不阻塞，交用户决定）：产品的等宽字体把 ` --` 渲染得像粘连（空格看似消失），存储字节和输出字节都是原样，判断为字体连字问题，与智能替换无关。
- 本次关闭是 50–75 授权内的技术交付，不代表 P1 整体通过；47、76 不变。原关闭、重开、首次失败与证据保留。[整合记录](../integrations/76-final-2026-11-09/README.md)。未推送、未合主线、未写 GitHub。
