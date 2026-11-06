# ordinary Turn 四点：4 KILLED，恢复 PASS

有效 shorttmp baseline PASS、o01–o04 全部有效 KILLED、同 scope 恢复 PASS。正式于 `2026-11-06T11:58:32.854Z` 结束并释放 Rust 窗口；当前不再跑测试。

所有有效比较都绑定固定产品／git HEAD `65935cf00aea828eb946e307f59759d091f88335`、同一 Rust fixture、wrapper、argv、默认捕获加 --show-output、inputs、runtime hash 和确切私有短 TMP 根。每点只改隔离 worker 的一个 token，finally 原字节恢复并 touch，随后核对恢复 SHA。

| 位点 | 票 | 当前位置／变异 | 指定断言 | 结果 |
| --- | --- | --- | --- | --- |
| o01-start_run-796 | 60 | `run_manager.rs:796 \|\| -> &&` | empty idempotency key is refused | KILLED |
| o02-start_run-796 | 60 | `run_manager.rs:796 > -> >=` | maximum key creates a new run | KILLED |
| o03-receipted-821 | 56 | `run_manager.rs:821 true -> false` | same submission replays the original run | KILLED |
| o04-accept_new-936 | 56 | `run_manager.rs:936 false -> true` | maximum key creates a new run | KILLED |

每个失败都属于唯一完整测试名 `run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments`，compare 的预定断言诊断来自该目标捕获的 panic。每次均有完整 Fx shutdown 后的 fixture_complete：所有受理 Run／Attempt 已终态，Tool／Terminal 为空，登记 fake 无 live；无 invalid 或等待超时，外层 command_complete，无额外 wrapper 清理信号。真实有限 self_check 和正常拥有 Child 的生命周期信号保留，未称系统没有信号。

o01 错误接受空／超长键时实际形成的多个普通 Run 也都等待其有限假上游响应并核对收尾；o02 拒绝最大合法长度时可能没有受理 Run，空集合按实际报告，幂等断言仍来自正常受理接口。没有用工具命令、终端或模拟事件替代真实 Manager→Gateway/Pi→假上游。

## 首个失败与修复边界

首个长 TMPDIR baseline 的原 receipt 保留 TEST_FAILED；测量判 INVALID，原因是我把 TMPDIR 置于长 worker 路径，遗漏 Unix socket SUN_LEN 限制。Fx 还没完成构造，缺少 fixture proof，所以不认有效基线、RED 或 K。原环境、driver、plan、wrapper 及原始产物均未覆盖。

经独立准备和新窗口授权才创建 `/private/tmp/d15-key84e7j`（0700、uid501、inode221021922、真实目录非 symlink），新 wrapper 只加该确切根的 cwd 范围，保留本次后代＋正 PID＋匹配 start/cwd 才 TERM 的约束，不添加 group/KILL；socket 最坏 UTF-8 74／71 bytes <104。产品／Rust fixture／Node/Pi runtime 均不改。新有效 baseline 从11:44:12.328Z运行到11:44:15.823Z，SHA bb0d095093d7e18d7cc07d393b6c3530621ac057e48442f7f8cb8619801e8e0d；它是四点唯一比较基线。

总共保存7次 cargo test：首个startup INVALID＋新环境6次（1 baseline＋4 mutant＋1 restored）。新增 mutant SURVIVED／INVALID 均为0，没有自动重跑或扩大scope。`pilot4-results.json` 绑定所有 receipt／report SHA、完整 proof 和实际起止时间；原始产物在 `runs/`，逐点源差异、恢复 SHA 和审阅在 `execution-pilot4-shorttmp-1/`。

## 适用性与未执行范围

实际 runtime 证据只覆盖固定65935加本测量fixture和冻结runtime。只读检查的集成 commit 为 `a4e346d4a4062e3635d6c511b0fdb0d4bd70158e`，其工作区状态记录在 source-applicability.json；三个目标函数和四个 token 与测量源原字节相同。没有在不同集成源码上另跑Rust，也不以这些结论代替新tip完整hook、其他Fx安全性、真实模型、原生Tier A或P1验收。

其余42条Fx和home1只分组未运行。已完成十个纯内存点、59／64专门批次、四个旧compile INVALID及m11均未重跑；旧raw／coverage／target保留。没有产品、迁移或协议变化，没有关票、推送、合主线或写GitHub。全部比较与恢复完成后才允许本地归档提交，不回改原始receipt的65935 git身份。
