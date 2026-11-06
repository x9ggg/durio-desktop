# 剩余归属点分类

坐标以旧归属基线 `65f557c6` → 本轮产品源码列示；27 个旧点中59有25、58有2。完整原输出、源码补丁和恢复hash保留，不以INVALID充当K。

| 票／旧位置 → 当前 | 变异 | 分类 | 有效证据／原因 |
| --- | --- | --- | --- |
| `59 run_manager.rs:1051 → 1115` | `delete !` | KILLED | [a_provider_that_never_confirms_the_stop_is_ended_by_the_host_after_its_grace](checks/r2-mutant-59-rm-1051-01.report.json) |
| `59 run_manager.rs:1082 → 1147` | `0 -> 1` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1082-02.report.json) |
| `59 run_manager.rs:1082 → 1147` | `== -> !=` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1082-03.report.json) |
| `59 run_manager.rs:1128 → 1194` | `delete !` | KILLED | [a_provider_that_never_confirms_the_stop_is_ended_by_the_host_after_its_grace](checks/r2-mutant-59-rm-1128-04.report.json) |
| `59 run_manager.rs:1154 → 1220` | `0 -> 1` | INVALID | [字段类型不同，不能编译；原始 COMPILE_ERROR 保留](checks/r2-mutant-59-rm-1154-05.report.json) |
| `59 run_manager.rs:1154 → 1220` | `== -> !=` | KILLED | [an_approval_revoked_after_authorization_but_before_dispatch_keeps_the_command_from_running](checks/r2-mutant-59-rm-1154-06.report.json) |
| `59 run_manager.rs:1169 → 1235` | `1 -> 0` | INVALID | [字段类型不同，不能编译；原始 COMPILE_ERROR 保留](checks/r2-mutant-59-rm-1169-07.report.json) |
| `59 run_manager.rs:1185 → 1251` | `0 -> 1` | SURVIVED | [当前仅构造 AccessSource::Rule 后取 source_key；该键按规则身份忽略版本，0/1不影响存储、权限或通知](checks/r2-mutant-59-rm-1185-08.report.json) |
| `59 run_manager.rs:1768 → 1847` | `0 -> 1` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1768-09.report.json) |
| `59 run_manager.rs:1768 → 1847` | `== -> !=` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1768-10.report.json) |
| `59 run_manager.rs:1768 → 1847` | `&& -> \|\|` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1768-11.report.json) |
| `59 run_manager.rs:1776 → 1855` | `== -> !=` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1776-12.report.json) |
| `59 run_manager.rs:1776 → 1855` | `0 -> 1` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1776-13.report.json) |
| `59 run_manager.rs:1781 → 1860` | `+ -> -` | KILLED | [a_nonanswering_supervisor_is_closed_after_the_stop_grace](checks/r2-mutant-59-rm-1781-14.report.json) |
| `59 run_manager.rs:1781 → 1860` | `+ -> -` | KILLED | [a_stopped_run_preserves_its_late_result_and_leaves_another_run_untouched](checks/r2-mutant-59-rm-1781-15.report.json) |
| `59 run_manager.rs:2423 → 2513` | `delete !` | KILLED | [a_nonanswering_supervisor_is_closed_after_the_stop_grace](checks/r2-mutant-59-rm-2423-16.report.json) |
| `58 run_manager.rs:2426 → 2516` | `0 -> 1` | KILLED | [a_nonanswering_supervisor_is_closed_after_the_stop_grace](checks/r2-mutant-58-rm-2426-17.report.json) |
| `58 run_manager.rs:2463 → 2601` | `0 -> 1` | KILLED | [a_pause_landing_after_the_last_wait_but_before_dispatch_keeps_the_command_back](checks/r2-mutant-58-rm-2463-18.report.json) |
| `59 run_manager.rs:2660 → 2798` | `0 -> 1` | KILLED | [settling_a_read_only_command_refreshes_its_originating_run_without_a_change_batch](checks/r3-mutant-59-rm-2660-19.report.json) |
| `59 run_manager.rs:2663 → 2801` | `delete !` | KILLED | [a_pending_collection_holds_the_workspace_until_the_known_group_exits](checks/r2-mutant-59-rm-2663-20.report.json) |
| `59 run_manager.rs:2678 → 2816` | `delete !` | KILLED | [a_pending_collection_holds_the_workspace_until_the_known_group_exits](checks/r2-mutant-59-rm-2678-21.report.json) |
| `59 supervisor.rs:324 → 326` | `true -> false` | KILLED | [abandoning_a_handshake_ends_only_the_owned_finite_supervisor](checks/r2-mutant-59-sup-324-22.report.json) |
| `59 supervisor.rs:407 → 412` | `0 -> 1` | KILLED | [each_probe_needs_every_part_of_its_expected_outcome](checks/r2-mutant-59-sup-407-23.report.json) |
| `59 supervisor.rs:440 → 448` | `!= -> ==` | KILLED | [each_probe_needs_every_part_of_its_expected_outcome](checks/r3-mutant-59-sup-440-24.report.json) |
| `59 supervisor.rs:440 → 448` | `0 -> 1` | KILLED | [each_probe_needs_every_part_of_its_expected_outcome](checks/r3-mutant-59-sup-440-25.report.json) |
| `59 supervisor.rs:440 → 448` | `&& -> \|\|` | KILLED | [each_probe_needs_every_part_of_its_expected_outcome](checks/r3-mutant-59-sup-440-26.report.json) |
| `59 supervisor.rs:440 → 448` | `delete !` | KILLED | [each_probe_needs_every_part_of_its_expected_outcome](checks/r4-mutant-59-sup-440-27.report.json) |

r2 的 `59-rm-2660-19` 先存活（批次自身通知掩盖）；r3 用无 Change Batch 的只读入口补杀。r3 的 `59-sup-440-27` 因脚本把 `!=` 的 `!` 错认成一元否定而编译无效；r4 精确删除 `!output` 后有效 K。所有旧记录保留。

两个 release 时间加法点：第一个原始失败段同时含后台 Duration 下溢与主测试“the safety net must close...”断言。原 compare 使用首个 panic 得 K；额外要求第二 panic 的报告 `r2-timer-visible.report.json` 因工具只解析首个 panic 而 INVALID。人工核对主断言确实失败，不把额外 INVALID 说成 K。第二个点使通道过早关闭并丢失宽限内的真实 exit 5。
