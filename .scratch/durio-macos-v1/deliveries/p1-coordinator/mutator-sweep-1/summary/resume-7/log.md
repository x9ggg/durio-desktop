# Rust mutator sweep 续跑7

- 第六批6584fecf已从Git blobs回读207份清单文件，SHA/大小一致；提交208文件约1.9MB，工作树恢复干净。产品仍固定1d17fb81。
- 先选择56的store/events.rs7点缺口。已读全部4个测试及store/runs.rs内共用Fx：data与project为tempfile，显式AppDataArea::acquire，CoreStore::open只打开该临时库；ProviderBinding是假标签和localhost不可用端口，只写入SQLite，不发送网络请求，不运行Gateway/Pi或原生宿主。
- 使用store::events四测范围、共享target/mutator-target、CARGO_INCREMENTAL=0、60倍超时、单worker和逐PID TERM监督器；开始前磁盘大于5GiB。该范围没有子命令、忽略TERM或fork夹具。
- 56其余RunManager26点尚未执行；59/62/63已转交范围继续跳过。64按已冻结安全前提另行评估，不在本批运行。
- store/events7点完成163秒：4测基线PASS，7次具体失败，8份逐次raw start/end成对且SHA一致；没有TERM、BLOCKED、超时、编译错误或零命中。
- 首/中/尾49 0→1、76 0→1、177 1→0的3个canonical均KILLED；新目录重比JSON内容一致。恢复原字节后4/4预期测试PASS，产品路径git diff为空；旧6批1941份清单文件未变。
- 已读RunManager replay全模块；若继续可排除accepted_then_killed_child_process与其forced-exit父测试，避免SIGKILL。但协调者提示Gateway::terminate有实际回归，因此本树暂不启动该范围，待修复后候选绑定。
- 协调者已整合6584fecf，给出43e596a8新候选；本批证据commit会让分支分叉，先报告给协调者整合，待新tip包含本提交且本树干净后才ff。后续优先不依赖Gateway收束的独立项。
- 冻结前PPID1的651个cwd可读，本树cwd/可执行文件均0；没有发送信号。docs:check为SKIP，交付归档excluded，未运行无关的全量pnpm check；原始输出按原字节保留。
