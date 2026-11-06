# 64：纯PTY九点复核（续跑10）

固定产品1122a57c，执行HEAD06a6cc0e只多归档。macos.rs的open_terminal/syscall/window_size共9点完成，34秒：4次具体测试失败、5个初值等价存活。新基线与恢复均2/2预期测试PASS；10次start/end与raw SHA完整一致，没有编译错误、超时、零命中、信号、TERM或BLOCKED。

| 当前行 | 变异 | 事实与判定 |
| --- | --- | --- |
| 49 | delete -两处；1→0两处 | 4个SURVIVED。两个FD出参成功时由openpty覆写，失败时syscall提前返回，初值不被使用，属等价 |
| 50 | 0→1 | SURVIVED。名称出参成功时写入NUL结尾路径，只读已写前缀；失败提前返回，缓冲初值不影响结果，属等价 |
| 555 | <→<=；0→1 | 把成功的系统调用当成失败，PTY测试具体失败 |
| 565、566 | 0→1 | 像素尺寸从未声明的0变成1，实际字段断言失败 |

只对555 <→<=补1个代表性canonical，KILLED；新目录重比内容一致。没有重跑5个等价存活或为4个有效失败逐一取样。源码按原字节恢复，产品路径git diff为空；旧9批清单2211个文件大小/SHA未变。

scope仅cargo test -p durio-platform --test terminal -- --test-threads=1。两个现有测试只创建PTY/pipe并调用openpty/ioctl/fcntl、核对尺寸／像素、close-on-exec及非TTY拒绝；不启动shell或子进程，不读账户、不调用会话/PID枚举、信号、Keychain或默认宿主/数据区。RLIMIT_CORE=0实值已保存；即使出现信号也只记INVALID，本批未出现。

59改动了macos.rs其它部分，所以没有沿用整文件旧行号。三个目标函数body与1d17fb81逐字一致，按函数、原行、描述和同描述序号映射9点到1122a57c；attrib-1122a57c-platform-pty.json保存body和整文件SHA。其它64位点仍需对应当前候选映射和验证，本批不关闭整票。

新wrapper逐次记录请求与实际时限、minimum_compile_budget=180及理由，使用min(max(60×baseline,180s),900s)。本批变异请求约277.986秒，高于下限，因此实际同为277.986秒；未把实际时限误写成180秒。继续共享target/mutator-target、CARGO_INCREMENTAL=0、max-workers1，开始前通过5GiB门槛。

原始checks/resume10-64；投影platform-pty-final.json及platform-pty-site-matrix.json；代表性canonical checks/manual-platform-pty-resume10；恢复checks/restored-platform-pty-resume10；回读checks/freeze-raw-platform-pty-resume10.json与freeze-recompare-resume10。
