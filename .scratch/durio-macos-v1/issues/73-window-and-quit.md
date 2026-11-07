# 73：关窗继续与协调退出

ID: 73
Type: task
Status: ready-for-agent
State: open
Assignee: Codex（fresh implement73_window_quit，gpt-6.1-sol max）
Blocked by: 72
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（73-A 已实施并通过本地检查，待独立审阅与整合）
Updated: 2026-11-07（实施交付，保持 open）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 重开窗口恢复真实视图；退出协调缓冲、Run、终端和后台作业，强退留下可核对记录。

**Blocked by:** [72：崩溃后核对活动并明确恢复](72-crash-reconciliation.md)。

## Acceptance criteria

- [ ] 关闭窗口后应用继续维护活 Run、终端与 Background Job；重新打开只恢复视图，不重复启动活动或新建执行身份。
- [ ] 退出前展示并处理未保存缓冲、活动执行和后台资源，用户取消退出时保留真实状态，不静默保存或丢弃内容。
- [ ] 确认退出后协调收束并记录实际结果；仍未确定的资源明确保留未决，不把关窗、信号发送或控制连接结束当作已完全退出。
- [ ] 强制退出留下异常与未决事实，下次启动交给恢复流程核对，不自动重放工具或作业。
- [ ] 自动验证状态与控制路径，并在实际 macOS 窗口中确认关窗／重开／退出不同语义，覆盖有脏缓冲及后台服务的场景。

## Scope and verification

只完成既定单窗口应用生命周期，沿用现有任务／缓冲恢复服务。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 10](10-execution-lifecycle.md)、[票 22](22-project-workbench.md)、[票 20](20-workbench-prototype.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：回归修复交接（协调者登记）：Gateway 关机已改为进程组确认消失后等日志写完（`deliveries/p1-fix-gateway-shutdown-log/`）；执行监督器丢弃日志写入者句柄、`close_supervisors` 只关 socket 不等监督器收束，应用退出时监督器日志可能缺尾部——属退出协调，由本票处理。

- 2026-11-06：协调者交接。原生验收前先隔离真实数据区。72 的 UI 工具在应用退出后查询状态时曾无环境自动重启；后续受控壳在 Host::launch 前核对实际 data/cache 路径。关窗、Dock 重开及确认退出要观察同一受管实例；退出后回读不能让工具无条件启动默认 bundle。 事件与隔离复现见[72 原生实验记录](../deliveries/p1-coordinator/72-native-incident/README.md)。

## Question（2026-11-06，退出后仍有未决资源）

已确认的要求包括展示并保留未决、明确强退与干净退出的区别，以及重开后不自动重放。用户首次确认退出后，若收束时限耗尽仍有资源无法确认停止，需要裁定后续动作。

- 73-A（推荐，增加二次确认）保持应用打开并展示未决对象，用户再次选择“仍然退出”后才结束宿主。
- 73-B（不加二次确认）首次确认时说明这一行为，收束到期后保存未决事实并退出。

## Answer

用户于2026-11-06明确选择73-A。首次确认退出后，若收束时限已到且仍有资源无法确认停止，应用保持打开并展示未决对象；用户再次选择“仍然退出”后才结束宿主。未决事实继续持久保留，交下次启动核对。该裁定针对宿主退出，具体资源的占用解除沿用72的独立确认流程。

73-A裁定时本票曾等待72前置；72在本地关闭后，现已认领并在独立工作树实施（见下文Implementation claim），73仍保持open。取消或返回时保留已经发生的真实状态，实施据此核对。

## 实施前准备（2026-11-06）

[只读报告](../deliveries/73-window-and-quit/preparation-20261106/README.md)固定85def并列出真实接口、草稿400ms防抖与原生退出接缝。锁定Tauri／Tao源码表明默认macOS Quit需要核对独立原生终止入口，实施须覆盖菜单、快捷键与Dock，实际行为等待原生验证。技术适配沿用已确认的可取消退出语义。真实默认数据区事故和隔离要求沿用72记录。

## Implementation claim（2026-11-06）

72／72-A在 `13692fdb` 完成独立整合与协调核对后本地关闭，73的直接前置已满足。本票由fresh `implement73_window_quit` 执行者在独立分支／工作树实施；从本次认领记录所在的已验证集成候选出发。73-A已明确，不重新询问：收束到期仍未决则保持应用打开，只有再次“仍然退出”才结束宿主，未知事实保留。72-A的逐对象解除不自动代办。

[只读实施增量](../deliveries/73-window-and-quit/implementation-preparation-20261106/README.md)补齐异步终端启动受理屏障、全部Workspace资源、真实完成与日志链、最新Monaco快照和草稿put/drop竞态；其固定a54f准备记录不冒充实施或验收。当前73保持open；真实默认区禁止读取／修改，原生测试继续使用独立短identifier、实际data/cache/account-home守卫及socket长度核对，签名／真实凭证／模型／TCC仍按当次授权边界处理。

## Implementation delivery（2026-11-07）

[交付与验收证据](../deliveries/73-window-and-quit/RESULT.md)记录代码 `28ef9f08f80ad2ad3bbdf7125cf1ffc779639841`、普通钩子、自动并发与持久记录回归、真实隔离 macOS 窗口动作、质量结果及证据边界。实际 Dock 重开与 Dock Quit 未观察到；原生验证使用真实 Finder 重开、Cmd-Q、应用菜单和普通关窗入口，详见交付映射。票与验收勾选保持原状态，由协调者完成独立审阅和整合。
