# 56 store/events.rs：七点完整复核（续跑7）

产品候选1d17fb81，执行HEAD6584fecf。store/events.rs归属56的7个位点全部完成，163秒；基线4测PASS，7次变异均有具体测试失败，0存活、编译无效、超时、零命中、TERM或BLOCKED。

| 行 | 变异 | 事实 |
| --- | --- | --- |
| 49 | 0→1、1→0 | 回执内容／操作身份错列，重复提交读取测试失败 |
| 53 | ==→!= | 同内容／冲突判断颠倒，具体测试失败 |
| 76 | 0→1 | 事件摘要读取错列，具体测试失败 |
| 80 | ==→!= | 已记录事件的相同／冲突判断颠倒，具体测试失败 |
| 177 | ==→!=、1→0 | 回执插入结果判断颠倒，具体测试失败 |

49 0→1、76 0→1、177 1→0的3个canonical样本均KILLED，冻结前在新目录重比，JSON内容一致。恢复源码原字节后同scope4个预期测试PASS，产品路径git diff为空。8份逐次raw的start/end和SHA完整一致，既有6批清单1941个文件的大小/SHA未变。

范围仅cargo test -p durio-desktop store::events -- --test-threads=4。测试共用store/runs内纯合成Fx：data与project来自tempfile，显式打开该AppDataArea/CoreStore；ProviderBinding仅将假标签与localhost不可用端口存入SQLite，不发送请求。没有Gateway/Pi、原生宿主、子命令或进程清理，不访问默认应用数据区、真实模型、Keychain、签名或TCC。使用共享target/mutator-target、CARGO_INCREMENTAL=0、timeout-factor60、max-workers1和逐PID TERM监督器，开始前磁盘大于5GiB。

56其余RunManager26点尚未执行，不以这7个存储点关闭整票。协调者已给出新集成43e596a8，并要求受Gateway::terminate回归影响的测试等修复后候选；本批冻结后先由协调者整合证据commit，再在本树无未提交且祖先关系成立时fast-forward，不重置或改写分支。

原始checks/resume7-56/mutator-store-events.{txt,jsonl,jsonl.d/}；投影summary/resume-7/store-events-final.json；canonical在checks/manual-store-events-resume7，恢复在checks/restored-store-events-resume7，重读在checks/freeze-recompare-resume7与freeze-raw-store-events-resume7.json。
