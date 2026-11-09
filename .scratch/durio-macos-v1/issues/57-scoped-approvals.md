# 57：处理越界审批与保存规则

ID: 57
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-09 最终候选 `78ce373d` 逐项核对后本地关闭）
Assignee: none
Blocked by: 56
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（追加 2026-11-09 最终候选关闭记录，保留原关闭、重开、修复与复审历史；未同步远端）
Updated: 2026-11-09（最终候选逐项核对后本地关闭）
Implementation commits: e762715d, 11dc5e27, fe7e84e2；记录 d21e80f2；合并 0257d8e6、记录 3bbf1082（集成分支快进至此）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 批准、拒绝、取消、超时和过时审批对应具体操作；保存规则需显式选择并在下次重验。

**Blocked by:** [56：重复提交与重连不重复执行](56-durable-command-replay.md)。

## Acceptance criteria

- [ ] 范围内操作按既定规则自动执行；越界请求显示实际资源、动作、用途、Run、期限与规则版本，只有匹配仍有效操作的批准才可生效。
- [ ] 拒绝、取消、超时、参数或资源变化、旧 Run 与迟到批准均不交出原操作；重复批准不导致重复执行。
- [ ] 临时补充授权只在当前 Run 有效；保存为 Workspace 规则由用户显式选择，下一次按实际资源与现行规则重验。
- [ ] 项目说明、模型文本和工具输出不能产生或扩大授权；界面区分请求等待、已拒绝、已过时和已生效的真实状态。
- [ ] 授权扩大只影响生效后新命令；现存长进程需要新权限时显示待重启，不能伪装已获得新 profile。
- [ ] 验证批准／拒绝／取消／超时、保存规则重验和最终派发前的状态交错；暂停与撤销语义分别由 58、59 接入同一边界。

## Scope and verification

