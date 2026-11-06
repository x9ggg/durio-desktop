# Rust mutator sweep 续跑8

- 第七批59868e4f已由协调者合入1122a57c；确认本分支codex/p1-mutator-sweep、HEAD是给定tip祖先且工作树无未提交后，仅以merge --ff-only快进。新的固定产品输入1122a57c2a84b2b304b2d9baa2090496240826bb；ff原输出保存在checks/ff-resume8.txt。没有reset、改写或推送。
- 新候选的AGENTS/docs/agents未变。61 file_tools.rs、store/tool_steps.rs、store/tools.rs全文件与1d17fb81逐字一致，只对这3个文件复用历史归属，保存whole-source SHA到attrib-1122a57c.json；不使用旧归属去覆盖已变动platform文件。56纯事件/回执存储旧结果保持其固定输入及依赖边界，不无端重跑。
- 61先取file_tools2点、tool_steps2点、tools5点。已读file_tools全部测试、tool_steps3测及store中两个ToolCall测试：所有实际文件读写都在tempfile；file_tools用非login的/bin/bash -c执行固定cat/ls/grep/find/base64；没有等待循环、Gateway、网络或默认宿主。名为a_command_killed_by_a_signal的测试只保存signal=9、exit=137的SQLite元数据，不执行kill或sleep命令。
- 三文件共用file_tools::tests、store::tool_steps::tests及两个指定store::tests消费者范围。共享target、CARGO_INCREMENTAL=0、timeout-factor60、max-workers1、逐PID TERM监督；新pin重新建立基线。开始前可用磁盘约16GiB，高于5GiB门槛。
- 56 RunManager及其它依赖Gateway::terminate的范围暂缓，待修复后的候选。64无Gateway的纯读/单PID入口仍按冻结安全前提另行评估。
- 三批完成：file_tools 2点73秒、tool_steps 2点71秒、tools 5点151秒，全为具体测试失败；新基线均16/16 PASS，12份raw start/end与SHA一致，0 TERM/BLOCKED/无效或存活。
- 已启动的6个canonical样本自然完成，全KILLED；冻结前重比内容一致。恢复源码后16/16预期测试PASS，产品路径git diff为空；旧7批2008份清单文件大小/SHA未变。
- 协调者要求适度抽样，后续不按文件固定首中尾或逐K复做；有代表性canonical且逐次失败、输入哈希、恢复充分时，优先未测范围。
- 已核对旧audit中56 RM没有可复用行。同步EventStream测试不创建Fx/Gateway/进程，可独立测21点；余seq_range 1、receipted/accept_new各1、event_fault 2共5点另列。此前口头20/余6已按归属JSON修正并通知协调者，未执行重复批次。
- 冻结前PPID1可读652个cwd，本树cwd/可执行文件均0，未发送信号；docs:check为SKIP（交付归档excluded），未重复无关全量检查，原始stdout/log/diff按原字节保留。
