# 61 F1 实际结果

**本范围完成：新基线PASS、四个单点均有效K、恢复PASS。** 不是全票61、全变异扫描或Tier A验收。实际执行Git HEAD为0eadc1b0dae2e4431b6fb213c50c3ec0911747e2；产品源pin为a8b290b3，独立worker保留全部源码与measurement-only夹具，不把receipt HEAD当作产品源。

| 阶段 | 结果 |
| --- | --- |
| baseline-1 | 精确1项PASS，真实read→write冲突，USER_LINE保留、Pi实际收到冲突，2次本机fake请求 |
| r30 remember_read 0→1 | 有效K；读取身份丢失，真实循环无法给出预期冲突结果 |
| r32 hand_back !call.last | 有效K；真实后续文件步骤被破坏 |
| r33 hand_back !continues | 有效K；真实后续文件步骤被破坏 |
| r34 hand_back key.0→key.1 | 有效K；以错误身份核对Run，真实循环无法完成 |
| restored-1 | 精确1项PASS；全部输入哈希与基线一致，最终二进制SHA与基线一致 |

四次均是同一个精确FQN自己的业务断言None != SYNTHETIC_CONFLICT_SEEN，正常exit101、command_complete/no outer signal；对应实际有限cat/read outcome与资源proof有效后才断言。不是超时/编译错误/其他目标输出。四份项目compare为KILLED；协调者回读了实际panic、业务snapshot与资源proof。6份receipt/18份raw哈希吻合，308份源码恢复，21999运行时文件/602链接及67旧准备文件复核；本轮没有技术INVALID运行或SURVIVED，早先静态拒绝仍保留。

实际Cargo JSON绑定新worker manifest/src、fresh=false及每次所选binary SHA，在下一次build前完成审计。baseline/restored SHA为e5b7928f6c48c0e0cc36bb4510ea50b863e0951199172b936184bfa54d60ee0c；最后worker实体保存在target/f1-restored-worker-20261107-1。中间变异binary各次SHA已记录，不声称每个历史变体的文件永久保留。

资源判定保留原生产OwnedChild；没有额外裸PID/组/数据库清理。每个派发的文件命令都有原Finished/Code/正leader与start/Collected forced=false；正常Fx.shutdown后本次Supervisor/Gateway/Fake/leader均不存活，Run终态、没有在途Attempt/Terminal/active exec/unsettled，exec tmp为空。外层wrapper未介入。实际临时home/Keychains由fixture创建；依本轮专项授权使用内存测试CA/localhost，只供测试客户端/child环境，不访问系统信任、真实Keychain、真实Provider或默认app数据。

共享安装树最初7个bin shim发生漂移，预检在Cargo/fixture前拒绝；随后采用独立APFS依赖副本。7项旧hash/新hash、80个私有shim的路径重定位原件及manifest均保留，未回写共享树。首次静态预检因subprocess check异常未把被捕获stderr落盘，异常在原工具记录；另一次只读复核原始输出已保存，未把后者冒充首次原件。pnpm自动依赖预检行为参考[官方build settings](https://pnpm.io/settings/build#verifydepsbeforerun)。所有本轮实际证据均固定Node直调原evidence.mjs，不运行pnpm自动安装。

[current-applicability-1b1cbe.json](current-applicability-1b1cbe.json)证明对当时集成1b1cbe7e关键Rust/协议/Gateway/fake路径无差异；UI与构建资产变更不在本精确headless路径内。这不证明真实Monaco、生产打包Gateway、真实模型固定样本或P1阶段通过。原失败/未测点不覆盖；剩余从30 Fx+home1减为26 Fx+home1。18:53:45Z窗口已关闭并交57，详见execution-root-1/sequence-and-release.json。

私有shim重定位前原件也以original-shims/<SHA>.txt保存并由private-runtime-binding.json逐项关联，避免node_modules忽略规则遗漏交付原件；原目录副本仍保留。
