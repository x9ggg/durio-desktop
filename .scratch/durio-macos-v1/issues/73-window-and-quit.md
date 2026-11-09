# 73：关窗继续与协调退出

ID: 73
Type: task
Status: ready-for-agent
State: closed
Resolution: completed
Assignee: none
Blocked by: 72
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选原生复核结果，保留原关闭；未同步远端）
Updated: 2026-11-07（退出修复经第二轮独立双轴复审，本地再次技术关闭）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 重开窗口恢复真实视图；退出协调缓冲、Run、终端和后台作业，强退留下可核对记录。

**Blocked by:** [72：崩溃后核对活动并明确恢复](72-crash-reconciliation.md)。

## Acceptance criteria

- [x] 关闭窗口后应用继续维护活 Run、终端与 Background Job；重新打开只恢复视图，不重复启动活动或新建执行身份。
- [x] 退出前展示并处理未保存缓冲、活动执行和后台资源，用户取消退出时保留真实状态，不静默保存或丢弃内容。
- [x] 确认退出后协调收束并记录实际结果；仍未确定的资源明确保留未决，不把关窗、信号发送或控制连接结束当作已完全退出。
- [x] 强制退出留下异常与未决事实，下次启动交给恢复流程核对，不自动重放工具或作业。
- [x] 自动验证状态与控制路径，并在实际 macOS 窗口中确认关窗／重开／退出不同语义，覆盖有脏缓冲及后台服务的场景。

## Scope and verification

