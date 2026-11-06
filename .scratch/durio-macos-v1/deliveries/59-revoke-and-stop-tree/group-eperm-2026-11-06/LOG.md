# 59 EPERM 调查与修复行动记录

- 读取 diagnosing-bugs、ub-mode、AGENTS、domain/issue-tracker/testing/research、GLOSSARY 和相关 ADR；沿用协调者的限定进程测试授权，不更改 int/README/SYNC。
- 接到更新后，从676479fe创建新的独立树。核对原合并失败、两次同输入 PASS、group/macOS/Supervisor 调用契约和既有 zombie/Owned 重核证据，未重写原失败字节。
- 按 Apple 固定 XNU 源码记录查询来源候选。proc_listpids 的零错误约定疑点只保留为独立未验证线索，本轮没有修改它或将其认作本次原因。
- 准备 v3 临时日志和有限 Bash writer，先归档三个原 Rust 文件及哈希；立即捕获 errno 后再打印。若工具因字符串续行、模板插值拒绝准备文本，调用未执行、源码未变；这些不作 RED。
- 核对50源 target 无匹配 writer 后，仅克隆热缓存。原单例和并发两例按分别授予的窗口各运行一次，主体结束即释放；有限 writer 原五秒消失断言未放宽，额外等待只自然收尾。
- Bash builtin600MB尝试未达到 ready，记录为 INCOMPLETE。只读核对发现没有消费可能的提前 Finished，明确更正“断通道导致强收束”的过强归因；触发来源未知，已退出 leader 加同身份 status2 writer 的立即重核失败则有日志/源码证据。
- 经授权，clang 单次编译有限 C mmap/触页夹具，绑定 SHA。Python真实宿主在等待 ready 时同步读结果，先绑定 RSS/start/cwd，再发送原 Stop1500 ms。单次获得有效机制 RED，只有 collection 断言失败，其余原条件均成立；子进程正常收尾，无额外信号。
- 冻结有效 RED 的原始回执、v3生产者二进制和诊断源码，然后从原字节恢复三个临时插桩 Rust 文件。先添加确定性测试，确认产品 prefix 未变，再在原实现观察3 RED/3门禁通过。
- 最小修改 forced：真实尝试 Kill 后的 PermissionDenied 只在原 kill_ends 内观察，不追加信号；到期/其他错误/身份错误保持失败。wait_to_poll 限制到剩余预算，不在 confirm 新增等待。
- 同六例 GREEN；重建无临时日志的 Supervisor，同一 C 入口 GREEN。保存修复二进制及源码；没有重复 C 输入采样或旧基线全量 hook。
- 经授权核对本树 incremental 无句柄、无编译、无 raw/coverage 后只回收该可再生缓存；CoW共享块的实际回收由协调者另行处理50源目录。所有 deps/二进制/覆盖率原件保留。
- 实际 platform lib-test harness 单独插桩，group20例 PASS，依赖不插桩；coverage实际09:08:26.105Z–09:08:28.168Z。交接消息存在交错，保留真实时间，不称独占，不因协调记录重跑有效检查。
- crapper 显示触及函数9/1且覆盖100%，dryer0.8无候选；静态 mutator scan 仅识别新增guard两个位点。加强原预算测试为1.5ms延迟poll再核对2ms截止，以捕捉删除clamp，不把亚毫秒sleep当作可靠前提。产品prefix和行保持，覆盖率复用有绑定。
- 先保存本次patch、完整源码与Git blob，核对85def的原group未变、incoming新增不覆盖本树untracked，再ff85def；源码SHA前后完全相同，未stash或覆盖。
- 定向变异脚本已准备：独立热缓存、1 worker/60x、六个合成用例，手工clamp删除/compare/恢复与新增guard两点；尚未执行，等协调者明确交接窗口。最终正常hook、提交与独立整合仍待完成。

- 完成手工clamp删除compare KILLED、精确恢复PASS，以及新增guard两个工具K标签。工具不保存逐项输出，未据标签宣称已核对真实断言，另补两项手工receipt。
- 给预算夹具增加“截止后不得再开启未知读取”的确定性边界，防止<=变异在暂停时间中自旋只能被timeout杀死；fresh六例基线PASS。首两手工mutant实际断言失败，但人为缩短超时造成compare INVALID；保留原件，恢复后复用先行基线和完全相同设置取得两项有效KILLED，最终恢复六例PASS。
- 绑定原始工具edn报告，三项有效手工比较和所有INVALID分别留存。纠正窗口协调推测：coverage实际起于09:08:26.105Z，sweep ranges已于09:08:06.167Z结束，二者无实际重叠，无需重跑。
- 仅从已验证50树克隆匹配fetch脚本的固定Node v26.13.0，绑定二进制SHA；pnpm offline/frozen/ignore-scripts依赖安装PASS。没有网络下载、模型调用或Rust全量重跑。

- 最终正常git commit未包evidence，按BUILD_JOBS2/INCREMENTAL0/RUST_TEST_THREADS4执行完整pnpm check并一次PASS；提交b16f50f与预检暂存树731c69ba完全相同，group源SHA091a9e77不变。frontend326/Gateway48/fixture106、desktop775/0/18ignored、platform36/0、supervisor30/0及其余workspace通过，原两writer用例均通过。
- 主体结束立即释放Rust窗口；之后仅做本树精确路径/cwd只读进程核对，无清理信号。追加实际回执、最终结果与票据说明，保持open等待fresh merger/协调者接受；不重复源码未变的Rust检查。
