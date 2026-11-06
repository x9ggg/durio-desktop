# refused 单段执行回执

本段只执行新 refused baseline、m02／m03／m04 三个单点及同 scope 恢复检查。协调者明确接受 `ea4327c8947257fa1a65a7563f3c5740a38ca902` 为本段执行 HEAD，替代此前消息中的 4cd 要求；不回改归档历史，也不重跑 m01。原 ranges 的 4cd receipts／compare 保持原件。

产品候选仍为 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。`preflight.json` 记录所有源／fixture／wrapper SHA 匹配、共享 target 无打开句柄、可用空间 5.6700 GiB。所有实际测试保持 HEAD ea4327c8；未提交本段材料。

精确测试：`run_manager::files::sweep_memory_files::only_a_file_call_with_a_finished_previous_step_accepts_the_next_number`。

| 范围 | 实际结果 | 指定断言 | 原始证据 |
| --- | --- | --- | --- |
| baseline | PASS | 精确 1 test | `../runs/baseline-refused/` |
| m02：files.rs:54 false→true | TEST_FAILED → KILLED | shell call has no file steps | `../runs/m02-files-54/` 及 `.report.json` |
| m03：files.rs:56 ||→&& | TEST_FAILED → KILLED | busy or out-of-order step is refused | `../runs/m03-files-56/` 及 `.report.json` |
| m04：files.rs:56 !=→== | TEST_FAILED → KILLED | busy or out-of-order step is refused | `../runs/m04-files-56/` 及 `.report.json` |
| restored | PASS | 同一精确 scope | `../runs/restored-refused/` |

每个变异只施加 `sites.json` 中原生定位的一个 token，实际 diff SHA 与准备 diff 一致；finally 原字节恢复并 touch，逐点保存恢复 SHA。compare 的 killedBy 都是上述唯一测试，诊断来自该测试捕获的 panic；无编译、超时、信号、零命中或输入漂移。五次测试的 argv、parser、expectedTests、inputs、timeout 和环境一致，仅 phase 与声明的单点源变异不同。

五次测试均正常 `command_complete`、`signals_sent = 0`；没有额外清理。最终恢复 PASS 于 `2026-11-06T09:20:53.299Z` 完成，所有源树产品与 worker fixture SHA 匹配。`execution-final.json` 绑定每次 receipt SHA、起止时间、比较结论与恢复事实。

完成后已明确向协调者释放当前 Rust 窗口，当前无 Rust 在跑。累计 m01–m04 四点有效 K；剩余 m05、m06、m07、m08、m09、m10 共六个内存位点未执行，须单独授予窗口。m11 保留旧 LEGACY_INVALID 与静态无限循环依据，不新增运行。普通 Turn pilot 和其余集成范围均未运行；未改产品、未关票、未推送或写 GitHub。
