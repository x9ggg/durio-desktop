# 64：未变异session查询RED与安全对照（续跑12）

固定产品1122a57c，执行HEAD6d566c7d只多冻结归档。独立只读探针证实：查询调用者自身session时，macOS的PROC_ALL_PIDS真实返回PID0；getsid(0)采用调用者语义，因此进入目标session分支，running_process(0)再以EPERM失败，整次session_members返回错误。父调用者查询自己新建的独立有限寿命子session则通过。此批没有执行任何mutant，没有修改产品或tracker。

| 回执 | scope | 实际结果 |
| --- | --- | --- |
| readonly-probe-baseline-0 | 继承调用环境，组／不存在组／自身session | 前两项PASS，自身session TEST_FAILED；预检失败保留 |
| readonly-probe-baseline-1 | 测试二进制独立新session，同三项 | 前两项PASS，自身session TEST_FAILED |
| readonly-probe-diagnosis-0 | 独立新session，同三项，打印匹配PID诊断 | 前两项PASS，自身session TEST_FAILED；phase red |
| readonly-probe-diagnosis-1 | 独立新session，仅自身session，完整PROC_ALL前缀 | TEST_FAILED；phase red；caller62995／SID62995 |
| readonly-probe-child-baseline-0 | 父调用者查询自己创建的独立sleep3 session | 1／1 PASS；caller73062／SID73062，child73434／SID73434 |

完整诊断的C调用返回4472bytes／1118项，缓冲初值为-7，返回前缀无-7；PID0位于index1110，确属内核写入的返回项。原始前缀及selected_pid=62995、selected_pid=0的getsid与running_process结果在checks/readonly-probe-diagnosis-1/stdout.txt及其原始readonly-tests.stdout，两处字节链已回读。PID62995的正身份正常可读；PID0的getsid等于62995，running_process返回PermissionDenied／EPERM。

精确源码见checks/readonly-source-1122：macos.rs:143迭代list_pids(PROC_ALL_PIDS,0)，145–146直接将返回PID传给getsid与running_process；list_pids:401–409保留了这个0。Platform接口lib.rs:76–78规定返回目标session的运行进程，没有排除调用者自身session。这里证明的是接口缺陷；没有执行stop或信号路径，也没有声称发生实际误发信号。

子session对照由父测试进程直接启动固定/bin/sleep 3，在pre_exec只调用setsid。查询前后以独立proc_pidinfo/getpgid/getsid确认已知child73434身份、启动微秒、组与session保持一致，返回恰为[73434]。child由已知Child句柄正常wait，exit0。返回列表只用于断言，从未用于清理。该对照界定更贴近实际终端调用的父→子路径，不抵销自身session的RED。

五次库构建的macos.rs SHA均为083e543467306adcb864124845533472045a767daab8e74e51c11d51ac992a8f，产物rlib SHA均为9f645518b7e0a25715deccb142874bfcb1df21ba0da568655426c2ea02779075；Cargo记录fresh=false，输入前后完全一致。各次runner和fixture的当时版本均独立快照，旧预检不被新fixture覆盖。

这是独立API探针，未运行原维护session.rs（含KILL清理），未运行全platform或full desktop。每步编译／测试预算180秒，禁core；五次native测试没有超时、信号、TERM或BLOCKED。监督器smoke另有一次自建Python超时，只有归属明确的单PID TERM，独立列出，不计为产品失败。原始6组17步stdout／stderr的SHA、5份标准回执及输入快照、旧11批2344份文件均已回读一致。

session_members3与list_pids6这9个枚举位点从未启动；失败baseline不能产生KILLED。协调者将交fresh64修复，后续必须固定修复候选并先通过各自scope基线，明确区分修复前后证据。remaining-sites.md及remaining-site-checkpoint.json列出所有111个剩余归属／旧INVALID行及安全边界，防止重复1–12批。

本阶段冻结后让出slot，原始材料、target与工作树全部保留。55／56／57／60／61受影响范围等待票72／Gateway修复后的候选，再按实际源码、依赖和scope漂移续跑；64由fresh64接管。
