# a9928e98 最终独立复审确定缺陷修复（2026-11-09）

分支 `codex/p1-review-fix-a9928e98`，起点 `a9928e98`（与 INT 相同）。产品提交 `8b15659e29a5ec29d4aa9fa8de107d4a13b32914`（tree `ef1491da06efcd39efab1290c17f0607cf9a2fad`）。只在本 worktree 本地提交，没有碰 INT。未新增迁移，协议版本仍为 M40 / v11，app 协议与持久化格式都没有变化。

证据目录：[`.scratch/checks/review-fix-a9928e98/`](../../../checks/review-fix-a9928e98/)。Rust 检查一律在本树独立 `target`、`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`、`umask 022` 下，经全局重型锁执行。

## 共同错误前提（第 1、2 项）

错误前提：**存储层可以拿记录下来的字符串推断写入落点。** 实际被拿来推断的有四种：字面意图路径、脱敏后的目标、悬空链接本身，以及字面动作名 `"write"`。推断不出时，代码默认按窄处理，也就是当成「不写入」或「范围外」。

修复只立一个规则：**只在能说明真实落点时才登记或推断一个位置，说明不了就按整个根目录处理（保守）。** 这个规则由已有的 `exact_targets`（写入步缺目标即整根）和 `Writers::origin` 的子树匹配承担，没有新增判定点。

| 清单项 | 修复 | 位置 |
| --- | --- | --- |
| 1 · D1 = C-3 | 结果没能记下的文件树操作，所在目录用执行侧同一个 `project_files::real_dir` 解析，对象本身不跟随链接。解析不了时，按整根记为结果未知的用户写入。 | `project_files.rs` `real_dir`／`inside`；`store/review.rs` `intended` |
| 1 · D2 | 动作改为类型化的 `file_tools::StepOp`：登记用 `StepOp::of(..).name()`，读回用 `StepOp::parse`，动作名只出现在一处。认不出的动作按整根处理。真实目标含已知秘密（脱敏会改写路径）时**不登记目标**，于是按整根处理。 | `file_tools.rs` `StepOp`、`recorded_target`；`store/review.rs` `exact_targets`；`run_manager/files.rs` `begin_step` |
| 1 · C-2 | 路径上第一个解析不了的部分本身存在（悬空链接）时，不登记目标。真实位置读不到时也不再退回字面路径。 | `file_tools.rs` `recorded_target` |
| 2 · C-1 | `outcome` 为 `writeFailed` 的保存（Save 与 Save As 共用这个 tag）算作结果未知的用户写入（`recorded: false`），在范围内时为 `Mixed`，整批恢复因此暂缓。 | `store/review.rs` `user_saves` |

**与指令的一处差异，请协调者确认**：D2 的指令是「改用未脱敏的真实交出记录」。我没有把未脱敏的路径写进核心库，因为那样会把宿主已知的秘密落盘，违反「不把秘密写进日志」的规则。我的做法是：真实路径一旦含秘密就不登记目标，范围按整根算。这同样修掉了「判为范围外」的错误方向，而且是保守的，代价是这类罕见批次中的用户写入会变成 `Mixed` 并暂缓。如果协调者要求改为存未脱敏路径，改动只在 `recorded_target` 一处。

## 逐项对照

