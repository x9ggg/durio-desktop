# 64／55：七个安全独立位点（续跑11）

固定产品1122a57c，执行HEADd6fb4f14只多归档。七点完成：6次具体测试失败、1个当前产品消费链中的占位初值存活。没有编译错误、超时、零命中、信号、TERM或BLOCKED。四批11份逐次raw start/end和SHA全部一致，预算字段符合min(max(60×baseline,180s),900s)。

| 票／范围 | 位点 | 测试与结果 |
| --- | --- | --- |
| 64 group.rs | 126 ||→&&（旧112） | 合成Platform的group::tests 17测基线PASS；具体失败，7秒 |
| 64 supervisor lib | 27 ||→&& | 两个纯函数测试基线PASS；具体失败，12秒 |
| 64 store/terminals | 160 ==→!=、1→0；378 false→true | 与纯自检判定共7测基线PASS；前两点具体失败，378存活，108秒 |
| 55 supervisor allowed | 410 &&→\|\|、==→!= | 同7测基线PASS；两点具体失败，67秒 |

group测试全部通过Stubborn合成Platform：signal_process_group只向内存Vec追加GroupSignal枚举并断言虚拟组42；没有系统信号、真实进程或fork。测试里的Kill字样是数据，不是KILL系统调用。supervisor lib只合并GroupStop值；终端存储测试里的pnpm命令、PID4242、signal15等仅写入临时SQLite。纯自检判定只创建临时Dirs、读写written.txt，不调用hub/checked_hub、真实隔离边界、Gateway或子进程。

## 378存活的调用链判定

变异改变CoreStore原始记录的restart_pending占位初值，原始Rust接口结果确有差异；当前产品的返回路径都经过terminal::noted，行797无条件按ended_at和当前授权重新计算该值。list、view、instance_view均调用noted；另外claim只使用停止原因、授权与access，不使用这个初值。noted在赋值前调用的service::state只读取instance.state，grant_identity只读取owner，也不读取restart_pending。TerminalRecord本身不序列化为宿主返回值。

因此本候选全部非测试消费者均覆写或忽略该初值，判为当前消费链等价，不以此重开功能票；未来新增绕过noted的消费者时需重新判断。没有为了杀这个占位值新增实现镜像断言，也没有启动真实终端来重复S。

只补group:126一个代表性canonical，KILLED并重比一致；其余具体失败保留逐次原始成因。恢复原字节后三个相关scope分别17/17、2/2、7/7预期测试PASS，产品路径git diff为空。旧10批清单2265份文件大小/SHA未变。

本轮64新增5点，结合续跑10的PTY9点，共14个旧归属已映射并实际执行（8个具体失败、6个等价S）；其余49个旧归属仍需当前候选映射／验证。55本轮只完成allowed2点，其余probe1、RunManager2未执行，不关闭整票。未重复59修复者相邻归属点。

原始checks/resume11-pure；四份*-final.json及pure-followups-site-matrix.json；代表性canonical checks/manual-pure-group-resume11；恢复checks/restored-pure-{group,lib,desktop}-resume11；回读checks/freeze-raw-pure-followups-resume11.json、freeze-recompare-resume11。
