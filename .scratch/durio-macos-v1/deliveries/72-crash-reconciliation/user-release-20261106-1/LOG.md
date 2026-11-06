# 72-A 用户确认解除占用

基线 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`；分支 `codex/p1-72-user-release`。只操作本树及新合成数据；不接触真实默认区、模型、Keychain、签名或 TCC。

- 读取 AGENTS、testing/domain/research/issue-tracker、术语表、ADR 1/2、72 与全部设计裁定、47 相关契约和 Testing Decisions、10/9 生命周期与文件归属决议。
- 采用 implement-spec、ub-mode、tdd。新增 app-only 事实，保留原 ProcessCollection 与执行结局；控制协议版本不变。
- 先建立类型与返回空列表/拒绝确认的入口占位，再写真实 Host 与 UI 请求行为回归；未实现登记或释放行为。先保存有效 RED。
- 设计：启动事务只登记原宿主遗留、已交出但身份不足的对象快照。确认绑定恢复身份、Run、ToolCall/实例；说明与显式用户动作必需。用户裁定与批次结果在同一事务提交后，才移除该对象持有的恢复写入归属。其他未决对象继续阻塞。
- 平台现有接口只能按已知 PID/组/会话观察，没有同目录清单能力；展示已存 PID/启动时刻/Pending 成员线索及能力限制，不扩大进程扫描或读取命令行。

- 首次格式化命令从apps/desktop错误cwd使用根相对路径，prettier零匹配失败，未改变文件；随后在根目录点名格式化。
- `frontend-coverage-1` 计划误用了runner不支持的cwd字段，根npm test意外进入workspace TS与scripts；确认shell PID64766/PPID64601/lstart14:37:51和本树cwd后单PID TERM，阻止后续cargo。保留该无效/中断记录，不当作前端或Rust验证。改用明确process.chdir的Node wrapper再执行前端c8。

- 更正上述阻断判断：TERM后已派生npm子链继续，意外Rust完整运行769 PASS/1新72测试失败/18 ignored；观察到cargo1453 PPID1后复核时已退出。此运行不符合约定资源窗口，已即时向协调者说明；不当作有效RED。后续原始stdout/stderr在RUNNER_ERROR后继续追加，完整final hash另存invalid-root-coverage-audit.json，保留原receipt不改写。
- 修正后的前端coverage-2通过；新增TS/TSX与RunsPanel改动函数CRAP均<10。首轮UI mutator 18杀死/3存活，补说明1000字边界及记录数字0后第二轮21/21杀死；保留首轮存活。原生双guard/无模型方案见NATIVE-PLAN.md，尚未构建或启动。
