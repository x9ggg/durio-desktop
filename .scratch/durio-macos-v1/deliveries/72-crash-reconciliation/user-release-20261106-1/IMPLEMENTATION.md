# 用户确认解除遗留对象占用

72-A 把用户的停止确认保存为独立事实。原命令的 unknown/真实 exit/output 和原 `ProcessCollection` 保留；用户确认后的 Pending 也不变成 OS Collected。显示使用「用户确认、未经核对」，确认只解除该对象的 Workspace 写入归属，不接受改动、生成验证结果、重放命令或恢复旧授权。

## 事实与入口

`process_recovery` 保存恢复 ID、对象种类/ID、原对象 binding、登记时刻，以及可空的用户确认时刻和说明。binding 包含原 Run/实例、命令、目录、已存 PID/启动时刻、交出/结束时刻和 collection。重开复用同一恢复 ID；原对象变化后旧确认仍可读，但 `applies=false`，不能豁免当前未决 writer。

登记只发生在启动恢复事务中，要求原 Run 和对象已结束、命令已交出、collection 为 Pending，且 PID 或启动时刻缺失。已核对对象、身份完整对象、当前新执行不经此入口解除。UI 展示的成员 PID 只来自原进程组历史记录，不证明工作目录相同；不新增全局扫描、读取当前进程命令行或发送信号。

新增 app 类型 `RecoveryTarget`、`ProcessRecovery`、`UserProcessRelease`、`ConfirmProcessRelease`；ToolCallView/TerminalInstanceView 可选增加 `userRelease`。Tauri 命令 `process_recoveries(runId)` 查询，`confirm_process_release(request)` 确认；control 协议没有新消息，版本仍为 11。请求绑定恢复 ID、Run 和 ToolCall/实例，必须显式勾选停止并填写 trim 后 1–1000 字说明。

## 占用与事务

RunManager 按 `Holder` 保存恢复 WriteSlot 的 Arc。不同对象可共同持有同批次 lease；解除一个对象不会移除其他持有者。`canConfirm` 同时要求当前持久 binding 有效、对象属于本次恢复 map、其真实 lease 槽已填入；填槽后发送 RunChanged，供 UI 重新查询。

查询和确认统一按 recovered_holds → CoreStore 获取锁。确认在仍持实际 lease 时重新检查目标，并在同一 SQLite 事务内保存用户事实；若本 Run 已无其他未决 writer，再捕获和记录尚缺的完整基线批次结果。已有历史结果不覆盖。任何捕获/SQL/commit 失败都不移除内存占用；内容寻址 Blob 的已保存字节可能保留，不冒充核心记录事务已提交。

事务 commit 成功后才移除该对象的 Arc。HeldBatch 最后析构仍沿正常结算入口；该入口先查未决 writer，再对已有持久结果成功返回，不重新 capture/INSERT。后继重叠 writer 取得 lease 时，确认和结果已经提交。重开使用同一持久门禁跳过有效用户确认对象；Pending、原执行结局和历史 result 不改写。重复同内容请求返回原确认时刻；过时、换目标、换说明或原对象变化的请求拒绝。

恢复登记失败沿 RunManager::start 的既有 Result 传播，Relay/执行管理器不建立，Host 启动返回诊断。没有新增允许执行的 fallback 状态。

## 迁移与现有行为

本票新 SQL 原文在集成后追加为 M36；75 的稳定服务身份/价格 M35 和此前 M1–34 原文原位保留。旧库升级夹具必须真实撤掉后续 schema：先移除本票四个视图和空表，再复用价格身份降级 helper，不能仅回退 user_version。

UNSETTLED_WRITERS、批次结果捕获、Review/Restore 与 Run 未决展示共用当前有效用户事实。未确认 Pending 的跨重启占用、历史 result 的未决审阅/恢复门禁，以及 KnownCollected 后正常放行保持。自动收束仍使用原有完整进程身份规则；本入口的零 signal 观测独立验证，不能拿正常生命周期的受控信号代替。

产品实现已本地提交 `93e596a949f8928774d907c101f8b15f53918a01`，正常完整hook PASS；72仍open待独立merger。精确 RED/GREEN、同步与已运行/未运行的检查分别见 `LOG-continued.md`、`SYNC-RESULT.md` 和各 `checks/`，没有声明实际用户接受或真实默认数据区释放。
