# 62／63 review.rs：完整复核（续跑2）

产品源码候选 `1d17fb81`；执行HEAD `70c82114aa2b51816fa6c7869c6d4fb71677f214`，其产品路径与候选相同。范围仅 review.rs 的票62/63归属行；其他文件不据此宣称完成。

- 修正共享 target、`--timeout-factor 60`、`--max-workers 1`；`CARGO_INCREMENTAL=0` 控制缓存增长。用 mutator 原变异算法，CommandRunner 只逐 PID TERM，未调用 cap/cap2。
- 基线39 tests PASS；33个位点全部有精确diff、实际测试输出与start/end成对记录。整批977秒。
- 工具输出26 KILLED／7 SURVIVED；26个非零退出均有具体失败测试，无超时、无编译失败、无零命中、无BLOCKED或TERM事件。
- 首／中／尾三个KILLED用check:evidence另行手工施加，全部KILLED（85、440、620）；未重复已交修复者的存活。

| 票 | 本文件位点 | 实际测试失败 | 存活 |
| --- | --- | --- | --- |
| 62 | 20 | 18 | 2 |
| 63 | 13 | 8 | 5 |

## 存活与具体边界

| 票 | 位置 | 变异 | 行为边界 |
| --- | --- | --- | --- |
| 62 | `review.rs:184` | `\|\| -> &&` | 请求形状门控：空 Batch 或 File scope 的多文件请求会被放行。 |
| 63 | `review.rs:474` | `>= -> >` | 恢复结束时间恰等于捕获时间时，是否进入已恢复来源判定。 |
| 63 | `review.rs:497` | `>= -> >` | 保存结束时间恰等于捕获时间时，该保存是否作为最近写入候选。 |
| 63 | `review.rs:498` | `>= -> >` | 恢复结束时间恰等于捕获时间时，该恢复是否作为最近写入候选。 |
| 63 | `review.rs:499` | `>= -> >` | 保存与恢复同毫秒时，是否按注释约定优先保存记录。 |
| 63 | `review.rs:523` | `> -> >=` | 接受与最近恢复同毫秒时，旧接受是否可重新作用于当前内容。 |
| 62 | `review.rs:613` | `> -> >=` | 恰等于 DIFF_BYTES 的有效 UTF-8 内容是否仍显示文本 diff。 |

这些结论证明变异后的相同39测试仍通过，不宣称当前产品已经发生错误写入。63的五处是 i64 毫秒值相等的分支，须由修复者以有效输入与领域契约判断。协调者已分别重开62/63；同票新增点写入本报告，未重复分派。

## 手工抽样

| 位置 | 变异 | 实际诊断归属 |
| --- | --- | --- |
| `review-440-eq_to_ne-1.report` | KILLED | `restore::tests::a_rename_out_of_a_deleted_directory_is_restored_after_the_directory` |
| `review-620-delete_not-1.report` | KILLED | `review::tests::the_inline_diff_compares_the_baseline_with_what_is_on_disk_now` |
| `review-85-eq_to_ne-1.report` | KILLED | `restore::tests::a_restore_makes_earlier_acceptances_history_even_for_the_same_content` |

- 原始批次：`checks/resume2-62-63/mutator-review-retry1.{txt,jsonl,jsonl.d/}`。
- 完整逐次投影：`summary/resume-2/review-final.json`；中间投影原样保留，不能用其中的部分raw哈希充当最终raw哈希。
- 手工回执：`checks/manual-review-resume2/`；恢复检查：`checks/restored-review-resume2/`。
- 首次启动使用系统Python而缺mutator模块，0秒退出，无测试、无源码改写；`mutator-review.txt`保留，不算有效批次。
- 本批不运行原生宿主、默认数据区、真实模型、真实Keychain、签名或TCC操作。

恢复后相同39个预期测试全部PASS；产品路径git diff为空。冻结前重读34次原始输出，sha256均与逐次end记录一致；三个canonical比较再次回读仍为KILLED。cwd盘点647个可见PPID1 cwd中无本树记录，PS中也没有本树可执行路径的PPID1；未发清理信号。
