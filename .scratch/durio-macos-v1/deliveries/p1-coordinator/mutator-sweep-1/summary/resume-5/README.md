# 54 平台账户字段：受控复核（续跑5）

固定产品候选1d17fb81；执行HEAD27029387。macos.rs票54的5个位点全部完成，32秒，6次start/end成对。

| 位置 | 变异 | 实际分类 |
| --- | --- | --- |
| 599 | 0→1（缓冲初值） | SURVIVED，既有等价；getpwuid_r写入所使用字段，无记录或错误时不读取它 |
| 607 | !=→== | 具体账户测试失败；canonical KILLED |
| 607 | 0→1 | 具体账户测试失败；canonical KILLED |
| 610 | delete ! | 具体账户测试失败；canonical KILLED |
| 623 | delete !（空指针过滤） | INVALID：测试子进程signal 11/SIGSEGV，未出现可归属测试断言失败，不计KILLED |

工具原输出把623也标KILLED；本报告按原始退出事实单列原生信号。未再次手工施加该崩溃变异，也未包装为断言杀死。

只运行lib中macos::tests及account集成用例，基线和恢复各4个预期测试PASS。通过id/dscl只读当前账户Shell/UID，并使用临时输出目录；不执行用户真实登录shell配置，不运行Keychain、open_externally、process_group或terminal测试。启动时RLIMIT_CORE=0，limits.json保存实值；没有原生宿主、默认应用数据区或额外真实权限动作。

607两点、610三点canonical均KILLED，实际killedBy均包含the_login_shell_is_the_one_in_the_account_record。冻结前重读3个比较与6份逐次raw，哈希/结论一致，无超时、编译错误、零命中、TERM/BLOCKED。

原始：checks/resume5-54/mutator-platform-account.{txt,jsonl,jsonl.d/}；完整投影：summary/resume-5/platform-account-final.json；canonical：checks/manual-platform-account-resume5/；恢复：checks/restored-platform-account-resume5/。
