# 57 approved六点：有效6 KILLED，baseline／恢复PASS

仅执行approved唯一FQN，共8次exact cargo test：新baseline、a01／a02／a04／a05／a06／a07、最终同scope恢复。真实receipt Git身份全程固定 `9adbb0683a75d0e1f56839d524fa17276a924cd8`；worker的306份产品基底来自9a／93e，与最终int9a7e同一产品，随后应用冻结fixture。未称sweep产品工作区全树已经9a7e。fixture SHA始终为 `f12cc56cc22f0e933058c40492b3359419ba6219a871d42140f2b359e44835dd`。

| 位点 | 指定同目标诊断 | 真实派发数 | 结果 |
| --- | --- | --- | --- |
| a01 answer_approval:1074 | answering an approval notifies its owning Run | 1 | KILLED |
| a02 authorize_tool:2097 | an approved unchanged resource executes its finite command once | 0 | KILLED |
| a04 authorize_tool:2098 | an approved unchanged resource executes its finite command once | 0 | KILLED |
| a05 approve_access:2186 | outside resource requests an approval | 0 | KILLED |
| a06 ask_user:2205 | approval deadline follows its request | 1 | KILLED |
| a07 await_decision:2232 | approval stays pending before its configured deadline | 0 | KILLED |

六次均为该唯一目标的真实TEST_FAILED，预定诊断来自同目标默认捕获；compare均KILLED，另核实际资源和失败含义。a02／a04保存声明资源guard的NotStarted事实；a05保存无approval且Run自然结束的事实，没有把观察等待超时当K；a07保存Expired事实。每点finally原字节恢复并touch，源SHA核对后才进入下一点。

baseline、a01、a06、restore四次实际派发均有原始 `ProcessCollection::Collected { forced: false }`。正常消费Fx.shutdown后，仅对已登记且归属本fixture的supervisor正PID只读观察为不live，PID／Run／Tool关联和观察原件都在同目标捕获内；新增wait信号数0。四个零派发点明确记录count0及独立无派发快照，没有把业务终态当成无条件资源gate。所有Run／Attempt终态、无Terminal、登记fake无live；外层command_complete正常、无额外回收。正常生产OwnedChild停止／drop信号保持，未声称系统零信号。

新baseline于 `2026-11-06T14:57:54.049Z`–`14:58:56.561Z` PASS，receipt SHA为 `a9212c968b0f1d48b3eda1b0171f6f7ef23465b0691283841c3f43abd79ed38a`。最终恢复于 `15:10:23.095Z` PASS，receipt SHA为 `702554c7f6dd91ff0469d4cce1817ee8ce98d709fd5bc2793549095ed3ac6673`。preflight空间6.360GiB，target无使用；每点继续前仍核≥5GiB。15:10:59.104588Z后检cargo／rustc／rustdoc／本target执行者及精确lock／supervisor handles为空，明确释放Rust给73，其后没有Rust。

[approved6-results.json](approved6-results.json) 绑定8个receipt、24份原始artifact、6个compare报告、实际起止、诊断、派发数及监督器观察。`execution-approved-1/`保存preflight、applied diff、恢复SHA／mtime、完整review、sequence及释放回执；`runs/approved/`保存原始stdout／stderr／plan／receipt。新增SURVIVED／INVALID均0，没有盲重跑或改产品。

全程同一参数／scope／ENV／inputs／runtime／私有短根身份，threads1／jobs2／incremental0未变。结果不替代其余scope、M36恢复／用户解除事实、fullhook、native或真实模型验收。3235份更早归档及当前准备材料原字节未改；ordinary4、context3、memory10、59／64、4旧compile INVALID和m11没有重跑。

窗口释放后卷因空间压力达到100%，首次RESULT文档写入失败，尚未创建该文件；当时8份receipt／24产物／6报告已完整保存，随后只读重算SHA仍全部通过。该归档写入问题不是测量INVALID，诊断单列 `archive-write-first-failure.json`。root随后仅按Mach-O OBJECT／inode／mtime／in-use核验回收旧194393个rcgu.o中间对象，保留最终binary／dylib／rlib／rmeta／coverage／source／evidence；没有将逻辑大小宣称为物理释放量。空间恢复后才补本文和归档提交，没有重跑测试。

[remaining-after-approved6.json](remaining-after-approved6.json) 记录余33 Fx＋home1：57五点、56两点、61二十四点、55两点，另55 home1。57剩a03／a08／a09／a10／a11已有新source静态计划；两条记录错误先独立baseline诊断，失败不当mutant K。其余静态计划保留，本轮不实际运行；61 F1由既有执行者准备，外部旧e937包不能直接当新72基线。本轮交回可合并归档后结束，后续Rust须新窗口。