| # | 项 | RED | GREEN／固定 | 说明 |
| --- | --- | --- | --- | --- |
| 1 | 53/62 写入范围（D1、D2、C-2、C-3） | `01-red`：`a_file_tree_create_through_an_alias_with_an_unrecorded_outcome_holds_the_restore`（经别名新建的文件被删除，`exists` 断言失败）；`an_unknown_step_action_reaches_the_whole_root`（`left: Some(["/w/a"])`）；`a_step_target_is_recorded_only_where_it_is_the_real_location`（悬空链接登记为 `…/dangling`） | `02-green` | 实现后补了 `an_unrecorded_file_tree_operation_in_a_directory_that_is_gone_holds_the_whole_root`，覆盖整根回退（变异 m07）。 |
| 2 | C-1 保存半写失败 | `a_save_that_failed_halfway_on_a_pi_target_holds_the_restore`：整批恢复把半写内容写回 `a1\n` | `02-green` | 记录按编辑器 `recorded()` 的同一形状写入（`begin_save`／`end_save` 与协议 `SaveOutcome::WriteFailed` 的 JSON）。真实磁盘满无法稳定复现。 |
| 3 | A-1 持锁后早期失败 | `a_startup_failing_after_it_holds_the_data_area_still_expires_old_logs`：过期归档仍在 | `02-green` | `maintain_retention` 从 `start_in_account` 前移到 `launch_claimed` 开头，早于 `app_cache_dir`／`current_exe`。测试入口 `Host::start`／`start_with_home` 各调一次，保持原有用例语义。 |
| 4 | S3 清理遇错中止 | `a_file_pruning_cannot_handle_does_not_stop_the_other_archives`：`.log.3` 未清理 | `02-green` | 逐个文件记录错误（`eprintln`）后继续，最后返回第一个错误。原有「不跟随、不替换」用例不变。 |
| 5 | S1 base_url 类型化 | 重构，没有 RED | 固定：`s1-01-pin-before` 88/88 → `s1-02-pin-after` 88/88（model_service、model_settings、relay、model_policy） | 新增 `model_service::Endpoint`（解析一次，保留原文供展示）。解析点：设置保存 `check_base_url`、设置读出 `from_settings`、开发接缝 `from_env`／`environment_credential`、旧格式凭证的已存地址 `same_purpose_as`。`Upstream.base_url: String` 改为 `endpoint: Endpoint`。`model_settings.rs:111` 与 `relay.rs:850` 的 `expect` 已删除。钥匙串用途字符串、`model_settings` 表、Binding 的 `upstream_base_url` 与视图 `base_url` 都与原来逐字节相同，持久化格式没有变化。**行为差异**：无法解析的已存地址或环境地址，现在在选用时报不可用，不再等到发送时被拒。这只在数据损坏或开发接缝配错时出现，补了两项单测。 |
| 6 | S2 前端防御检查 | 重构 | 固定：`s2-01-pin-before` → `s2-02-pin-after`（重命名接受用例），`tsc` 通过 | 删除 `reviewView.ts` 的 `renameSource?.path !== change.from` 分支。 |
| 7 | S4 术语表 | 文档 | — | `GLOSSARY.md` 在「改动批次」之后新增「Agent 写入范围」「范围外改动（Outside Agent Reach）」「混合来源（Mixed Source）」三条。没有调用 domain-modeling：术语和含义都已由实现与复审确定，不需要再梳理。 |
| 8 | `RollingLog::write` CRAP | — | 新增 `a_record_that_would_overflow_the_log_rotates_it_first` | 拆出 `open_with_room`（轮转）和 `sync`（落盘）。`write` CC 5、覆盖 100%、CRAP 5.0。 |
| 9 | 53 已知限制补充 | 文档 | — | 在票 53 末尾追加一段，没有改动原文。 |
| 10 | services 测试的失败说明（协调者追加） | 不要求 | 由 hook 全量编译与运行覆盖 | `Asking::started` 失败时直接打印状态（含 `NotStarted{detail}`）和 `tool_call_records(..).output`，不再调用会 panic 的 `output()`。**这只是诊断改进，偶发失败的根因仍未确认**（见 `gateway-loss-flake/DIAGNOSIS.md`）。没有改产品代码。 |

## 质量

