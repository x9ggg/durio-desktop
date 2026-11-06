# F2 独立终态回归：有效业务 RED

结论：**VALID_BUSINESS_RED**。产品 pin `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，实际 receipt HEAD `229a53008f6554df0dfdcfb5ee80db7832a734e6`。真实 Pi `gated-write` 的宿主门控登记失败后，原 Run 已停止，但未派发 ToolCall 仍为 `Running`／`endedAt:null`，违反必须以 `NotStarted` 结束的契约。本轮不是变异，不产生 K／S，也没有产品修复或进入其他场景。

## 原始检查与精确失败归属

精确 FQN：

```text
run_manager::tests::measurement_file_remaining::an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call
```

[baseline-2 receipt](../bound-7511556b-1/execution-root-1/F2-record-failure-terminal/baseline-2/receipt.json)：`phase:red`，`TEST_FAILED`，恰好1个目标失败；实际Cargo test exit101／无signal／无timeout，外层phase-red CLI exit0是预期失败的运行器语义。原 [audit](../bound-7511556b-1/execution-root-1/F2-record-failure-terminal/baseline-2.audit.json) 为 `RESOURCE_VALID`。同一失败目标的业务诊断为 `61 regression unrecordable buffer gate terminates its undispatched ToolCall`，实际 ToolCall 为 `Running`；完整归属文本见 exact-failure-diagnostics.json。

来源仍是正常 Manager提交→实际中继假上游→真实Pi→Gateway认证socket→宿主 FileOpRequested(step0,last=true,write)。只对本合成核心库的 `buffer_decision` INSERT 注入失败；没有SQL伪造proposal／ToolCall、私调receive_tool或写私有gate。ToolCall结果记录没有被禁止，测试NotStarted断言原字节不变。

业务快照保留实际 Trace gap（含 `injected gate failure`）、一条 ToolCall、`supervisorPid:null`、执行事件0、磁盘marker不变、上游请求1。没有派发文件命令，没有change batch或后续模型请求；`Running` 保持原始事实，未被资源审计提前吞成INVALID。

## Source／runtime／binary／argv绑定

invocation.json保存原计划、实际argv／cwd和新输出baseline-2。前后334源文件SHA／mode、21,999 runtime文件及597链接全部匹配，receipt inputs前后相同；激活binding与实际非秘密环境的SHA已对照原receipt inputs核对。false／active／released binding与rootauth各自保存，工具链实际路径／SHA／版本重新封存。没有Git HEAD、已封fixture或依赖字节变化。

共享target原Desktop test cache的6份当前原件与首次已有备份逐SHA匹配，本轮没有重复复制旧70MB备份；仅重新失效必要的Desktop test compiler fingerprint。正常Cargo实际从当前worker编译，目标compiler-artifact为 `fresh:false`，manifest_path与src_path都是当前worker。Desktop二进制SHA：

```text
8337ff6719bff9ac16254e8f245edf42e750581ce68c035c8038cf77cb7c02f1
```

新失败case的实际二进制／`.d`先以私有APFS clone封存到本地ignored actual-artifact，身份、SHA和路径在actual-artifact-manifest.json。随后只读取该自有冻结副本，将这一份实际二进制压成gzip并随证据提交，`.d`小文件直接归档；frozen-binary-gzip.json保存压缩SHA及解压后同一SHA。旧70MB cache原件仍仅在本地保留，不重复入库。audit在任何后续build前已核对原始worker binary SHA、owner/device/inode/size及hash前后身份。虽然protocol／supervisor源与017b相同而允许复用，本次正常Cargo实际也重编本地crate；实际fresh标志与来源保留在actual-local-crate-artifacts.json，不虚称它们使用缓存或被独立验证。

首 [baseline-1 INVALID](../runtime-window-F2-20261107-1/README.md) 及其恢复记录完整保留；它是在Cargo test启动前的空间guard拒绝，不能替代本次真实失败。原receipt SHA仍匹配。

## 正常资源证明与窗口释放

正常门控释放／Fx shutdown完成后才执行NotStarted业务断言。原始resource proof确认所有Run终态、Attempt不再InFlight、无Terminal、pending gate与exec／unsettled归零、supervisor tmp空；实际Gateway／Supervisor／FakeUpstream正PID＋start identity均已结束。没有派发文件命令，所以无文件command process；没有额外裸PID／组／数据库枚举清理，wrapper `signals_sent:0`。

[release.json](release.json)：UTC 2026-11-06 22:44:57（上海2026-11-07 06:44:57），fresh Rust进程0／target handles0／lsof exit0，独占0700短根identity不变且为空，free6,638,415,872 bytes。binding与rootauth已deactivate，runtime_authorized=false，窗口已明确交回root。

F2组停在此有效RED，交fresh fix61；本代理不修产品、不弱化NotStarted、不自动进入任何baseline／mutant／control／full／native。产品修复后的新pin须另建新绑定，原件不覆盖。root持有最终原因核对与整合。

动作注：附加诊断提取时曾直接import仓库evidence CLI，因其顶层main返回usage/exit1；随后仅隔离原字节的纯导出failureDiagnostics函数完成解析，源码SHA与函数SHA在diagnostic-parser-provenance.json。该后处理没有重跑测试或修改worker／产品／运行器。

冻结二进制gzip SHA：`c3a3919e6de29b54dd14c2abe8fb0c1cc892d8f9f7b710d00c7fc9e50e46670b`；解压SHA：`8337ff6719bff9ac16254e8f245edf42e750581ce68c035c8038cf77cb7c02f1`。解压流字节数70,667,680与实际Cargo artifact一致，不读共享target、不重跑任何检查。
