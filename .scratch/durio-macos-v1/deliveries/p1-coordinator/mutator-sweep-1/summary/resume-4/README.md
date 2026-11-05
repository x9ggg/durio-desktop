# 54 toolchain.rs：完整修正口径复核（续跑4）

产品候选1d17fb81；执行HEAD83deba97（只多证据提交，产品路径相同）。本文件30个位点全部完成，1059秒。

- 共享target/mutator-target、timeout-factor60、max-workers1、CARGO_INCREMENTAL=0；逐PID TERM监督器。
- 基线155 tests PASS，2个默认ignored不计通过。28个变异触发具体用例失败，2个SURVIVED；无超时、编译错误、零命中、TERM或BLOCKED。
- 三个canonical抽样163 ||→&&、463 delete !、642 delete !均KILLED；恢复后155个预期测试PASS。冻结前重读三个比较及31份raw，结论和哈希一致。

| 存活位置 | 行为差异 | 当前判定 |
| --- | --- | --- |
| 167 ||→&& | 控制区与安装目录任一方向包含，改为双方同时包含（近似相等） | 明确缺覆盖；变异会放行控制区内部或祖先安装资源，已交协调者处理 |
| 419 true→false | kill_on_drop(true)关闭 | 正常发现与超时路径仍显式等待/回收；差异涉及future被丢弃或提前读输出错误。须结合实际调用/有效输入判定，不宣称已实测实际泄漏 |

当前Tauri discover_toolchain直接await toolchain.discover；report_of先读stdout再wait，I/O错误有提前返回。没有为此新增产品取消入口；新测试或等价判断由54修复者按契约决定。

## 原报告差异与范围

见[原报告对应](original-comparison.md)：同文行167/419在旧81edd161对应163/390，原报告都标KILLED。提交和范围不同，不追认旧失败原因；本批逐次原始测试输出支持当前SURVIVED结论。

显式skip忽略TERM的fork风暴测试a_hung_login_shell_whose_children_keep_forking_leaves_nothing_behind，普通单sleep超时测试仍保留。canonical名单另skip两个默认ignored helper，其父测试照常通过隔离参数启动。未启动默认宿主/数据区、真实模型、Keychain、签名或TCC操作。

- 原始批次：checks/resume4-54/mutator-toolchain.{txt,jsonl,jsonl.d/}
- 完整投影：summary/resume-4/toolchain-final.json
- canonical：checks/manual-toolchain-resume4/；恢复：checks/restored-toolchain-resume4/
- 重读：checks/freeze-recompare-resume4/、checks/freeze-raw-toolchain-resume4.json

结合续跑3，54当前39/44个位点有新结果：36个实际测试失败、2个本文件存活、1个存储错误列号等价。平台macos.rs的5点仍未跑。
