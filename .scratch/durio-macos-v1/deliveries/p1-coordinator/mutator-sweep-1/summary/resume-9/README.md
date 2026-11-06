# 56 EventStream：21点同步范围（续跑9）

固定产品1122a57c，执行HEADda603fd4只多归档。21个位点现在都有可归属测试失败：原批次18次具体失败，另3次编译阶段超时按精确位点补证得到canonical KILLED。原无效记录保留，没有追认为原批次KILLED；未重跑其余18个有效失败。

scope仅同步单测an_event_stream_acks_only_its_contiguous_prefix_and_lists_what_is_still_missing，直接检查连续确认、重排、缺口、跳过缺号与迟到忽略，不创建Fx、Gateway、应用数据区或子进程，不触及Gateway::terminate。全文件与1d17fb81逐字一致，只选21个纯状态机位点；其它5点未因同行文件归属而顺带计入。

| 函数 | 点数 | 当前结果 |
| --- | --- | --- |
| new | 2 | 具体测试失败 |
| receive | 1 | 原编译超时；精确补证KILLED |
| skip_missing | 4 | 3次具体失败、1次原编译超时后补证KILLED |
| release | 1 | 具体测试失败 |
| waiting_for | 1 | 原编译超时；精确补证KILLED |
| missing | 5 | 具体测试失败 |
| stop_acks | 1 | 具体测试失败 |
| acked | 6 | 具体测试失败 |

原批次537秒、22次start/end成对、SHA全部重读一致；新基线1测PASS。温基线0.659秒导致60倍截止仅39.536秒，331 <→<=、342 !=→==、363 delete !三次仍在rustc编译时超时，原始输出均没有running 1 test。监督器逐PID TERM回收本次cargo/rustc共6次，0 BLOCKED，没有组信号或KILL。三处精确补证建立同scope新基线后产生标准check:evidence run/compare，全KILLED，冻结前重比内容一致。恢复源码原字节后同scope1个预期测试PASS，产品路径git diff为空。

## 后续编译预算

协调者明确要求新Rust批次保留60倍规则，并设置最小编译预算，避免重复制造亚秒温基线下的编译超时。新工具scripts/mutator-safe-compile-budget.py支持MS_MIN_LIMIT、MS_TIMEOUT_REASON，记录requested timeout、实际limit、minimum_compile_budget与理由。未来Rust调用设置MS_MIN_LIMIT=180，使用min(max(60×baseline,180s),900s)。当前原批次与旧runner不改。

独立Python smoke以requested=0.01秒、floor=0.5秒验证：0.15秒命令正常结束，3秒命令在下限时超时，仅对已证明归属Python子进程逐PID TERM，0 BLOCKED。该smoke不使用Rust或共享target，单独保存日志与raw；它的1次Python TERM与原批次6次编译进程TERM分列。未来实际180秒值由新调用者显式设置并由每次start记录。

## 票据范围

56目前33点中28点有实际失败依据：续跑7的store/events 7点（固定1d17fb81），加本批EventStream21点（固定1122a57c）。保留各自输入与scope，不代替整票宿主集成。尚未执行5点：seq_range:151 ==→!=；receipted:812 true→false；accept_new:926 false→true；event_fault:1561 true→false、1563 false→true。

旧8批清单2119个文件大小/SHA未变。原始checks/resume9-56，最终event-stream-final.json与event-stream-site-matrix.json；三处补证checks/retry-event-stream-resume9，恢复checks/restored-event-stream-resume9，回读checks/freeze-raw-event-stream-resume9.json与freeze-recompare-resume9。预算smoke在checks/compile-budget-smoke-resume9.*。