只完成既定单窗口应用生命周期，沿用现有任务／缓冲恢复服务。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 10](10-execution-lifecycle.md)、[票 22](22-project-workbench.md)、[票 20](20-workbench-prototype.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：回归修复交接（协调者登记）：Gateway 关机已改为进程组确认消失后等日志写完（`deliveries/p1-fix-gateway-shutdown-log/`）；执行监督器丢弃日志写入者句柄、`close_supervisors` 只关 socket 不等监督器收束，应用退出时监督器日志可能缺尾部——属退出协调，由本票处理。

- 2026-11-06：协调者交接。原生验收前先隔离真实数据区。72 的 UI 工具在应用退出后查询状态时曾无环境自动重启；后续受控壳在 Host::launch 前核对实际 data/cache 路径。关窗、Dock 重开及确认退出要观察同一受管实例；退出后回读不能让工具无条件启动默认 bundle。 事件与隔离复现见[72 原生实验记录](../deliveries/p1-coordinator/72-native-incident/README.md)。
- 2026-11-09：最终候选原生复核（只追加，不改关闭状态）。在从 `78ce373d` 构建的隔离测试壳 N 中：⌘W 后主窗口隐藏，二次实例转交后重新可见；前台 ⌘Q 出现「退出 durio」审阅（取消／确认退出并停止活动），确认后 App 自然退出 0，监督器与 Gateway 收束无残留，`activeRuns=0`、`buffer_draft` 清空；normal-2 与 blocked profile 的退出同样 PASS。q2 原生原先只绑定 `51298c75`，身份过时，现由最终候选重新取得，不重开。关闭期间的批次行未出现（合成 seed 退出时无活动批次），未验证。[原生观察记录](../deliveries/p1-native-final-run-2026-11-09/OBSERVED.md)

## Question（2026-11-06，退出后仍有未决资源）

已确认的要求包括展示并保留未决、明确强退与干净退出的区别，以及重开后不自动重放。用户首次确认退出后，若收束时限耗尽仍有资源无法确认停止，需要裁定后续动作。

- 73-A（推荐，增加二次确认）保持应用打开并展示未决对象，用户再次选择“仍然退出”后才结束宿主。
- 73-B（不加二次确认）首次确认时说明这一行为，收束到期后保存未决事实并退出。

## Answer

用户于2026-11-06明确选择73-A。首次确认退出后，若收束时限已到且仍有资源无法确认停止，应用保持打开并展示未决对象；用户再次选择“仍然退出”后才结束宿主。未决事实继续持久保留，交下次启动核对。该裁定针对宿主退出，具体资源的占用解除沿用72的独立确认流程。

73-A 裁定时本票曾等待 72；72 在本地关闭后，本票在独立工作树实施，集成分支的状态见下方 Closeout record。取消或返回时保留已经发生的真实状态。

## 实施前准备（2026-11-06）

[只读报告](../deliveries/73-window-and-quit/preparation-20261106/README.md)固定85def并列出真实接口、草稿400ms防抖与原生退出接缝。锁定Tauri／Tao源码表明默认macOS Quit需要核对独立原生终止入口，实施须覆盖菜单、快捷键与Dock，实际行为等待原生验证。技术适配沿用已确认的可取消退出语义。真实默认数据区事故和隔离要求沿用72记录。

## Implementation claim（2026-11-06）

72／72-A在 `13692fdb` 完成独立整合与协调核对后本地关闭，73的直接前置已满足。本票由fresh `implement73_window_quit` 执行者在独立分支／工作树实施；从本次认领记录所在的已验证集成候选出发。73-A已明确，不重新询问：收束到期仍未决则保持应用打开，只有再次“仍然退出”才结束宿主，未知事实保留。72-A的逐对象解除不自动代办。

[只读实施增量](../deliveries/73-window-and-quit/implementation-preparation-20261106/README.md)补齐异步终端启动受理屏障、全部Workspace资源、真实完成与日志链、最新Monaco快照和草稿put/drop竞态；其固定a54f准备记录不冒充实施或验收。认领时 73 保持 open；真实默认区禁止读取／修改，原生测试继续使用独立短 identifier、实际 data/cache/account-home 守卫及 socket 长度核对，签名／真实凭证／模型／TCC 仍按当次授权边界处理。

## Implementation delivery（2026-11-07）

[交付与验收证据](../deliveries/73-window-and-quit/RESULT.md)记录代码 `28ef9f08f80ad2ad3bbdf7125cf1ffc779639841`、普通钩子、自动并发与持久记录回归、真实隔离 macOS 窗口动作、质量结果及证据边界。实际 Dock 重开与 Dock Quit 未观察到；原生验证使用真实 Finder 重开、Cmd-Q、应用菜单和普通关窗入口，详见交付映射。实施树交付时保留 open 与原验收勾选；下方是集成分支的关闭记录。

## Closeout record（2026-11-07，本地技术关闭）

协调者逐项核对五条验收、73-A、质量与普通产品 hook 后，独立 merger 将干净 INT 从 `f7f7e4b4` 快进至来源 `7dfd0a07cd7c141468e624babb418bc1c058b5ee`（产品 `28ef9f08`），逐项验证 5,193 个合入路径。按本轮授权，集成分支将 73 本地 closed／completed 并清除认领；[整合报告](../integrations/73-window-quit-2026-11-07/README.md)绑定 tree、普通 hook 原件、权限及来源保留证据。

[实施交付的五项映射](../deliveries/73-window-and-quit/RESULT.md)覆盖真实缓冲审阅与取消、活对象关窗续存、按实际结果收束、未决二次确认与历史核对零重放。q2 的活动与历史重开属于不同轮次；q3 在未配置模型时核对实际关窗及 Finder 恢复同一宿主、Gateway 和 Monaco，并有 AX 与真实回调计数。实际 Dock 重开、Dock Quit 与图标表现未观察；[独立窄审](../deliveries/p1-coordinator/review-73-reopen-scope-20261107/REVIEW.md)未将物理 Dock 点按定为单独门槛。各轮按自身范围使用，Tier A、真实 Provider、签名、Keychain 与 TCC 不在本次证据内。

解除 [74](74-tier-a-development-build.md) 的 Host 切片前置；74 整票仍 partial/open。P1 整体 Standards／Spec 评审及既有 18 行阶段验收仍待后续，47／76 的接受和关闭由用户决定。GitHub 尚未同步。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 6：未持久脏状态门控及退出承诺前保留持久草稿。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

[Spec 6 修复交付](../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/RESULT.md) 固定产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9`，退出修复在首修 `12face33b36b69d2ce7449d6bd435d62522ba4f2` 中。“不保存”在退出仍可取消时保留已持久草稿；最终仅按所选持久修订事务删除。M38 的同次 SQLite 证明解决普通退出迟发 COMMIT 失败误判干净的问题；显式“仍然退出”仍按 73-A 结束，实际未删材料保留。原始失败、相关质量和完整普通 hook 证据已保留；退出审阅期间保留持久草稿，M38 将最终提交证明与删除放在同一事务。固定 q2 已通过隔离 guard，打包守卫停在应用生成前。该次整合时 q2 仍待隔离原生补验。见[本地整合报告](../integrations/51-review-buffers-2026-11-07/README.md)。

## q2 隔离原生补验（2026-11-07）

[固定产品 `51298c75` 的 q2 原生档案](../deliveries/51-buffer-and-external-changes/review-7dfd-20261107/native-q2/OBSERVED.md)已本地整合。Cmd-Q Review 选“不保存”后仍可取消，原草稿修订和旧磁盘字节保留；取消后同内容重存为新修订，首次“整行相同”比较失败保留。约 32 秒后对自有 App 发 SIGKILL，同库重开恢复草稿；再次 Review 并确认后正常退出，草稿删除，SQLite 保留同次提交证明，随后真实重开报告正常退出。400 ms 内的取消／强退由既有自动回归覆盖。

本票保持 open，待受影响独立复审。原生观察范围、失败原件和合入核对见[整合报告](../integrations/51-review-buffers-2026-11-07/README.md)。

## 再次 Closeout record（2026-11-07）

[固定 `ccf3f654` 的第二轮独立 Standards／Spec 复审](../deliveries/p1-coordinator/review-fixed-20261107/README.md)覆盖本票退出修复，未发现本票剩余违约。两轴新发现属于 51／63 的覆盖写入、62 的接受对象、66 的 Keep 审批及 74 的资源；这些仍保留 open，不以本票关闭代替修复。

协调者沿用此前五项验收映射和 73-A，以及固定 `51298c75` 的 q2 原生档案：尚可取消时不丢持久草稿、异常重开恢复、最终同事务草稿删除与 M38 退出证明、正常再开。正确平台的组合检查与相关失败路径仍适用；70 的整合没有改写这些退出实现，未无因重跑。约 32 秒强退不声称命中 400 ms 窗口，自动短窗回归独立保留；未新增 Dock 点按、Tier A、真实凭证或签名证据。

按现行本地技术关闭授权，将本票恢复 closed／completed、清除认领，并解除 74 Host 的直接前置。后续 51／63 编辑交接若改变退出相关输入，仍须更新受影响检查和评审。P1、47／76 的接受与关闭仍交用户，未推送、合主线或写 GitHub。