仅实现当期工具与资源的审批路径，不增加新的账号、服务或任意扩权入口。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 8](08-security-boundaries.md)、[票 20](20-workbench-prototype.md)、[票 25](25-isolation-route.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Delivery record（2026-11-04，本地提交、未推送；待协调者整合核对）

实施者：Claude Code implementer 子 agent，worktree `/Users/nineofour/.codex/worktrees/durio-p1-t57/Durio-desktop`，分支 `codex/p1-57-scoped-approvals`，基线 `e8c9fadc`。设计、迁移、协议改动、证据与限制详见[交付 README](../deliveries/57-scoped-approvals/README.md)。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub；父票 47 未改。

**提交：** `e762715d`（协议、迁移、宿主审批与授权、Gateway 声明参数、界面）、`11dc5e27`（CRAP 拆分、组件去分支、补杀变异）、`fe7e84e2`（取消抢在批准前、规则重验失败后不进授权两个用例）。

### 验收逐项

| 验收条目                                                                                                          | 结论                                         | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| ----------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 范围内按既定规则自动执行；越界请求显示实际资源、动作、用途、Run、期限与规则版本，只有匹配仍有效操作的批准才生效 | 已证明（自动＋原生）                         | 范围内：未声明或已覆盖的命令不发起审批（既有 Run 用例全部通过；`a_temporary_approval…`、`a_saved_rule…` 第二次 Run 无审批）；越界展示：`an_out_of_scope_command_waits…`、`approvalView` 用例、`native/57-n01`；只对等待中的操作生效：`a_cancel_landing_just_before_an_approval…`、`an_approval_whose_run_has_ended…`。`red-host`→`green-host`、`red-ui-ts`→`green-ui-ts`；手工变异 m2 KILLED                                                         |
| 2 拒绝、取消、超时、参数或资源变化、旧 Run 与迟到批准不交出原操作；重复批准不重复执行                             | 已证明（自动；拒绝另有原生）                 | `a_denied_request…`、`an_approval_not_answered_in_time…`、`when_the_provider_stops_waiting…`、`a_resource_replaced_while_the_approval_waits…`、`a_changed_request_under_the_same_call…`、`an_approval_whose_run_has_ended…`、`host::tests::an_approval_still_pending_when_the_app_last_stopped…`；重复：`an_out_of_scope_command…` 的 Repeated／Refused 与副作用一行；存储层 `store::approvals::tests` 6 项；`native/57-n05`；手工变异 m1、m3 KILLED |
| 3 临时补充授权只在当前 Run；保存为 Workspace 规则由用户显式选择，下次按实际资源与现行规则重验                     | 已证明（自动＋原生）                         | `a_temporary_approval_covers_the_rest_of_its_run_and_no_other_run`、`a_saved_rule_lets_later_runs_proceed_after_revalidation…`（规则来源与版本、重定向后不生效并重新询问、批准该次时不带规则来源）、`saving_a_rule_is_part_of_the_approval…`、`an_answer_that_cannot_be_written_changes_nothing`；`native/57-n02`、`57-n03`；手工变异 m4、m5 KILLED                                                                                                  |
| 4 项目说明、模型文本和工具输出不能产生或扩大授权；界面区分等待、已拒绝、已过时和已生效                            | 已证明（自动；等待／已生效／已拒绝另有原生） | 授权只由 `answer_approval` 与保存的规则形成，Gateway 帧没有答复通道；`text_from_the_model_that_claims_approval_grants_nothing`、`native/57-n04`；状态：`approvalView` 两个状态用例、`native/57-n01`／`n02`／`n05`；Gateway 只转交声明（`green-gateway-ts`，手工变异 g1 KILLED）                                                                                                                                                                      |
| 5 授权扩大只影响生效后新命令；现存长进程需要新权限时显示待重启                                                    | 部分：自动证明；待重启提示未做原生观察       | 授权每条命令交出前形成并记在 ToolCall 上（`access` 来源），之后的批准不改写已交出命令的记录；`restartNote` 用例（含较早批准不覆盖较晚批准）；当期没有 PTY／后台长进程，提示针对仍在运行的一次性命令                                                                                                                                                                                                                                                  |
| 6 批准／拒绝／取消／超时、保存规则重验和最终派发前的状态交错；暂停与撤销由 58、59 接入同一边界                    | 已证明（自动）                               | 答复与停止在派发锁内串行：`a_cancel_landing_just_before_an_approval…`（取消先到→过时）、`a_cancel_landing_after_the_approval_but_before_dispatch…`（批准后、监督器握手前取消→未执行）；超时与答复的先后由带条件更新决定（`a_timeout_or_staleness_ends_only_a_pending_approval…`）；交出前再核对声明资源（m3）。接口见下                                                                                                                              |

### 给 58／59 的接口

- `RunManager::answer_approval(id, &ApprovalDecision) -> ApprovalAnswer`（`decide_if_waiting` 在派发锁 `gate.tools` 内先核对 `halted`）；等待在 `approve_access`→`await_decision`，每次核对经 `approval_now`（同一把锁），批准后接 `write_batch`→`authorize_tool`→`dispatch`。
- 58（暂停）：暂停期间批准只更新审批记录；在 `await_decision` 返回 `Ok` 之后、`write_batch` 之前等继续即可，不要把暂停并入 `halted`（那会把审批记为过时）。
- 59（撤销）：撤销批准／删除规则需新的审批或规则状态并让 `workspace_rule_set.version` 加一；`effective` 只取 `state = 'approved'` 的批准与重验通过的规则，派发锁内的 `halted` 是加撤销判定的唯一位置。
- 存储：`request_approval`、`approval_target`、`decide_approval`、`end_approval(Expired|Stale)`、`stale_pending_approvals`、`approved_resources`、`workspace_rules`；`set_tool_call_executor` 多一个 `access` 参数。

### 检查与指标

三个代码提交的 pre-commit `pnpm check` 均 PASS（最终代码 `fe7e84e2`：`checks/pre-commit-tests.txt`）。crapper：本票函数 Rust 最高 9.0、TS（组件纳入）≤ 7；dryer 无本票新增重复；mutator 与手工变异全部 KILLED（详见 README）。

### 未覆盖、偏差与继续条件

- 原生：超时、过时与「待重启生效」未在原生窗口观察；需要时按 README 的步骤复现（设短期限需测试接缝，产品默认 10 分钟）。
- TDD 偏差与首次失败、`pkill` 匹配范围过宽的流程失误：见 README「偏差、首次失败与限制」。
- 本机端口例外交票 65，规则删除／撤销交票 59。无待授权项。

## Closeout record（2026-11-04，本地关闭）

- 整合：合并 `0257d8e6`（无文本冲突，迁移最终第 19 条），集成分支快进至 `3bbf1082`；合并提交 pre-commit `pnpm check` PASS（`checks/merge-1/pre-commit.txt`），`run_manager::` 前后孤儿数不变。前置 56 已关闭。
- 协调者核对：验收 1–4、6 有真实 Pi 端到端宿主测试、存储与界面测试、手工变异与原生观察（57-n01..n05）；超时与过时两种界面状态只有自动证据——父规格 18 行中跨模块 2 与责任 2 的证据形式为「自动」，不另列缺口。第 5 项「授权扩大只影响新命令」已证明；「待重启生效」提示针对长生命周期进程，当期尚无此类进程，交接 [票 64](64-interactive-terminal.md)／[票 66](66-background-job-handoff.md)（已登记）。
- 交接：58 的暂停等待放在 `await_decision` 返回 Ok 之后、`write_batch` 之前，不并入 halted；59 的撤销加在 `effective` 过滤与派发锁内的 halted，规则删除须令 `workspace_rule_set.version` 加一（已在 58、59 登记）。
- 保留：宿主用例 RED 后改触发方式、重启与竞态用例写在实现之后（手工变异补证）等 TDD 偏差；首轮 INVALID 比较；对 `/` 禁区判断的首次失败；同时保存的批准在 access 中重复列出来源、写入不存在路径须声明上级目录、无法识别卷即拒绝等限制；**流程失误**：原生核对收尾时两次全机 `pkill -f`（假上游与 `tail -f /dev/null`），可能波及并行实施者，原样记录。原生观察为 ad-hoc debug 构建，不代表 Tier A。
- 本次关闭不改父票 47，不代表 P1 阶段或 18 行验收通过；未推送、未写 GitHub。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：认领实施，本票分支 `codex/p1-57-scoped-approvals`。前置 56 的代码已整合（集成 `79747451`，迁移第 18 条），仍缺原生观察而保持 open——本票据已整合的 56 接口实施，**在 56 关闭前本票不得关闭**。未推送、未写 GitHub。
- 2026-11-04：实施完成，代码提交 `e762715d`、`11dc5e27`、`fe7e84e2`，记录与证据见上 Delivery record；State 保持 open，待协调者整合核对；本票仍在 56 关闭之后才能关闭。未推送、未写 GitHub。
- 2026-11-04：merger 把集成分支 `codex/p1-remaining`（`7a543b1d`）并入本票分支，合并提交 `0257d8e6`，无文本冲突；本票迁移（`approval`、`workspace_rule_set`、`workspace_rule` 表与 `tool_call.access_sources` 列）最终为 `MIGRATIONS` 第 19 条。`protocol:check` 通过，`cargo test -p durio-desktop run_manager::` 91 通过，PPID=1 的 `bin/node -e` 前后均 32 个、无新增；pre-commit `pnpm check` PASS，见 [`checks/merge-1/`](../deliveries/57-scoped-approvals/checks/merge-1/pre-commit.txt)。未推送、未写 GitHub。
- 2026-11-04：协调者整合核对通过，本地 closed／completed，清除认领；见 Closeout record。

## Recording failure regression（2026-11-07，重新打开）

未变异的真实审批入口在Provider取消/审批到期的必要结束记录写入失败时，保留gap并停止Run且零派发，但最终ToolCall仍为Running，界面映射“执行中”。两个同目标业务断言实际失败，资源与原始输入证明有效；未在失败baseline上执行变异。详见[重开依据及原件](../deliveries/57-scoped-approvals/record-failure-20261107/README.md)。

这是审批失败后的实际操作状态缺口，本地重新打开；原接受/关闭、原生观察及历史K/S/INVALID均保留。需要fresh实现者修复已知未派发操作的结果记录，保留先阻止后续派发及真实审批gap；结果记录自身失败不得伪称成功或解除未决。修复/整合/核对后再关闭，不改父47的18行验收。

57记录失败回归由fresh `fix57_recording_failure` 在独立分支/工作树修复，保留原raw与源身份；协调者负责共享run_manager接口和Rust串行窗口，完成后由fresh merger整合、再核对关闭。

## Recording failure repair candidate（2026-11-07，尚未关闭）

修复分支 `codex/p1-fix-57-recording-failure` 从 clean `a6b1f45d` 开始，完成测量后正常快进合入 `017b0a5b`；本票6份源码未变。正常hook首轮Clippy要求把cfg(test)接缝移到测试模块之前，原样移动后正常提交 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989` 的完整 `pnpm check` PASS：Node desktop367/Gateway48/工具夹具125，Rust930 PASS、0 FAIL、25默认ignored。原失败与移动前后相同body证明均保留，待fresh merger。详见[本轮交付](../deliveries/57-scoped-approvals/record-failure-20261107/fix/README.md)。

- 审批结束、首次登记或有效授权读取失败时，已知未派发的操作先阻止该Run后续派发，再尽量保存NotStarted；审批原错误与真实Pending保留。结果自身也写不下时不伪造结束时间或成功，gap也写不下时保留现有内存事实；不扩大授权或自动重试。
- 新真实RED→GREEN覆盖两项原回归、首次登记/读取、结果与gap的独立拒写及双拒写。最终7个精确GREEN、7个新host-only覆盖用例及资源审计均有效；本票5个生产函数和2个测试接缝CRAP均低于10，最高8.0691，dryer0.8无重复候选。原phase green的失败基线不改称RED，不作K。
- 实际CLI只生成共享helper的1个位点；stale/expiry各有新PASS基线→自然业务失败→恢复PASS，两个独立比较均KILLED。原a08/a09错误出口已归并，只补对应归属不变量，不声称对删除的原字节运行过K。正常子退出、资源、源与运行时证明有效；工具自身把timeout/非零统称killed的限制另有真实公式与计时排除证明。
- 恢复二进制SHA不同于基线，实际缓存库来源沿worker同一A6源码的编译产物，如实归档，不冒称字节相同。旧K/S/INVALID/FAIL及原生/关闭历史全部保留。本轮不声称native、真实Provider/Keychain或P1整体接受；关闭仍由协调者整合核对后决定。

## Recording failure closeout（2026-11-07，再次本地关闭）

协调者接受整合候选 `8bd6e7c19ef51aa194109e19f4b46ddf1ee89046`：产品代码 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`、来源 `c96c8733944c8a8dc941116ad77ca27b99897775`。fresh merger 已串行合入57修复及56两点测量归档；协调者再次回读 clean 身份、产品零差异与两个来源归档子树完整性，详见[整合记录](../integrations/57-56-2026-11-07/README.md)和[关闭核对](../integrations/57-56-2026-11-07/closeout/coordinator-review.json)。

本次重开的记录失败缺口已修复：已知未派发操作先阻止后续派发，再尽量保存 NotStarted；结果或 gap 再次写入失败时保留原错误及记录不可靠事实。7项真实入口回归和对应资源证明、覆盖/CRAP（5生产函数及2接缝均低于10）、dryer及1个实际共享helper位点的2场景有效变异均通过。原a08/a09出口已归并，不计作旧两位点新K；恢复binary差异及缓存库来源限定保留。

正常代码提交hook完整通过：前端367、Gateway48、构建脚本125；Rust930通过、0失败、25 ignored。首轮Clippy位置错误、纯位置移动与成功hook原始输入/产物均保留。既有验收和原生证据继续按原范围复用，本次只更新关闭记录、运行必要文档门槛，不重复产品检查。状态设为 closed/completed 并清除认领。

原关闭、重开、首次失败、无效/存活记录及TDD/原生限制不被本次关闭覆盖。73、74和剩余测量继续推进；父47及76保持open，其接受交用户；本次不表示Tier A或P1整体通过。未推送、未合主线、未写GitHub。

## 独立评审后续（2026-11-07，候选 7dfd0a07）

本票保持或重新设为 open；原验收、关闭记录及检查证据按历史保留。当前待修：Spec 2：最终 ToolCall 派发重新核对批准对象。来源为[双轴原始评审与修复索引](../deliveries/p1-coordinator/review-7dfd-20261107/README.md)。本轮评审只读、未执行新测试；后续须真实复现、修复、相关检查和受影响复审后再判断关闭，不以既有 full PASS 覆盖这些失效条件。

2026-11-07：fresh `repair57_review_dispatch` 从已整合 51／73 与 67／68 的最新 INT 独立认领本票及 61 的 Spec 2 修复。先准备真实批准对象替换的回归，Rust 检查按共享窗口调度；保留已有最终脏缓冲、基线提交和 Verification 身份契约。此认领不改变已接受的外部 hardlink 残余或路径型 Workspace 规则，不表示修复、原生或复审已通过。

2026-11-07：[最终对象核对候选](../deliveries/57-61-review-dispatch-2026-11-07/RESULT.md) `b4b4dd72` 已完成。最终派发锁内重验 Workspace 登记根、实际工具链及命令声明／继承的临时批准对象，之后才记录交出并启动进程。五条真实业务 RED → 22 项 GREEN，四项定向变异 KILLED，普通提交 hook 的 `pnpm check` 通过。保存的路径型 Workspace 规则与历史验收保持原口径；本票仍 open，待本地整合和受影响复审。

2026-11-07：`b4b4dd72` 已由 fresh merger [本地整合](../integrations/57-final-dispatch-2026-11-07/README.md)，本票仍 open，待受影响独立复审。

## Closeout record（2026-11-09，最终候选本地关闭）

最终候选是 INT `78ce373d`（tree `865f0958`），产品字节与 `d530c3b2`（tree `b4ba93e8`）一致；之后 INT 只快进了 `.scratch/` 原生证据 `f6f6c36b`。当前字节上的全量依据有两份：`d530c3b2` 提交时的来源普通 hook（[日志](../../checks/review-fix-b55db383/hook-1.log)，Rust 1122／0／26 ignored，前端 421、Gateway 48、夹具 136，绑定见[整合记录](../integrations/review-fix-b55db383-2026-11-09/README.md)），以及原生核验在 `78ce373d` 本身上用独立 target 重跑的普通 hook `pnpm check`（[绑定](../../checks/native-final-run-20261109/03-ordinary-hook/hook-binding.json)，exit 0，Rust 共 1122 项 ok，其中 Desktop 990 passed／22 ignored）。下文「当前 hook」指这两份。逐票判定依据[关票审计](../deliveries/p1-coordinator/TICKET-AUDIT.md)与[协调者日志](../deliveries/p1-coordinator/COORDINATOR-LOG.md)。

| 验收项                                                               | 适用证据                                                                                                                                                                                                                                                       |
| -------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1 范围内自动；越界展示实际对象；只对有效操作生效                     | Delivery record「验收逐项」用例，当前 hook 通过；原生 [`57-n01`](../deliveries/57-scoped-approvals/native/)（11-04 debug 构建，审批卡片其后不在改动面，按原关闭口径适用）                                                                                      |
| 2 拒绝、取消、超时、变化、旧 Run、迟到批准不交出；重复批准不重复执行 | 同上；记录失败修复见[整合记录](../integrations/57-56-2026-11-07/README.md)；当前 hook                                                                                                                                                                          |
| 3 临时授权只在当前 Run；保存规则下次重验                             | 用例＋原生 `57-n02`、`57-n03`；当前 hook                                                                                                                                                                                                                       |
| 4 文本不扩权；界面区分真实状态                                       | 用例＋原生 `57-n04`；当前 hook                                                                                                                                                                                                                                 |
| 5 只影响新命令；长进程显示待重启                                     | 自动用例；「待重启」原生见 [64-08](../deliveries/64-interactive-terminal/screenshots/64-08-rule-widened-restart-pending.png)                                                                                                                                   |
| 6 批准／拒绝／取消／超时、保存规则重验与最终派发前交错               | [最终对象核对](../deliveries/57-61-review-dispatch-2026-11-07/RESULT.md) `b4b4dd72`：5 RED／22 GREEN，[整合](../integrations/57-final-dispatch-2026-11-07/README.md)。之后 `run_manager.rs` 增加 `wait_for_baseline_scan`，该 GREEN 身份过时，由当前 hook 覆盖 |

- 复审：此前「待受影响独立复审」由 [review-final-20261108](../deliveries/p1-coordinator/review-final-20261108/README.md) 覆盖（`spec.md:15` 明确核对「57／61 最终派发」，无发现）；其后 `run_manager.rs` 的改动由 [review-a9928e98](../deliveries/p1-coordinator/review-a9928e98-20261109/)、[review-8b14d6d6](../deliveries/p1-coordinator/review-8b14d6d6-20261109/)、[review-72438546](../deliveries/p1-coordinator/review-72438546-20261109/) 覆盖，均无 57 相关发现。
- 前置：56 已关闭。

本次关闭是 50–75 授权内的技术交付，不代表 Tier A 或 P1 整体通过（47 的 18 行中第 1、3、6、7、10、17 行未满足）。原关闭、重开、首次失败、INVALID 与存活记录均保留。未推送、未合主线、未写 GitHub。
