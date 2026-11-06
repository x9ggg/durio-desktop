# Darwin 观测器转发排查

产品源码和已通过的161项编译输入未变。第二次spy的C库构建成功，但Rust测试进程在tokio worker栈溢出并SIGABRT；没有完成阳性/确认窗口，不能当作zero-signal、产品回归或KILLED。原C、库、driver、输出和SDK信息保留在 `checks/signal-spy-integrated-sdk-1`。只读进程审计没有找到本树Rust/Node/supervisor执行路径候选，未发清理信号。

Apple的当前[dyld RuntimeState实现](https://raw.githubusercontent.com/apple-oss-distributions/dyld/main/dyld/DyldRuntimeState.cpp)为interposing image建立单独映射，使该image自身可以调用原实现；[LLVM的Apple interception实现](https://raw.githubusercontent.com/llvm/llvm-project/main/compiler-rt/lib/interception/interception.h)也将REAL直接映射为原函数。由此选择在新独立C副本中直接调用kill/killpg，替代旧RTLD_NEXT函数指针转发。这是实现策略的依据，尚不代替本机微探针结果。

原始主源已固定到 `checks/observer-primary-sources-2`：Apple文件SHA `4b0bc98c7de3704d76e705c647bdb520aa3cf5be424e3e5ea63964406ab3cb9e`，LLVM文件SHA `d4975de0870fba1092486f432031285c38371c514fa2945b9f194dac1a6d8a8b`。本机SDK27的dlfcn.h也保存原字节，SHA `01b3575f40973f5549655b9d44fb845b67c663fa201bdb1f3a0b0266e5ec046b`。公开GitHub ref API被限流，记录了403；固定的是已下载原文及SHA，不伪称拿到了不可变上游commit URL，也不将主源版本冒充本机dyld build。

独立微探针计划 `plans/observer-c-probe.json`，当前只准备未执行：

- 原shim诊断副本只导出一个查询RTLD_NEXT目标是否为替换函数的入口，不调用旧转发指针。
- 新 `signal-spy-darwin.c` 的日志逻辑和两张interpose映射保持，改为自身image直接original调用。
- C程序没有Host/Gateway或fork；子进程启动时建立独立进程组，C程序再次验证pgid等于自身正PID，只用自身PID/自身组signal0。3秒alarm仅作失败自退出124，正常成功前取消；父进程communicate正常wait/reap。
- 日志必须实见kill与killpg两种signal0；所有目标限于该自身PID或其已验证独立组，不探测继承或未知组。编译/原始stdout/stderr/返回码/SDK及源码、程序和库SHA均留存。

微探针只能证明观测器的解析与转发；它通过后仍须协调者另排同热harness的单名exact实际确认窗口。禁止直接从这里启动完整harness或重跑已过108个唯一用例。
