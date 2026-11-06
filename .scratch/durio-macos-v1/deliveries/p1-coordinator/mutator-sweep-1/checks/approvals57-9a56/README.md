# 57新产品准备：9a7e／9a／93e，仍未运行

新worker的全部306份非归档产品文件来自固定source `9a569dbeca10dec31ea7865307722a48147fd8fc`；已核它与product `93e596a949f8928774d907c101f8b15f53918a01`、最终int `9a7e15f98c96efae1587924073c0e9f8237fe60c` 的产品树完全相同。随后只应用本目录四文件measurement fixture，包含新的collection／监督器退出proof。没有沿用a4e的M36前依赖。

**真实Git身份另计。** sweep仍为自身归档分支，未FF／merge／重写；不能称其产品工作区全树已经9a7e。实际receipt使用本次归档后冻结的真实sweep HEAD，从新baseline到六点、比较、恢复结束均不移动。被测产品以完整 [source-manifest.json](source-manifest.json) 的306份源文件SHA／mode及fixture绑定。见 [binding-plan.json](binding-plan.json)。当前Rust／测试／native启动数均为0，实际运行仍需新窗口。

新worker：

```text
/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutation-workers/approvals57-9a56
```

当前 [fixture.diff](fixture.diff) SHA256：`f12cc56cc22f0e933058c40492b3359419ba6219a871d42140f2b359e44835dd`。
重点新增proof差异为 [resource-proof.delta.diff](resource-proof.delta.diff)，SHA256：`3bce9a14c088586da2904a3d3362b2c4de6ba22e5369567fab627507ab9d0654`。它是与已审a4e helper的差异，不需要重读旧方案。

## 新增资源proof的确切条件

- 先保存每个ToolCall真实的collection、process_leader、state、grant、supervisor_pid、user_release及Run gap。任何INVALID也保留实际快照。
- pid／grant均有登记的有限工具：要求正supervisor PID、原始 `ProcessCollection::Collected { forced: false }` 及正process_leader。Pending、缺失、forced或身份不完整均INVALID；用户解除不能替代OS收束。
- PID只来自本次新临时库的Run：Run Workspace在本fixture project下，Tool Workspace与Run一致、executor为executionSupervisor。正常消费Fx.shutdown之后，才对这些已登记正PID调用running_process，所有PID共用5秒预算；记录pid、Run／Tool关联、start／group及最终not-live观察。只读，不回收、不枚举全局／组／session、不发信号。仍live、观察错误或期间身份改变均INVALID。
- pid／grant均None且有独立无派发／副作用快照、没有矛盾的leader／collection时，Running业务行原样保存；不强制业务终态作为资源gate。业务断言仍用shutdown后重读的最终RunDetail。

成功的同目标捕获还须有 `dispatched_tool_count`、`all_dispatched_collected_unforced=true`、`registered_supervisors_not_live=true`、`supervisor_wait_signal_count=0`及逐PID观察。零派发时明确记录count0，不冒充执行成功。原有Run／Attempt终态、空Terminal、有限命令白名单、登记fake无live及外层command_complete要求保留。

生产Gateway／Supervisor／FakeUpstream的OwnedChild策略原字节不变；self_check既有合成home安全路径复用。外层wrapper原有独立异常监督仍跟踪本次后代，仅身份／start／cwd匹配的正PID才可能TERM；它不是新增supervisor观察。任何外层介入、超时或缺失proof都INVALID，不能靠清理补成有效收束。正常产品OwnedChild信号不计作“系统零信号”。详见 [proof-comparison-policy.json](proof-comparison-policy.json)。

另有 [command-binding.delta.diff](command-binding.delta.diff)：只加 `DURIO_TEST_SUPERVISOR` 必须缺席的前置条件，防止继承旧binary override。原test_support helper会在当前worker源目录构建durio-supervisor；其生产Child／构建函数未改。当前环境该override不存在。wrapper SHA为 `942943a9ddd64c11594c397500065ead2413fbb96b754854bc5ddbbb8cadce5c`。

## 当前approved六点

唯一实际提议scope：

```text
run_manager::tests::approvals::an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved
```

| ID | 新行／变异 | 指定同目标诊断 |
| --- | --- | --- |
| a01 | answer_approval:1074 `.0 -> .1` | answering an approval notifies its owning Run |
| a02 | authorize_tool:2097 delete `!` | an approved unchanged resource executes its finite command once |
| a04 | authorize_tool:2098 delete `!` | an approved unchanged resource executes its finite command once |
| a05 | approve_access:2186 delete `!` | outside resource requests an approval |
| a06 | ask_user:2205 `+ -> -` | approval deadline follows its request |
| a07 | await_decision:2232 `+ -> -` | approval stays pending before its configured deadline |

`commands/approved.baseline.json` 是新实际driver；`plans/approved.{baseline,mutant}.json`只有phase不同。仍为真实Manager→Gateway/Pi1.4.0→本机FakeUpstream，唯一项目命令是有限cat／echo，全部文件和home为合成对象；没有GatedSupervisor、FIFO、长服务、Terminal、无限fork、手工group／KILL或真实默认区／凭证／模型。

11点均按新源码原生函数/token重映射，行号整体−6，函数体SHA均与a4e相同；[source-map.json](source-map.json) 保存旧／新行、字节范围、函数SHA、单点diff和精确FQN。其余5点仅静态准备，两个记录错误scope仍先独立baseline诊断：资源proof有效的业务失败可报候选RED，失败baseline不运行mutant，不当K。55两点仍为历史只读列项，未加入当前队列。

## 绑定、适用性与检查

新M36／启动恢复／store读取／protocol依赖全部取自新pin，差异见 `source-drift.diff`／json。生产函数及Child语义与新pin逐函数核对，不套旧run_manager.rs整文件SHA。306原始产品文件加fixture后逐文件核对，六个精确测试名和11个原生位点均确认；Python AST、四文件及11份mutant文本tree-sitter、四路径独立git apply --check均通过，未做Rust类型检查。补丁检查在确切私有短根下的独立source-only目录进行，非嵌套Git目录的skip假通过。

旧a4e目录及所有3235份既有sweep归档SHA不变，旧worker／binary／raw／coverage／target未删除。ordinary4／context3七点的五个目标函数体也未变；其实际输入是新临时数据、无ToolCall、无重启／用户恢复／解除事实，结果按原receipt身份及该范围复用，不机械重跑，更不宣称覆盖新72错误路径。依据在 [completed-scope-applicability.json](completed-scope-applicability.json)。

短根仍为 `/private/tmp/d15-key84e7j`，0700／uid501／inode221021922；socket实际拼接源码逐文件hash复核，最坏74／71 UTF-8 bytes <104。ENV复用incremental0、jobs2、threads1及固定Node/Pi；新scope不能拿旧baseline比较。实际前须空间≥5GiB、target无人使用、所有源／fixture／plan／runtime／短根SHA及真实HEAD复核。先新baseline有效PASS且包含新增proof，再按明确窗口连续六点、每点finally恢复SHA／touch及最终同scope恢复PASS；任何S／INVALID／候选baseline RED先保留报告。

估计新产品baseline约1–4分钟，六单点与恢复约4–10分钟，总约5–14分钟warm target；wrapper仍900s／命令上限。本次没有启动其中任何一次，等待协调者核新diff和绑定后给窗口。
