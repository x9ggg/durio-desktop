# Rust mutator sweep 续跑6

- 产品候选仍固定1d17fb81，执行HEAD9f955131；所有旧冻结文件保持不变。
- 当前baseline.rs票53的17点，session48740；共享target、CARGO_INCREMENTAL=0、60倍超时、单worker、逐PID TERM监督。
- 选baseline/write_lease/review/restore/store::batches和对应7个RunManager入口测试。Fixture为临时数据区/Workspace/工具链、真实Gateway/Pi到假上游，只用合成凭证；不访问默认宿主或默认数据区。
- 不运行Gateway两个忽略TERM夹具、不运行Toolchain fork循环；此范围不匹配它们。
- 协调者已把62的store/review 8点、run_manager 1点、store/batches旧K1点及63 restore/store_restore/host余项交专属修复者；本树不重复这些变异，只复用其消费者测试。
- 54全部44点已完成并冻结在83deba97、27029387、9f955131：39实际失败、4工具SURVIVED（2已知等价、167/419待处置）、1SIGSEGV INVALID；共9个canonical抽样真KILLED。
- 下一项write_lease.rs的11点；范围相同。53的run_manager 1点和旧blob/store-batches批次仍需核对后决定复用/抽样。
- baseline.rs17点完成：15次具体测试失败、179 >→>=和293 &&→||存活。179为恰50,000,000字节边界；293放宽版本核对，除了ctime相等的路径，还可考虑等长改写后恢复mtime、ctime改变的有效输入。已向协调者分别报告；未新增产品测试或宣称观察到误捕获。
- write_lease.rs11点完成，1232秒：9次具体测试失败、73 Sender→Receiver类型错误为INVALID_COMPILE、104 delete !为INVALID_TIMEOUT。104已有多条失败输出但一个restore消费者等待，900秒后监督器仅对已证明归属测试PID69639发送TERM，退出后继续；不把超时追认为KILLED。
- write_lease批次的39 ||→&&、57 delete !、58 &&→||、142 false→true在测试失败结束后共逐PID TERM回收5条已证明归属bash（38910、54630、18462、18463、56028）。加上104超时测试PID，总计6次TERM；没有BLOCKED、组信号或KILL。先前进度只报后续部分，完整回读补全两条早期bash并已通知协调者。160 true→false在正常时限结束，不是超时。
- 旧blob_store/store-batches的53共17点已复核原始哈希与完整源文件无漂移；16个旧工具K标签缺逐次成因、1个parse_json错误列号等价。混合批次的62行320已排除，不重复分派给修复者的范围。
- 开始RunManager53单点2362 0→1，使用相同57测scope与共享target串行监督；随后做有效失败样本的canonical比较、无等待队列单测补104和恢复检查。
- 59余下未有效测量范围已由协调者转交原implementer，不在旧候选重复。64的14个信号/PID枚举点先记录目标边界缺口，见64-safety-preflight.md；不冒险实机变异。
- RunManager53单点完成：57测新基线PASS、2362 0→1具体失败，65秒。3批共32次start/end成对，全部raw SHA重读一致。
- 同57测scope的11个canonical样本均KILLED，包含baseline3、write_lease3、RunManager1、旧blob/store4。另4个now_or_never单测的基线PASS，104 delete !也得到可归属断言失败与canonical KILLED；原900秒超时记录不改。
- 12份compare均在新目录重算，JSON内容与原报告一致。恢复后57个预期测试PASS，产品路径git diff为空。既有5批冻结清单1734个文件大小/SHA均未变化；PPID1读回971个，652个cwd可读，本树cwd/可执行文件均0。
- docs:check为SKIP（0份受维护文档，交付归档明确excluded）。git diff --cached --check对原始stdout/log/diff的尾空白给exit2，诊断全部位于checks/；为保留原字节不修整。手写summary/scripts范围的同项检查PASS，明细保存在diff-format-resume6.json。
