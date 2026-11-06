# Rust mutator sweep 续跑9

- 第八批da603fd4已冻结并从Git blob回读111份清单文件，SHA/大小一致；只增归档，产品保持1122a57c。没有为无关文档／测试更新再次改变产品输入。
- 56的run_manager.rs全文件在1d17fb81与1122a57c逐字一致，旧audit没有该票RM可复用行。仅复用纯EventStream21点归属，单独保存attrib-1122a57c-stream.json；该表不用于另外5个宿主／诊断点。
- scope为an_event_stream_acks_only_its_contiguous_prefix_and_lists_what_is_still_missing这一同步单测。已读完整源码：直接实例化EventStream，检查连续确认、先到等待、乱序释放、缺口列表、跳过缺号、迟到忽略与停止确认；不创建Fx、Gateway、应用数据区或子进程，不触及Gateway::terminate。
- 共享target、CARGO_INCREMENTAL=0、timeout-factor60、max-workers1与逐PID TERM监督；开始前通过5GiB磁盘门槛。新scope重新记录基线，按逐次实际输出分类；只补必要代表性canonical，不按点或按文件凑样本。
- 56余5点：seq_range151、receipted812、accept_new926、event_fault1561/1563；61余33点另列。未把当前待跑点当作完成或关闭整票。
- 原批次完成537秒：18次具体失败、331/342/363三次编译超时。温基线0.659秒使60倍预算只有39.536秒；raw明确rustc被SIGTERM且没有运行测试，按INVALID_TIMEOUT保留，6次TERM均为已捕获本次cargo/rustc，0 BLOCKED。
- 收到协调者明确修正：新Rust批次添加最小编译预算。新增独立wrapper支持MS_MIN_LIMIT/MS_TIMEOUT_REASON并保留requested/actual deadline，未来caller设置180秒、总上限900秒；不修改旧wrapper或原结果。独立smoke证明下限生效，只有自建Python收到1次TERM并已回收；与Rust原批次分列。
- 仅对最终3个INVALID做精确check:evidence补证，不重复18个有效失败。3个补证均KILLED并重比一致；这3份同时作为本scope代表性canonical，没有再加有效K抽样。恢复源码后单个预期测试PASS，产品路径diff为空。
- 原批22份raw start/end与SHA全一致，旧8批2119份清单文件未变；逐点matrix保留原verdict与补证结论。56合计28/33点已有失败依据，剩5点待独立范围，不关闭整票。
- 预算smoke两份raw SHA重读一致；冻结前PPID1的650个cwd可读，本树cwd/可执行文件均0。docs:check为SKIP，归档excluded；手写summary/scripts检查与原始材料分别处理，原始空白不修整。
