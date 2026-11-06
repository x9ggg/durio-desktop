# 59：强制终止后的退出观察不提前结束

已修复真实机制缺陷：尝试 Kill 后，macOS 可能暂时不把 writer 视为可运行成员，同时还不能以 SZOMB 证明它已退出；旧循环在第一次 EPERM 就结束，虽然原 kill_wait 尚有预算。现在只在这个既有截止内重新读取证据，无法观察时不再发送信号。持续拒绝到期仍为 Unconfirmed，并保留实际尝试 Kill 的事实。

本票保持 open，定向变异及最终正常 hook 已完成，等待独立整合核对。原合并 hook 的具体 PID 没有记录，本轮不追认已经精确定位那次无限 writer 的退出时刻。

## 变更范围

产品只改 [group.rs](../../../../../crates/platform/src/group.rs) 的 forced 和新增 wait_to_poll。Kill 前的观察失败、其他错误和 Recorded 身份不符仍立即失败；重新得到成员列表后仍走既有身份校验；只有原来的组消失或两次同身份 zombie 证明才能得到 Collected。confirm_owned_group 没有增加等待，平台接口与错误语义没有放宽。共用该循环的 Session 同样只使用其原 kill_wait。

复用 Stubborn 与三个新行为测试，覆盖短暂拒绝后真正退出、持续拒绝的精确截止、恢复观察后 Recorded 身份已替换以及其他错误立即返回。原 Kill 前拒绝和未知 Recorded 不发信号门禁继续通过。预算测试延迟一次 poll，再在 2 ms 截止核对，不依赖 Tokio 的亚毫秒 sleep 精度。

## 有效 RED → GREEN

| 证据 | 实际结果 | 范围 |
| --- | --- | --- |
| [原合并首失败](../../p1-coordinator/merge-quality-20261106/serial-20261106/03-failure-origin.json) | 原无限 writer 得 Pending/EPERM；前两次同二进制/147 输入通过 | 原字节保留，具体 PID 不可回补 |
| [六例合成 RED](checks/red-bounded-observation-1/receipt.json) | 3 失败、3 门禁通过；产品 prefix 尚未改变 | 命中提前结束观察、未用完预算和无法到达恢复后身份核对 |
| [六例合成 GREEN](checks/green-bounded-observation-1/receipt.json) | 6/6 PASS | 最小修复后，同一范围 |
| [C writer 真实 RED](checks/native-memory-writer-1/receipt.json) | 唯一失败为 Pending/EPERM，而预期 Collected forced=true | 600 MB 已驻留、真实 Stop1500 ms、原其他断言均成立 |
| [相同 C 入口 GREEN](checks/native-memory-writer-green-1/receipt.json) | 1/1 PASS | C/Host 原字节不变；移除临时日志后的修复二进制 |

C RED 的 leader 31496 已在停止后 500 ms 观察成 Z；writer 31506 为同组、同启动时刻 1793953840485046，ready 时 RSS 587616 KiB、cwd 为本次临时 Workspace。产品两次在 killpg(0) EPERM 后读到该 writer 的 BSD status2，第二次位于 stop_group 与 confirm_owned_group 日志之间。后者只有 child_exited(leader)=true 才会重核，因此这证明自有组长已可等待、writer 仍未取得 zombie 证明的窗口真实存在。收到 Finished 的时间仅为 Stop 后约1.513秒，原2秒 kill_wait 尚未用尽。

C GREEN 回报真实 leader SIGTERM15、Collected forced=true；writer 在原五秒等待内消失，停止后不再写入，supervisor 正常退出并回收。两次均没有额外清理信号。完整 [RED 绑定](diagnostic/native-red-binding.json)、[RED 事件](probe-data/native-memory-writer-1/timeline.jsonl)、[GREEN 事件](probe-data/native-memory-writer-green-1/timeline.jsonl)和原始二进制保留。

## 先前诊断与局限

- [有限 Bash 单例](checks/bounded-writer-1/receipt.json) 1/1 PASS；[同 harness 两例组合](checks/bounded-pair-1/receipt.json) 2/2 PASS。这些样本证明稳定同身份 zombie 的 EPERM 路径有效，不是稳定性或原故障已解决的证明。
- 两例组合中，600 MB leader 94033 先为 status2，等待自有 leader 后变为同身份 SZOMB 并确认；writer 则没有捕获该窗口。[时间线](diagnostic/bounded-pair-1-timeline.json)只提供实际记录的顺序，不估计没有时间戳的内部事件间隔。
- [Bash 内置600MB分配尝试](checks/memory-writer-1/receipt.json) 为 INCOMPLETE：10秒未出现 writer.log，没有 RSS/cwd 就绪绑定，也没有发送 Stop1500 ms。当时宿主只等文件，未读取可能已排队的 Finished，故不能判定是分配未完成、分配失败还是提前退出，也不能确定强收束由自然退出还是随后断通道触发。该记录不作有效 RED；新 C 探针已在等待文件时同步读取提前 Finished/output/exit。
- C 机制夹具无 fork，mmap 后逐页触达600 MB，忽略 TERM，每20 ms写入，触页和写循环共用8秒单调期限。它是受控机制回归，与原 Bash writer/sleep 输入不同，差异和所有失败字节分别保留。

