# 票 63：独立版本与恢复记录边界（2026-11-06）

worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-63-sweep/Durio-desktop`，分支 `codex/p1-fix-63-sweep`，起点 `81d567df9ff66d88989f32e5e519c63c28eb76df`。本轮补确定性覆盖与修正口径证据，只增加 `cfg(test)` 写后接缝，生产构建不包含该接缝。票 59 仍 open；72 新守卫相容性交最终 merger。本轮不宣称整票 ready、接受或关闭。

## 实现与真实入口

沿用父票 47、领域 09 的版本绑定、恢复来源、旧接受失效与逐项真实结局契约。用既有 `review::tests::Fx` 建立临时 Workspace／合成应用数据区，经实际批次捕获、`Editor::save`、`Restore::restore` 创建文件和记录；用既有 SQL 接缝只放置临时记录的毫秒相等条件，观察经 `Review::batches`，不直接构造内部 Writes 或调用来源／接受判定私有函数。

新 `after_write` 接缝只在 `cfg(test)`：实际 put/remove 完成之后、读回判定之前调用。重命名场景先在闸口确认实际 put/remove 完成，再分别改变 old/new 任一侧，检查磁盘字节／不存在事实、Unknown 结局、持久 NothingRestored／Unknown 和归属不确定；没有绕过真实恢复路径。

变异范围只有 Review／Restore 合成用例，不创建 Gateway、监督器、shell 或 fork；pending collection 的 PID／命令只是临时库字段。没有模型、真实用户数据、真实 Keychain、签名、TCC 或原生应用操作。正常提交 hook 在未变异源码上按授权运行仓库原有受控进程集成检查，与变异范围分开。

## 五个同毫秒边界

原冻结材料：`deliveries/p1-coordinator/mutator-sweep-1/summary/resume-2/`。13 个 review.rs 归属位点中原 8 次具体失败保留，5 个存活补确定性覆盖。所有用例均在 `restore::tests`。

| 原位置 | 失效方式与可观察结果 | 用例 |
| --- | --- | --- |
| review.rs:474 `>= → >` | 后一批恢复写回旧批结果，即使内容相同、与捕获同毫秒，仍显示已恢复 | `a_same_millisecond_restore_is_visible_even_when_the_result_content_matches` |
| review.rs:497 `>= → >` | 与捕获同毫秒的保存不能丢出最近候选并另标归属不确定 | `a_same_millisecond_save_after_restore_keeps_its_known_source` |
| review.rs:498 `>= → >` | 与捕获同毫秒且内容改变的恢复仍说明此刻版本 | `a_same_millisecond_restore_explains_the_changed_current_version` |
| review.rs:499 `>= → >` | 捕获之后保存与恢复同毫秒，按既有规则优先保存来源 | `a_same_millisecond_save_and_restore_tie_prefers_the_user_save` |
| review.rs:523 `> → >=` | 旧接受与恢复同毫秒，存回旧内容仍待审阅，接受保留为历史 | `a_same_millisecond_acceptance_before_restore_stays_history` |

五个 canonical 均 KILLED：`checks/manual/supervision.jsonl.d/review-{474,497,498,499,523}-1.report.json`。499 另用相同回执的 `review-499-1.report-tie.json` 将诊断绑定到捕获之后的独立 tie 场景，原比较保留，未重跑测试。首基线、手工变异基线和恢复检查为 36／36 PASS；最终追加场景后为 38／38 PASS。

## 58 个剩余位点与追加补测

初批：restore.rs 39、store/restore.rs 17、host.rs 2，61 份基线／变异起止输出 SHA 全部一致；三个基线均 36 PASS，无超时、信号、TERM 或 BLOCKED。

| 文件 | 具体测试失败 | 原存活 | 编译无效 |
| --- | --- | --- | --- |
| restore.rs | 37 | 2 | 0 |
| store/restore.rs | 15 | 0 | 2 |
| host.rs | 0 | 0 | 2 |

四个编译无效为 store/restore.rs:253／254 布尔 match 模式变异的 E0004，以及 host.rs:259／260 tuple 索引变异的 Arc 类型不符。它们没有行为测试失败，不当作 KILLED。

两个原存活补测后均 canonical KILLED，原存活原样保留：

- 旧 restore.rs:503 `0 → 1`，当前 512：父目录在预检前已只读，整批 Held，先排序的可写文件也保持不动。`a_read_only_parent_holds_the_whole_batch_before_other_files_are_restored`；`checks/manual-followup-2/supervision.jsonl.d/restore-512-1.report.json`。
- 旧 restore.rs:559 `&& → ||`，当前 568：成功写入之后任一侧变化仍 Unknown，不冒充整批恢复。`a_successful_rename_write_is_unknown_when_either_path_changes_before_readback`；最终用例表结构的比较 `checks/manual-final-table/supervision.jsonl.d/restore-568-1.report.json`。

另抽样 stage 的修改时间与 store 的重命名投影，均 KILLED：`checks/manual-followup-2/supervision.jsonl.d/restore-{623,251}-1.report.json`。38 项基线和源码原字节恢复后的检查均 PASS；未机械重跑已适用结果。

总盘点在 `checks/final-site-summary.json`：71 个归属位点，67 个有实际失败证据（含适用复用），4 个编译无效，无未解释存活。原始初批在 `checks/site-matrix-initial-final.json`。

## 源码与证据适用性

`source-applicability.json` 保存初始四文件与 1d17fb81 的原字节相等核对，`review-frozen-reuse.json` 保存原输出 SHA。加入测试接缝后，`checks/site-map-after-probe.json` 映射全部 71 个旧位点，所有旧变异行原字节未改。原 36 用例源码保留为最终测试文件的精确前缀：`checks/coverage-before-readonly.rs.txt`；接缝默认空，新场景单独设置。最终未变异源码哈希：`checks/final-unmutated-source-3.json`。

新批次使用本树绝对热 target、CARGO_INCREMENTAL=0、timeout-factor 60、max-workers 1；实际预算为 `min(max(请求预算,180s),900s)`，逐次记录请求、实际预算和编译下限理由。监督器仅按后代链／启动时间核实自有 PID，逐 PID TERM，不使用组信号、KILL 或组探测。超时、信号、编译错误与实际测试失败分开。

## 检查、指标与首次无效运行

- 当前产品恢复模块 LLVM 指标全部 CRAP < 10，最高 placement 9.2，受影响 write 8.4；`checks/crapper-rust-final.txt`。最终测试表只改变期望数据表达，产品函数与输入路径未变，复用该覆盖结果。
- dryer 最终无重复；首次两个保存场景 0.90 已抽出共有夹具，原输出保留。新增／改动测试和辅助函数 CC ≤ 2，即使工具按 0% 计测试函数，CRAP 最坏为 6；`checks/crapper-tests-final-static.txt`。旧未改测试函数的工具覆盖口径不扩为生产指标结论。
- 两次枚举入口错误（cargo 过滤词位置、不存在的 --lib）未运行测试；追加用例首次 E0609（kind 应为公开 change 字段）也无测试，原回执／源码保留，不作 RED。
- LLVM 插桩的 38 项测试均通过，但首个命令因 LCOV 父目录不存在而报告导出失败；receipt 工具分类 COMPILE_ERROR，实际编译已完成。只运行 llvm-cov report 导出现有 profile，`checks/coverage-export` PASS，没有重跑测试。
- 行为实现未改变，不把本轮补测变异失败追认为历史实现前 RED。原 TDD 偏差与历史失败记录保留。

提交 hook 的环境和原始输出在 `checks/precommit-invocation.json`、`checks/precommit-product.txt`；最终核对另附记录。原 98 份证据清单为 `original-evidence-manifest.json`，收尾只读审计在 `checks/final-audit.json`。

## 整合条件

共享改动只有 `restore.rs` 的测试专用接缝与 `restore/tests.rs`。无新增迁移，无协议／共享产品接口变更；不改 72 的 result guard／持久恢复逻辑。59 真实收束前置、新 72 Review／Restore 守卫相容性与整票接受仍待 merger 核对。历史非原子跨文件恢复、外部写入窗口及原生／真实模型边界保持原声明。

## 本地代码准备交付

代码提交 `48e1057205b9b83117a9d289d071e380ea7064c8`；该提交 staged tree 与 `precommit-invocation.json` 相同，正常 hook `pnpm check` PASS，RUST_TEST_THREADS=4、CARGO_BUILD_JOBS=4。原始输出 `checks/precommit-product.txt`，投影 `checks/hook-summary.json`。未推送、未合主线；整票继续 open。

收尾只读审计：原98份证据哈希未变，最终源码哈希全部匹配。首轮见本树平台测试目录的sleep PID70031，任何信号前复核时已自然退出；`checks/orphan-followup.json`保留ps/lsof结果。第二轮`checks/final-audit-2.json`盘点931个可见PPID1、629个可读cwd，本树为0，未发送清理信号。该观察不作为进程收束功能的新通过或失败结论。
