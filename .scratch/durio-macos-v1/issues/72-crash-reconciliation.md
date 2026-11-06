# 72：崩溃后核对活动并明确恢复

ID: 72
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-06 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-72-crash-reconciliation，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 66, 71
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-06（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 核对已接受操作、进程、授权和未知效果；先落实停止意图，重建须用户明确继续，不自动重放副作用。

**Blocked by:** [66：将服务接管为 Background Job](66-background-job-handoff.md)、[71：重开后查询历史与完整 Trace](71-history-and-trace.md)。

## Acceptance criteria

- [ ] Gateway 崩溃或断开时阻止新调度并收束可控活动，按既定退避规则重启控制服务；连接恢复不等于原执行已经恢复。
- [ ] 应用／Provider 重启先恢复持久记录，再核对 Accepted 操作、实际进程、文件版本、授权、审批及未知副作用，缺段与无法核实的事实保持未决。
- [ ] 已记录的停止、撤销与停用意图优先落实，旧审批失效，旧快照不能复活已撤权访问。
- [ ] 只有能够核实同一活执行时才重连；需要重建则由用户明确继续并创建新 Run，不自动重放工具、恢复旧批准或启动服务器。
- [ ] Background Job 与普通 Run 分别核对身份、占用和监督状态，PID 复用／孤儿／身份不明不会被误接管或误杀。
- [ ] 自动＋实际强杀／重启验证已提交记录保留、未知效果展示、旧批准失效与明确恢复；产品进程崩溃证据不夸大为断电一致性。

## Scope and verification

只落实 P1 进程与执行恢复，不扩展跨主机、远程或完整备份产品。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 10](10-execution-lifecycle.md)、[票 19](19-storage.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)、[票 7](07-agent-gateway.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 56 交接（协调者登记）：当前一个 Gateway 只有一条控制连接，进程级断线重连未实现；宿主事件循环 `select!` 可能先处理断开、后处理同一连接上已收到的帧（这些事件只记录不生效），建议断开时先排空帧通道；强杀后未结束的 Run／ToolCall 在核心库仍为 `running`，重启核对由本票承接。
- 2026-11-04：票 58 交接（协调者登记）：继续核对不通过时宿主答复 `needsRebuild`，不建新 Run、不交出结果；以新 Run 重建的入口由本票承接。宿主崩溃时未结束的暂停在重启后由 `a_pause_left_open_when_the_app_last_stopped…` 核对，但 Run 仍显示「运行中」，属本票重启核对。
- 2026-11-04：票 59 交接（协调者登记）：监督器丢失前没收到 `Started` 的命令身份不明，当前永久保持 Workspace 占用，须由本票在重启后核对。
- 2026-11-04：票 64 交接（协调者登记）：宿主重启后终端实例记为丢失（实例丢失原因为「应用退出，终端实例的执行监督器已关闭」），其进程实际存活与否须由本票重启核对，不得自动重启终端进程。
- 2026-11-06：票 65／66／71 交接（协调者登记）：65——应用退出时 Run 的一次性 bash 命令存活 5 s 以上（`close_supervisors` 只关不等，退出协调属 73，重启后核对属本票）；Run 的服务实例 `terminal_instance.run_id`。66——Background Job（`background_job` 表，迁移第 30 条）持有作业授权与写入归属，作业依赖的 keep 批准只在内存、作业表未记批准 id，重启后作业实例记为丢失；作业重启沿用作业授权未实施。71——启动时遗留 `inFlight` Attempt 已记为未记录（`attempt.abandoned_at`，迁移第 32 条），重开后 Run 仍显示「运行中」由本票核对。
- 2026-11-06：前置已关闭，认领实施；本票分支 `codex/p1-72-crash-reconciliation`。未推送、未写 GitHub。

- 2026-11-06：独立整合复核连续发现并隔离了两类已确认缺陷。重复重开丢失实际写锁已在票树修复，Gateway的非回收等待已适配；最终merger又以真实Host/Review复现 Pending Job仍持锁但旧结果可展示并接受，首RED为 `checks/final-merge-20261106-1/prior-result-review-red`。新修复在票树 `5ef5c92b` 继续，必须保留历史结果并对当前接受/恢复门控使用持久未决事实。候选未FF，72和73仍开放／阻塞，用户A/B决议不受本缺陷处理替代。