## 指标、恢复与待完成检查

[实际 platform test harness 覆盖](checks/coverage-group-1/receipt.json)的20个 group 用例全部 PASS；仅本包真实 lib-test harness 插桩，依赖未插桩。保留 [harness/profraw/profdata/LCOV/版本和源码绑定](checks/coverage-raw-1/)。实际运行时间为09:08:26.105Z–09:08:28.168Z；sweep ranges 在09:08:06.167Z已结束，两者实际没有重叠。协调者已更正早期交接推测，原时间和输出不改，也不重复该确定性检查。

[crapper](checks/crapper-1/stdout.txt)：触及产品函数 forced=CRAP9/100%，wait_to_poll=CRAP1/100%；[dryer](checks/dryer-1/stdout.txt)阈值0.8无重复候选。未改 signal_session 的未覆盖报告不冒充本票通过；工具跳过 mod tests 的测试函数指标记 N/A。随后只加强测试调度边界，产品 prefix/行未变，[覆盖适用性绑定](diagnostic/coverage-applicability-after-test-boundary.json)保留。

定向变异只跑六个合成用例、一个 worker/60x、独立绝对热缓存。工具只选新增guard的两个位点，输出两个K标签，但它不保存逐项原始测试输出，因此不把这两个标签追认为已独立核对的断言杀死。三项有原始失败归属的有效手工比较如下：

| 变异 | 有效比较 | 实际断言 |
| --- | --- | --- |
| 删除剩余预算clamp | [KILLED](checks/manual-clamp-report.json) | 精确截止仍未返回未确认 |
| guard &&→|| | [KILLED](checks/manual-guard-and-to-or-report-2.json) | Kill前拒绝被错误继续，返回Lingering([43])而非未强杀的Unconfirmed |
| guard <→<= | [KILLED](checks/manual-guard-deadline-le-report-2.json) | 截止之后还再次读取拒绝的成员 |

两项guard首次手工运行确有真实断言失败，但mutant超时设置30秒与基线180秒不同，compare为INVALID，原记录保留而不追认。随后复用仍适用的先行通过基线，用完全一致计划取得新比较。全部正式mutant为exit101且非超时，源码按原字节恢复，[最后恢复回执](diagnostic/manual-guard-restoration-2.json)及恢复后的六例PASS保留。为稳定捕获截止错误，Stubborn预算夹具还明确拒绝截止后的第二轮未知读取；产品prefix未改，已有C与覆盖证据继续适用。

最终正常原生 git commit hook 的 pnpm check 已通过；没有通过 check:evidence 包装提交。[实际提交/暂存树绑定](checks/pre-commit-1-result.json)确认代码提交 b16f50f0759a8bd1372b732fce856c89b771fb6d 的树与预检暂存树731c69ba99fe6692f06a6aeda0ba2ea2755c92dc完全相同，产品源SHA091a9e7715985a2acbdacfe377e63536003e323c5f1ab1d5892d8d4b473a2ad4没有变化。

完整 [原始hook输出](checks/pre-commit-1.stderr.txt)：frontend326／Gateway48／fixture106通过；desktop775／0／18ignored、platform lib36／0、supervisor30／0，其余workspace零失败。原宿主writer与监督器writer均通过；格式、受维护文档、类型检查和Clippy也通过。ignored没有冒充已验收。完整检查后[本树精确命令/cwd范围只读核对](checks/processes-after-full.json)保留，没有发送任何清理信号，不声称全机无孤儿。

本票不自行关闭；接受和FF整合由fresh merger／协调者完成。最终hook后只追加回执与说明，不改产品源码或重跑Rust。

本树已安全 ff 至85defb3ad6492353170bc7bbddfbba4379a80fb9。incoming 的原 group 与旧 HEAD 原件相同；本次源码先保存原字节、patch 和 Git blob，ff 前后 SHA 相同，没有 stash 或覆盖未提交工作，[回执](diagnostic/ff-85def-result.json)保留。未提前在旧676基线跑完整 hook。

临时日志已全部从产品恢复；原 v3 源码、原 fixture、二进制和差异在 diagnostic 归档中。经明确授权，只回收本树无句柄、无编译且无 raw/coverage 的 incremental 缓存；deps、二进制与所有原始证据保持。没有 GUI、真实模型、Keychain、签名/TCC、默认应用数据区或远端操作。