- **CRAP**（[crapper.txt](../../../checks/review-fix-a9928e98/quality/crapper.txt)，定向 `cargo llvm-cov`，386 项通过，见 `llvm-cov-2.log`）：变更函数最高 8.0（`exact_targets`、`ModelConfig::persist`），其余为 `StepOp::of`／`name` 7，`check_base_url` 7，`intended` 6.1，`forward` 6，`usable` 6，`user_saves` 5，`from_settings` 5，`RollingLog::write` 5，`open_with_room` 5，`prune` 4，`environment_credential` 3，`recorded_target` 3，`launch_claimed` 3，`Endpoint::*` ≤2。报告靠前的 `wait_quit_resources`、`hand_back` 等是未改动的函数，它们在本次过滤覆盖下是 0%，属于口径问题。
- **Dryer**（[dryer.txt](../../../checks/review-fix-a9928e98/quality/dryer.txt)，阈值 0.8）：只有一个候选，是 `reviewView.ts` 中 `changeText` 与 `refusalText` 两个既有、未改动的 switch 文案映射。它们分属不同枚举，结构相似但不是重复逻辑，没有处理。
- **Mutator**（手工变异，在 scratchpad 的 APFS 克隆中执行（无 `.git`、独立 target），每个变异体恢复原字节后 `touch`，结束时与本树源码逐字节一致；[目录](../../../checks/review-fix-a9928e98/mutation/)，含 `mutants.py`）：基线 `01-baseline` PASS，117 项通过。第一次基线 `00-baseline` 是 RUNNER_ERROR：克隆中没有 Gateway 运行环境，`host::tests` 的通配命中了不相关的 Gateway 用例。之后把通配收窄到本次用例，第一次结果原样保留。**11/11 KILLED**：
  - 经 `check:evidence compare` 判定 KILLED 的 9 个：m01 悬空检查、m02 脱敏检查、m03 未知动作跳过、m05 去掉 `writeFailed`、m06 字面父目录、m07 无整根回退、m08 去掉提前清理、m09 清理遇错即停、m12 永不轮转。m12 第一次 compare 写错了诊断串，判为 INVALID，报告保留为 `m12-never-rotate.report-1-diagnostic-mismatch.json`；改为实际的 `NotFound`（归档不存在，即没有轮转）后判为 KILLED。
  - 被既有用例杀死、runner 判 RUNNER_ERROR（失败用例不在 expectedTests 内）的 2 个：m10（Endpoint 不去掉末尾斜杠）被 `an_environment_credential_is_bound_to_the_address_set_when_it_is_read`、`saving_without_a_credential_keeps_the_one_already_in_the_keychain`、`an_old_run_receives_a_rotated_credential_only_when_both_addresses_reach_the_same_route` 杀死；m11（`same_purpose_as` 恒真）被 `saving_without_a_credential_keeps_the_one_already_in_the_keychain` 杀死。原始输出在对应目录。

## 普通 hook

- 第 1 次（[日志](hook-1-docs-fail.log)）：文档检查 FAIL，没有运行任何测试。原因是 `GLOSSARY.md` 末尾多一个空行，这个空行在 `a9928e98` 中已经存在，本次因修改该文件而被选中检查。用 `pnpm docs:format GLOSSARY.md` 去掉后重新提交。
- 第 2 次（[日志](hook-2-pass.log)）：`{"status":"PASS","checks":"pnpm check","exitCode":0}`。协议、格式、文档、类型、Clippy 全部通过。Rust 合计 1117 通过／0 失败／26 ignored（Desktop 985／22 ignored，比 INT 的 1106／974 多出本次新增的 11 项）；前端 421、Gateway 48、脚本夹具 136 全部通过。

## 限制与未决

- D2 采用「含秘密则不登记目标、按整根算」，没有存未脱敏的路径（见上文，待协调者确认）。
- 第 1 项按复审时的磁盘解析目录：如果从操作到复审之间别名目录被改指向别处，解析结果会随之改变。这个窗口需要「结果没能记下」和「别名被改」两个条件同时成立。更彻底的做法是在登记意图时记下真实路径，但那样要改记录内容，本轮没有做。
- C-1 的 RED 用的是合成的保存记录（与编辑器写入的记录形状相同），没有真实地制造磁盘满。
- 第 10 项只改善失败说明，偶发失败的根因仍未确认。
- 未做原生 Tauri 走查。可选 smell（O1–O8）和可选建议（S-1～S-5）按指令都没有改。
