# 53：缺失位点续跑与旧结果复核（续跑6）

产品候选仍固定1d17fb81；执行HEAD9f955131只比候选多归档。53共46个位点已逐项盘点，新增29点实际执行，旧完整批次17点复核源码和原始哈希并抽样。完整逐点分类见53-site-matrix.json。

| 范围 | 点数 | 本轮事实 |
| --- | --- | --- |
| baseline.rs | 17 | 15次具体测试失败、2次存活；3个canonical抽样KILLED |
| write_lease.rs | 11 | 9次具体测试失败、1编译无效、1超时；3个正常失败canonical抽样KILLED，超时位点另用4个无等待单测得到KILLED |
| run_manager.rs | 1 | 2362的run_id错取call_id触发具体测试失败；canonical KILLED |
| blob_store.rs旧完整批次 | 1 | 原标签K；本轮canonical KILLED |
| store/batches.rs旧完整批次 | 16 | 15个旧K标签中3个本轮canonical KILLED；剩12个仍仅有旧工具标签。另1个错误列号存活为诊断元数据差异 |

新增29点的原始批次为25次具体测试失败、2存活、1 INVALID_COMPILE、1 INVALID_TIMEOUT。104的独立单测补证后，26个新增位点有实际测试失败依据。结合旧4个canonical样本，46点里30点有本轮可归属测试失败，12点保留已核对适用性的旧工具K标签，2点新存活、1点错误列号等价、1点编译无效。没有把旧标签或超时当成逐点全部KILLED。

## 两个新存活

- baseline.rs:179 >→>=：恰50,000,000字节被变异标为TooLarge。票09边界为大于50MB才不纳入，恰上限的有效捕获缺少覆盖，已报告协调者。
- baseline.rs:293 &&→||：版本核对变成“对象/大小及mtime相同，或ctime相同”。有效场景可考虑同一文件等长改写后恢复mtime，ctime改变；原式拒绝、变异放行。现有after_read测试改写更长内容，未区分这一情况。这里记录存活与静态可行场景，未实测错误捕获，具体修复交协调者分派。

store/batches.rs:329的1→0只改变FromSqlConversionFailure的错误列号；实际r.get(1)读取和成功内容不变。原始S保留，不以该诊断元数据差异重开功能缺陷。

## 无效运行与补证

write_lease.rs:73的watch::channel(()).0→.1把Sender换成Receiver，类型错误，INVALID_COMPILE。104 delete !已输出多条失败，但restore::a_restore_does_not_start_while_any_writer_still_holds_the_workspace仍等待；900秒后逐PID TERM回收已证明归属的测试进程，因此原57测scope保持INVALID_TIMEOUT。随后单独运行4个每次只poll一次的now_or_never队列单测，基线4/4通过，104变异有可归属panic，canonical KILLED；不把该补证追认为原restore消费者完成。

正常失败结束后的孤儿回收共5条bash，加上104超时测试进程，共6次逐PID TERM，均由当次父子链和启动时间证明归属。0 BLOCKED，没有组信号或KILL；未处理遗留durio-probe.sh。最终PPID1检查中，本树cwd及本树可执行文件均无遗留；不可读cwd不推断归属。

## 范围与回读

使用共享target/mutator-target、CARGO_INCREMENTAL=0、timeout-factor60、max-workers1；逐次上限min(60×baseline,900s)。新批次和正常canonical只选baseline/write_lease/review/restore/store::batches及7个指定RunManager入口，共57测。其RunManager夹具为真实Gateway/Pi到localhost假上游，临时应用数据区、Workspace、执行侧目录与工具链，合成凭证；不启动默认宿主或默认数据区，不调用真实模型、Keychain、签名或TCC。没有执行Gateway/Toolchain/platform中的忽略TERM或fork循环夹具。该scope与旧全desktop范围不同，不代表全消费者或P1验收。

- 3批32份逐次raw的start/end、内容SHA全部重读一致；原始批次见checks/resume6-53，最终投影为baseline-final.json、write-lease-final.json、run-manager-final.json。
- 11个正常scope canonical加104的独立单测，共12份compare重新读取均KILLED；见checks/manual-53-resume6、checks/manual-lease-unit-resume6与checks/freeze-recompare-resume6。
- 恢复原字节后同scope57个预期测试PASS，产品路径git diff为空；见checks/restored-53-resume6。既有5批冻结清单共1734个文件的大小和SHA全部未变。
- 62/63和59已转专属修复者的范围没有重复变异。64信号/PID枚举的14份静态diff和安全入口前提另记64-safety-preflight.md、64-safety-diffs.json，尚未执行，不计入53结果。
