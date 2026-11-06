# Rust mutator sweep 续跑11

- 第十批d6fb4f14已冻结，54份清单Git blob回读一致，产品1122a57c。后续保持此输入，不在批次中ff新源码。
- 先审查group.rs整个测试模块：所有Platform调用都经Stubborn合成实现，signal_process_group只追加RefCell<Vec<GroupSignal>>并断言虚拟组42；其它系统方法unreachable。没有Platform::current、真实kill/killpg、Command.spawn或fork。选--lib group::tests，不执行integration的process_group/session。
- 另审查supervisor lib纯combined/collection_of两测、store/terminals六测及应用supervisor::each_probe_needs_every_part_of_its_expected_outcome。后两者只写tempfile与SQLite/Blob；pnpm命令、signal9/15、虚拟PID4242仅是存储元数据，没有执行或发信号。pure自检判定只构造Dirs，不调用hub/checked_hub。
- 只选旧64 group1、supervisor lib1、terminal store3和55 allowed2，共7点。按目标body与原行/描述/序号映射；group和supervisor lib整文件变化不影响目标body逐字一致，其它目标全文件保持。归属表不包含59修复者的相邻点或55 probe真实listener点。
- 首次准备命令有Python语法错误，在解释阶段即失败，未写文件、改源码或启动测试；后续缺失runner调用同样未启动测试。已修正为普通赋值，并用set -e保证准备失败即停止。此项不是baseline/变异结果。
- 准备重试时body提取未覆盖pub前缀，签名检查StopIteration即停止，同样没有写入归属或启动测试。已先对所有目标验证唯一fn签名及完整body，再一次性写入；随后7点映射全部通过才启动group测试。
- 新Rust批次继续明确编译下限180秒、总上限900秒，逐次记录请求/实际预算；共享target、CARGO_INCREMENTAL=0、60倍规则、max-workers1、仅已证明归属逐PID TERM。core=0，开始前通过5GiB门槛。
- 四批完成：64 group1点7秒、supervisor lib1点12秒、terminal store3点108秒、55 allowed2点67秒；合计6次具体失败、1个占位初值S。四批基线分别17、2、7、7测PASS，11份raw配对／SHA／预算全核对，0无效或TERM。
- 378 restart_pending初值S已追踪全部非测试CoreStore调用者：视图返回均经noted无条件重算，claim不用该字段；noted赋值前的service::state/grant_identity也不读该值，故判当前产品消费链等价，保留原始CoreStore结果有差异的限定。
- 只取group126一个代表性canonical，KILLED并重比一致。恢复17/17、2/2、7/7预期测试PASS，产品路径diff为空；旧10批2265份清单文件未变。64累计14旧归属实测，55本批2点；余项不算完成。
- 冻结前652个PPID1 cwd可读，本树cwd/可执行文件均0，没有信号动作。docs:check为SKIP（交付归档excluded），原始输出空白保留，手写summary/scripts单独检查。
