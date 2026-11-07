# Job/history与shutdown-owner2的增量结合（仅静态，未执行）

实际worktree173输入逐文件保存在source，当前172已通过候选逐字节保存在source-before；HEAD仍802cf389，非HEAD树。binding SHA c2fe51a2d32174affca01d45c1a5129344e9c54296e485b4393cb339d903468a。当前只有已审tests/cfg(test)接缝变化，没有先修任何生产投影或shutdown所有权；未Cargo/rustc/test/full/native，不宣称RED。

owner proposal1不改。proposal2在host-shutdown-owner-preparation-2保留oracle-only.diff；binding b5d20e9830c9aae9bd0f2fd35012f57b5939c41ba27de4e3cbfadce3ce5af2ad。release.send/receiver_still_owned只打印诊断，不是业务成功的必要合取；最终要求实际Gateway同pid/log失败仍被返回、重复pid/collection/log结果和problems相同、异常marker非空。原真实take后扣caller、abort该调用JoinHandle、正常OwnedChild/监督任务退出与捕获身份只读确认不变。Gateway持有oneshot Sender，drop触发其正常监督收束，不额外发PID信号。

增量结合严格保留：现有quit.rs完整原字节前缀（含mod resources）不变，再追加owner2 case和mod history；现有resources.rs完整原字节前缀不变，再追加Job case；新的history.rs复制已审原件。Host只写入已核base的cfg(test) after-take接缝。四个实际改变文件及diff均单独保存；index/冲突为空。没有拿任一whole-file proposal覆盖另一个新增模块。

## 最小下一执行组（等待root的独占Rust租约）

| 计划前缀 | FQN后缀（共同前缀run_manager::tests::recovery::quit::） | 目标 |
| --- | --- | --- |
| job-review | resources::a_quit_review_lists_the_actual_retained_job_after_its_source_run_ends_and_cancel_preserves_the_service | RED：真实Job ID/原根/Active，与ended来源Run分开 |
| unknown-history-review | history::a_quit_review_keeps_an_unreleased_recovered_unknown_tool_visible_as_unresolved | RED：72原恢复Unknown/Pending应显式Unresolved，不能漏掉或自动解除 |
| released-history-control | history::an_explicitly_released_pending_history_is_not_promoted_back_to_current_live_quit_work | 正对照：显式适用用户事实与OS Pending独立，历史不再当当前live |

每个新名的exact list与RED/control计划都在plans，先确认恰一名。运行前fresh noRust/lsof/无注入、source/runtime、>=4GiB、固定Node/error/jobs2/incremental0/threads1；首次编译/fixture/expiry/资源失败保留INVALID，不当业务RED。实际Job grant/keep/normal reply、postcancel HTTP200和stop-serving exit0/非强制/无stop事实，以及当前Child正常收束与捕获身份确认均在业务断言前；历史未决与当前Child失败分开。

## 独立排队，不自动扩窗

owner-list.json/owner-red.json为caller取消后的实际Gateway结果所有权RED。它已结合进同源fixture，仍未运行；除非root明确包含，先不执行。若在Job/history产品修复之后运行，必须绑定那时真实新输入/worker，不能把当前173旧包追认新RED。其他旧GREEN按实质影响复用，不机械重跑。背景作业/历史之外的完整stop-owned、final/cancel两序、持久/Join收束和native继续原HOST-STOP-NEXT。
