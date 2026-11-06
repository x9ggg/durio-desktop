# 61：文件工具与工具记录安全范围（续跑8）

固定产品输入1122a57c2a84b2b304b2d9baa2090496240826bb。file_tools.rs 2点、store/tool_steps.rs 2点、store/tools.rs 5点共9点全部完成，9次具体测试失败，0存活、编译错误、超时、零命中、TERM或BLOCKED。三批各有新基线，均16/16 PASS；耗时分别73、71、151秒，12份逐次raw start/end和SHA全部重读一致。

| 文件 | 位点 | 失败行为 |
| --- | --- | --- |
| file_tools.rs | 97 delete !；146 >→>= | 最近存在位置的资源声明错误；恰WRITE_LIMIT的有效内容被拒 |
| store/tool_steps.rs | 62 !=→==、1→0 | 已登记步骤结束／同事务结束判断错误 |
| store/tools.rs | 189 0→1、1→0；201 0→1；267 !=→==、1→0 | ToolCall与逐步输出错列／错误输出；结束一次的判断错误 |

已启动的6个canonical小样本队列自然完成，均KILLED，冻结前在新目录重比JSON内容一致。恢复源码原字节后同scope16个预期测试PASS，产品路径git diff为空；旧7批清单2008份文件大小/SHA均未变。后续按协调者要求适度抽样：逐次实际失败、输入哈希与恢复证据完整且有代表性canonical时，优先补未测范围，不逐K重做或按每文件固定数量取样。

scope为file_tools::tests、store::tool_steps::tests和两个指定store::tests ToolCall消费者。实际内容读写与命令执行位于tempfile；file_tools用非login的/bin/bash -c执行固定系统程序。部分虚拟绝对路径仅用于命令生成／元数据测试，不执行这些路径的命令。名为a_command_killed_by_a_signal的测试只保存exit=137、signal=9的SQLite元数据，没有实际kill或sleep。没有Gateway/Pi、网络请求、默认宿主／数据区、真实模型、Keychain、签名或TCC操作。共享target/mutator-target、CARGO_INCREMENTAL=0、timeout-factor60、max-workers1、逐PID TERM监督；开始前磁盘大于5GiB。

新pin的AGENTS/docs/agents未变。三个目标源文件及对应测试与1d17fb81逐字一致，只对这三个文件精准复用旧归属；checks/attrib-1122a57c.json保存源文件SHA。未将该归属表用于已变动的platform源码，也未因无关文档或测试变化重跑此前全部批次。

61另33个位点尚未执行：RunManager 8、files 22、pause 3；依赖Gateway收束的范围待修复后候选。下一步56可取不创建Fx/Gateway/进程的同步EventStream单测覆盖21点，余5个宿主／诊断点另列；此处只记执行前规划，不计作结果。

原始checks/resume8-61；最终投影file-tools-final.json、tool-steps-final.json、tools-final.json；canonical checks/manual-61-resume8；恢复checks/restored-61-resume8；重读checks/freeze-raw-61-resume8.json与freeze-recompare-resume8。
