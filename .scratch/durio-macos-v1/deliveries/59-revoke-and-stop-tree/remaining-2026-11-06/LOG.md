# 票 59 剩余覆盖行动记录

- 基线 `ba1c29bf12844447f220ae22a6a67538f1574988`，分支 `codex/p1-fix-59-remaining`；初始 Git 干净。仅本树、59票与本交付目录。
- 已读取项目约定、47/59、领域决议、implement-spec/ub-mode/tdd；最新任务边界覆盖旧简报的清理、模型署名及推送要求。
- 精确归属核对：RM19、host supervisor6；58额外RM2仍缺有效测量，仅在59归档测量，不修改58tracker。
- 复用 repair-2026-11-06 的4历史SURVIVED与relay timeout的后续canonical K；Gateway两个bool pattern保留编译INVALID，交换强杀事实的有效K另列。旧cap/cap2不运行。
- 新增有限寿命监督器协议夹具，经真实RunManager入口核对停止、Run结束、迟到结果与占用。夹具不执行模型命令，不产生fork或忽略OS TERM；实际占用组只用自行创建的自然到期sleep，不发送信号。
- 原 each_probe 补缺失实际exit的断言，正式 red-unknown-exit 为 TEST_FAILED（确切诊断：a missing command exit cannot prove the negative isolation check）；随后仅改 refused 匹配必须 Some(exit)。Code0仍拒绝、非零Code与明确Signal保持既有非成功语义、None拒绝；没有编造退出或改写过程事实。
- 首轮保留：3个运行因baseline/mutant timeoutMs字段不同而compare INVALID；其中begin_stop key.0→key.1的原始PASS揭示夹具会把Provider超时后release补发的Stop当成即时停止。runner遇重复源码行按安全检查停止，source恢复hash一致。r2统一900s，按精确坐标施加；暂停Tokio时钟观察真实Stop帧，宽限未推进前必须收到。不改写首轮。
- 两处release安全网加法变异现均有效K：第一处在后台任务Duration下溢后无法按上限关闭不答复的监督器，显式比较只使用用例的用户可观察断言（r2-timer-visible.report），不以后台panic本身作K；第二处提前关闭控制通道，丢失仍在有效宽限内的真实退出5。旧等价概述被本次有效证据替代，历史保留。
- 上条显式比较的结果更正：r2-timer-visible.report为INVALID。Cargo解析只保留同段首个panic（后台Duration下溢），因而不认识后面的主用例用户断言。原r2该点report是K；原stdout同一失败目标确有“the safety net must close...”主断言失败，已人工核对。未改工具、未覆盖任一报告，不把新的INVALID说成K。
- r2测完23点：hold_if_unsettled Run身份变异仍存活。核对显示写批次Settle::record也发原Run通知，掩盖命令自身漏通知；补只读read真实入口（无Change Batch）隔离独立失效方式。仅新增覆盖，无生产修改。r2最后4个sup点因格式化坐标变化安全停机，hash已恢复；r3续4点并只复测notify存活。
- 剩余25个59点：22有效K、2字段类型不兼容COMPILE_INVALID、1rule_version占位等价S；58两个RM遗漏点均K。新None guard回退canonical K；最终恢复后7测PASS。真实范围仅有限sleep、协议夹具，原生OS进程边界复用既有10+9手工K与有限后代证据，没有声称新的真实模型或OS命令结果。
- r3一元否定脚本误删!=的bang造成COMPILE_INVALID，r4正确匹配!(?!=)后该点K；错误补丁和原输出保留。
- 当前CRAP通过透明workspace rustc wrapper仅对durio_desktop --test加instrument-coverage，真实each_probe命中当前fn；Code0/非零Code/Signal/None均覆盖，refused覆盖100%、CC4、CRAP4.0。初次cargo rustc多target拒绝保留；新coverage-harness-2 PASS。dryer0.8无候选，mutator扫描与逐点手施证据归档。
- normal pre-commit pnpm check已按code-commit-input绑定的暂存树启动；原始日志code-hook.txt实时保留。
- 代码提交 cd2aa4493e594f78d90a2025cb2042a8fcd111cb 正常hook通过：desktop757/0/18ignored、platform lib32/0、supervisor native28/0，其余workspace零失败。code-commit-result核对实际tree==受检index、三个源码hash不变。只读lsof cwd/命令路径盘点本树PPID1为空；没有清理信号。追加59票和结果，State保持open，未改其他tracker。
- 为保留本次指标原字节，仅显式暂存本交付目录的一份LLVM profraw（不是默认工作目录产生的文件），profile-bindings记录hash；原始profdata/LCOV/编译输出/wrapper与metadata一并归档。工作树保留，尚未整合，不清理源码、证据或target。
