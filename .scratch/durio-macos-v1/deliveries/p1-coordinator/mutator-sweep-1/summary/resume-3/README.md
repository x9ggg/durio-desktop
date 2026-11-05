# 54 store/toolchain.rs：修正口径复核（续跑3）

产品候选 `1d17fb81`；执行HEAD `f94cb3d255d7542d817950b3c2ed0900ba9aea18`，产品路径与候选一致。仅本文件9个位点，不据此宣称票54全部完成。

- 共享 target/mutator-target，timeout-factor60，单worker，CARGO_INCREMENTAL=0；逐PID TERM监督器。
- 324秒完成9个位点；基线155测试通过，2个默认ignored helper不计入通过。8个变异触发实际用例失败，1个SURVIVED；无编译错误、超时、零命中、TERM或BLOCKED。
- 唯一存活：`store/toolchain.rs:112 0→1`同描述第1个，即`kind: parse(0, row.get(0)?)?`的错误列号参数。不是第2个`row.get(0)`读列位置；第2个已被测试杀死。
- 与原54报告的等价项一致：`toolchain_tool.kind`有CHECK限制为node/npm/pnpm，合法行解析不会走错误列号分支；只改变解析失败的诊断列号，不构成新的重开理由。

## 安全范围与检查

- 显式跳过`a_hung_login_shell_whose_children_keep_forking_leaves_nothing_behind`：该夹具使用忽略TERM的4路fork/kill循环。未运行它，也未运行platform/process_group的fork循环。正常单sleep挂起夹具仍在范围，TERM可回收。
- test fixtures使用临时home、临时应用数据区和假登录shell；store startup的强退子入口必须从DURIO_TEST_*获取临时路径，缺参即停止，不回退默认数据区。
- canonical抽样86 `0→1`、102 `+→-`、113 `1→0`均KILLED；baseline与恢复检查均为155个预期测试PASS。三个比较已重读仍KILLED，10份逐次原输出哈希均匹配。
- canonical名单显式skip默认ignored的migrating_child_process／marker_update_child_process；其父测试照常执行并自行以隔离参数启动它们。

## 路径

- 原始批次：`checks/resume3-54/mutator-store-toolchain.{txt,jsonl,jsonl.d/}`。
- 完整投影：`summary/resume-3/store-toolchain-final.json`。
- canonical：`checks/manual-store-toolchain-resume3/`；恢复：`checks/restored-store-toolchain-resume3/`；重读：`checks/freeze-recompare-resume3/`。
- 前两次实际commit hook输出补存为`checks/commit-freeze-resume1.txt`、`commit-freeze-resume2.txt`，原始文件不覆盖。
- 后续未跑：toolchain.rs的30点、platform/macos.rs的5点；仍受5GiB启动门槛约束。
