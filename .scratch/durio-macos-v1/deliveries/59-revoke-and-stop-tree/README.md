# 59：撤销授权与停止进程树——交付记录

实施者：Claude Code implementer 子 agent。worktree `/Users/nineofour/.codex/worktrees/durio-p1-t59/Durio-desktop`，分支 `codex/p1-59-revoke-and-stop-tree`，基线 `0cf5d3d3`；中途按协调者通知并入集成分支 `codex/p1-remaining`（`408f7630`，含票 58）。未调用真实模型，未读写 Keychain，未改 TCC、证书或签名；未推送、未写 GitHub。

## 设计

### 唯一判定与生效边界

- **派发**：停止、撤销与缺口、Provider 取消共用 `RunManager::halted`（派发锁 `gate.tools` 内）。顺序：Provider 取消 → `not_running`（用户停止 → 记录缺口 → 已结束，见 `run_manager/pause.rs`）→ 依赖的补充授权已撤销。票 58 的 `pause_holds` 也经 `not_running`，所以停止之后暂停不再扣住任何东西。`dispatch` 保持票 58 的顺序：halted → pause_holds → 测试接缝 → 入队。
- **模型发送**：用户停止在同一把派发锁内关闭该 Run 的中继端点。中继在请求正文读完、请求记录落盘之后，在端点表锁内做最终发送判定，并在同一把锁内登记 Attempt 为发送中（`relay.rs` `begin`）；之前判定发出的请求在独立任务里与上游交换并记录真实结果（Provider 中途断开也不丢记录）。
- **撤销**：`revoke_approval`／`remove_workspace_rule` 在派发锁内写核心库（规则删除使 `workspace_rule_set.version` 加一，记录保留 `removed_at`），把来源键加入 `gate.revoked`，停止依赖它的在途命令。授权形成时（`authorize_tool`）把补充授权的来源记在 `ToolLife.sources`；撤销一次批准时也把它记为所批准操作的来源（覆盖暂停中停在批准之后的调用）。`effective` 只取未撤销的批准与未删除的规则。
- **迟到**：答复在派发锁内核对 halted（停止后为过时）；已撤销的批准再收到批准为 Refused；Provider 在停止后迟到的事件不再生效（Run 已移出执行中）。

### 停止进程树

- 平台接缝（`crates/platform`）：进程身份（pid＋启动时刻，`running_process`）、组成员（`process_group_members`，含僵尸）、只观察不回收的退出（`child_exited`／`wait_child_exited`，waitid WNOWAIT），以及通用的 `stop_group`：先 SIGTERM，宽限期内组里没有运行中成员即止；否则反复 SIGKILL 直到没有运行中成员或到期（Lingering）；成员无法查看或组长已不是记录的进程时为 Unconfirmed，不再发信号。空列表再以 killpg(0) 确认（fork 中躲过信号、列出之后才出现的子进程）。
- 监督器：`Stop{exec_id, grace_ms}` 取代 `Kill`；启动即回报 `Started{leader, started_micros}`；组长退出后先不回收，直到组收束（期间组号不可能被复用）；`Finished` 带组长退出（未退出为 None）与 `ProcessCollection`（Collected{forced}／Pending{running, detail}）。命令自行结束后残留成员直接强制终止；控制通道结束时全部强制终止。
- 宿主：Provider 取消、用户停止、撤销、Run 结束与 Gateway 断开都按 `STOP_GRACE`（产品 3 s，测试 0.5 s）先协作；Run 结束时在途命令得到真实结局后才关闭监督器（到期强制关闭）。监督器丢失时按回报的组长身份自己核对孤儿：组长仍是同一进程才发信号，否则只观察。收束未确认时 ToolCall 保留写入归属（Workspace 占用），按间隔核对到组里没有运行中成员才记下已收束并释放；身份不明的一直保持。Provider 停止后 10 s（测试 1 s）未确认，宿主结束该 Run。
- `gateway::terminate` 与登录 shell 超时（`toolchain.rs`）改用同一 `stop_group`。

### 记录（迁移、协议）

- 新增 1 条核心库迁移（并入后为第 21 条，排在票 58 第 20 条之后）：`run.stop_requested_at`／`stop_reason`，`tool_call.host_stop`／`process_leader`／`collection`，`approval.revoked_at`，`workspace_rule.removed_at`。旧库升级后为空，不补造。升级用例撤掉这些列。
- 协议：`SupervisorCommand::Stop`（替代 Kill）、`SupervisorFrame::Started`、`Finished{exit: Option, collection}`、`ProcessCollection`（导出 TS）；app：`RunSummary.stop_request`／`unsettled_processes`、`RunStopRequest`、`StopAnswer`、`ApprovalState::Revoked`、`ToolCallView.host_stop`／`process_leader`／`collection`。`PROTOCOL_VERSION` 未改（Gateway 协议未变；监督器两端同仓构建，旧帧反序列化失败时按 Lost 处理）。
- Tauri 命令：`stop_run`、`revoke_approval`、`remove_workspace_rule`。界面：Run 行「停止」、正在停止／已按请求停止／停止未决说明；审批卡「撤销批准」；规则「删除」；ToolCall 显示宿主停止原因与进程收束。

## 验收逐项

| 验收项 | 结论 | 证据 |
| --- | --- | --- |
| 1 停止／撤销与最终派发、模型发送一致生效；迟到批准与旧规则不释放新动作 | 已证明（自动） | 派发两种顺序：`stop::a_stop_while_the_supervisor_is_starting…`（握手闸门，NotStarted、无副作用、无后续请求）、`stop::a_stop_after_dispatch…`（PID 证明已在运行，保留真实 exit 5 与输出）；交错接缝 `stop::a_user_stop_between_the_dispatch_check_and_the_enqueue…`。模型发送两种顺序：`stop::a_stop_before_the_relay_decides_to_send…`（上游 0 请求、无 Attempt）、`stop::a_request_the_relay_decided_to_send_before_the_stop…`（上游收到、Attempt 有真实结局）。撤销：`revoking_an_approval_stops_the_command_that_depends_on_it…`（在途命令被停，迟到批准 Refused）、`an_approval_revoked_after_authorization_but_before_dispatch…`（授权已形成、未派发时撤销：派发点拒绝）、`removing_a_rule_stops_what_depends_on_it…`（版本加一、下一 Run 重新询问）；存储 `store::approvals::tests::a_revoked_approval…`、`removing_a_rule…`。RED `checks/red-host-stop`、`red-host-units-2` → GREEN `green-host-stop-2`、`green-host-units-2` |
| 2 有效宽限先协作再强制，覆盖准备、握手与在途；停止请求与实际退出／信号分开保存 | 已证明（自动） | 平台 `members_that_ignore_terminate_are_killed_after_the_grace…`、`a_group_that_exits_on_terminate…`、假平台 `without_a_grace…`／`a_member_still_running…`；监督器 `a_command_that_exits_on_the_stop_within_the_grace_keeps_its_own_exit`、`a_background_writer_that_ignores_the_stop…`、`a_stop_reaches_the_whole_process_group…`；宿主 `stop::a_background_writer…`（143/15、forced）、`when_the_host_stops_a_run_mid_command…`（Provider 取消改为 143/15）、`when_the_gateway_dies_mid_command…`（真实结局与宿主停止原因）；握手：`stop::a_stop_while_the_supervisor_is_failing_its_handshake…`。`stop_request`／`host_stop`／`stop_requested` 与 `state` 分列。RED `red-platform-2`、`red-supervisor` → GREEN `green-platform-2`、`green-supervisor` |
| 3 核对声明范围内后代、后台 writer、孤儿；组长退出／信号／socket 断开不单独证明 | 已证明（自动），范围限进程组 | 监督器持组长僵尸直到收束（`…while_the_leader_is_held` 在宽限期内观察到 Z）；后台 writer 不再写入；空列表的 killpg(0) 确认（`an_empty_listing_while_the_group_still_answers…`，手工变异 `compare-mutant-confirm-2-report.json` KILLED）；监督器丢失后宿主核对孤儿（`stop::orphans_whose_leader_is_gone…`）；`gateway::tests::terminate_keeps_killing_until_a_member_that_escaped…`、`toolchain::tests::a_hung_login_shell_whose_children_keep_forking…` |
| 4 PID 复用／身份不明／结果不确定时不误杀，显示停止未决并保持占用 | 已证明（自动） | `a_recorded_leader_that_is_not_the_same_process_any_more_is_never_signalled`（真实进程，同 pid 异启动时刻不发信号）；`stop::orphans_whose_leader_is_gone…`（孤儿未被杀、`unsettled_processes`=1、第二个 Run 的命令等写入归属；孤儿消失后核对为已收束、第二个 Run 完成）；界面 `stopView` 停止未决、ToolCall「未确认 · Workspace 写入占用保持」 |
| 5 真实入口验证停止先于派发、派发先于停止、握手失败、迟到结果、缺口写入失败；副作用保留真实结果 | 已证明（自动） | 入口均为 `stop_run`／`revoke_approval`／`remove_workspace_rule`；握手失败 `…failing_its_handshake…`；迟到结果：协作退出与宽限后的真实 exit、`a_provider_that_never_confirms_the_stop…`（宿主结束 Run，重复停止 Repeated，结束后 Ended）；缺口写入失败 `when_the_stop_request_cannot_be_recorded…`（停止照样生效、缺口显示、不报已受理）；中继独立交换 `red-relay-after-decision` → `green-relay-after-decision` |
| 与票 58 交叉（协调者追加） | 已证明（自动） | 合并后先写失败用例：`stop::stopping_a_run_paused_at_the_dispatch_point…`、`stop::stopping_a_run_whose_finished_result_is_held_by_the_pause…`（扣住的调用／结果随停止答复，Provider 自己确认停止，暂停结束）、`stop::revoking_an_approval_given_while_paused…`（停在批准之后的调用立即拒绝，暂停保持）。RED `red-pause-cross-2` → GREEN `green-pause-cross`；合并提交 pre-commit `checks/merge-1/pre-commit.txt` PASS |

界面：`runView.test.ts`／`approvalView.test.ts` 的票 59 用例，RED `red-ui-ts` → GREEN `green-ui-ts`。

## 检查与指标

- pre-commit（`pnpm check`，输入为各提交的暂存树）：`7164ee38` `checks/pre-commit-quality-2.txt` PASS；`a3c82d38` `checks/pre-commit-feature.txt` PASS（前两次失败原样保留：`attempt1-no-cargo` 钩子环境找不到 cargo；`attempt2-storm-pileup` 我自己的 fork 风暴用例在宽限期里堆积数千个忽略 SIGTERM 的 sleep，负载下来不及收束，改为 `kill -9 $!`）；`63d9c8a5` `pre-commit-quality-1.txt` PASS；合并 `c8280db7` `merge-1/pre-commit.txt` PASS（第一次失败 `pre-commit-attempt1-pauseView-fixture.txt`：票 58 的 TS 夹具缺新字段）。
- crapper：`crapper-rust-1.txt` 首轮本票触及的 ≥ 10：`stop_within` 13、监督器 `execute` 13.8、`probe_login_path` 12、`tool_call_row` 12、`prepare_tool`／`summary_row` 10、`wait_child_exited` 20（0% 覆盖）→ 拆分与补测后 `crapper-rust-2/3.txt` 全部 < 10。仍 ≥ 10 的 `on_run_event`／`setup`／`forward_status`（`main.rs`）为既有、未改。TS（组件纳入）`crapper-ts-2.txt` 最高 9（`describeToolCall`、既有 `usageRows`）。
- dryer：`dryer-1.txt` 两处本票重复（UI 测试 Run 夹具、`revokeLine`／`stopAnswerLine`）已消除；`dryer-2.txt` 只剩既有 `store/tools.rs` 0.91（票 57 已记）。
- mutator（工作副本 `scratchpad/t59/wt`，脚本 `scripts/mut.sh`）：
  - TS `mutator-ts-runView*.txt`、`mutator-ts-approvalView.txt`：补用例杀死 `> 0 → > 1` 后剩 2 个存活，均为等价变异（`hostStop ?? '无'`、`processLeader ?? '未知'` 的 `??`→`||`：宿主从不给空字符串或 pid 0）。
  - Rust：`group.rs` 13/16（存活 3：两处 Instant 比较 `<`→`<=`、`>=`→`>` 只差一个轮询间隔；`running_members` 的 `||`→`&&` 只多列一次成员、结果相同——均等价）；监督器改动行 5/5；`store/approvals.rs` 1/1、`store/runs.rs` 2/2、`relay.rs` 2/2（这几个文件改动行上 mutator 能生成的变异点很少）；`run_manager.rs` 改动行 18/23，存活 5：`release` 过滤 `&&`→`||`（补「另一个 Run 的命令不受影响」后由手工变异 m7 杀死）、`forced: !running…` 的两处（补 forced 断言后 m8 杀死）、安全网时限 `STOP_GRACE + KILL_WAIT + SELF_EXIT_MARGIN` 两处 `+`→`-`（只在监督器始终不答复时起作用，测试观察不到，等价）。
- 手工变异（`manual-mutants/`，脚本 `scripts/manual_mutants.py`；基线 `base`、第二轮 `manual-base-2`）：m1 停止不关中继端点、m2 中继去掉最终发送判定、m3 halted 不看撤销、m5 Run 结束立即关监督器、m6 不保持写入归属（`m6-no-hold-2.report.json`；首份 INVALID 为诊断文字选错）、m7、m8、m4b-round2（暂停判定看不到停止）全部 KILLED。m4（从 not_running 去掉停止）RUNNER_ERROR／INVALID，原样保留：它同时去掉了唯一的停止判定，多条用例失败。第一轮 m4b、m4c 各自存活——停止经 not_running 与 stop_run 移除暂停两套机制互为冗余，删去后者后 m4b-round2 KILLED。

## 偏差、首次失败与限制

- **TDD 偏差**：① 平台 `without_a_grace…` 与 `an_empty_listing…` 写在实现之后（后者由手工变异补证 KILLED）。② `gateway::terminate` 先改了实现，随后放回旧实现再写用例取 RED（`red-host-units-2`）；首轮 RED `red-host-units` 中两条真实 fork 风暴用例碰巧通过（单次 SIGKILL 约四分之一轮次漏网），改为假平台（Gateway）与连做 4 轮（登录 shell）后重取。③ 中继独立交换、空列表确认两处修复来自首次全量运行的真实失败（`checks/raw/full-suite-first-implementation.txt`），中继一处随后单独取 RED。④ 合并时我先在冲突解决中写了交叉修复，写用例前把它撤回，在合并后的修复前代码上取得 RED（`red-pause-cross-2`；首轮 `red-pause-cross` 的撤销用例因撤销紧跟批准而走了等审批那条路径，加 500 ms 间隔后重取——两处等待没有可观察区分，这是时间依赖）。⑤ RED 之后改动的测试：孤儿场景前台由 `sleep 30` 改为 `wait`（原先 sleep 30 本身也成为孤儿）、孤儿用例等 Run 结束再断言、登录 shell 风暴改 `kill -9`。⑥ `a_cancel_received_while_the_supervisor_fails_its_handshake…` 的期望随行为改变（握手期间的取消立即生效）而更新。
- 既有测试期望的改变：Provider 取消由立即 SIGKILL（137/9）变为先 SIGTERM（143/15）；Gateway 断开时在途命令记真实结局（143/15）而非 Unknown。
- 修正的既有不稳定：`group_stays_alive_while_a_descendant_survives_the_reaped_leader` 在僵尸阶段 unwrap 了 EPERM。
- 限制：收束范围是命令的进程组，`setsid` 脱离的进程不在范围内；身份不明（监督器丢失前没收到 Started）的命令永久保持占用，交票 72 崩溃核对；后来核对到已收束时 `forced` 按原未决原因推断（有仍在运行的成员即视为强制过）；停止之后暂停不再扣住任何东西（`pause_holds` 经 `not_running` 看到停止），但暂停记录在核心库里保持到 Run 结束（结束方式 runEnded），界面在这段时间仍显示暂停；没有原生界面观察（父规格责任 2／4 的证据形式为「自动」）。
- 流程：测试与 mutator 结束后按 worktree 路径清理 PPID=1 的 `bin/node -e`（每次 0 个）；未使用宽泛 pkill；`probes/` 为本机内核行为探针（C）。

## 更正（2026-11-04，协调者核对后）

- 上文限制中「停止之后……暂停记录在核心库里保持到 Run 结束（结束方式 runEnded），界面在这段时间仍显示暂停」被协调者判为确定缺陷（验收第 4 项、父规格责任 2、票 58 第 2 项），不作为限制。已修复：停止在派发锁内结束暂停，停止请求与暂停结束（新结束方式 `stopped`）同一事务写入核心库（`store/runs.rs` `request_run_stop`；`RunManager::begin_stop`）。暂停、继续与停止都在派发锁内生效，所以没有「已请求停止、暂停仍未结束」的持久状态；停止请求写不进去时暂停也不结束（同一事务回滚）。对已停止的暂停继续，答复需要重建。
- 选在宿主侧修，而不是视图侧让停止请求优先于暂停：视图侧会留下互相矛盾的持久记录（暂停仍未结束、停止已请求），每个读取者都得再做一次同样的取舍；宿主侧只在 `stop_run` 一处决定，视图照原样显示。代价：票 58 的 `run_pause.end_kind` CHECK 不能就地修改，本票迁移（第 21 条）按原样重建 `run_pause` 与引用它的 `run_control`（记录原样搬过去、加 `stopped`）。
- 用例（先写，RED `checks/red-stop-ends-pause` → GREEN `checks/green-stop-ends-pause-2`；首次 GREEN `green-stop-ends-pause` 为 COMPILE_ERROR，原样保留）：`store::pauses::tests::a_stop_request_ends_the_open_pause_in_the_same_transaction`、`run_manager::tests::stop::stopping_a_paused_run_ends_its_pause…`、`…stopping_a_run_still_pausing_ends_its_pause…`。后两条以钉住的 Node 对宿主给出的 `RunSummary` 运行界面的 `runRow`（`test_support::node_run_row`）：停止生效时显示「正在停止」、不显示暂停，收束后「已按请求停止」。「已停止的暂停继续答复需要重建」一条断言写在 RED 之后（随新增的结束方式一起）。
- 由此 7164ee38 删去的「stop_run 移除内存中的暂停」重新加回，但它现在是持久状态的内存镜像（与核心库同一锁内改变），不是第二套判定；`pause_holds` 仍经 `not_running` 看到停止。
- 检查：`crapper-rust-4.txt`（改动函数 `stop_run` 8、`begin_stop` 2、`after_stop` 5、`request_run_stop` 6、`resume_outcome` 9；首次覆盖率运行 `crapper-rust-4-flaky-coverage-run.txt` 中既有用例 `when_the_host_cannot_record_run_status…` 在负载约 108 时失败——它在假 Gateway 刚建好探针文件、尚未写入时读取，与本次改动无关），mutator `mutator-rust-stop-pause-*.txt`（结论见票据），pre-commit `checks/pre-commit-stop-ends-pause.txt`。


## 2026-11-06 收束修复

[拒绝探测、显式 zombie 证明与监督器退出窗口修复](repair-2026-11-06/README.md)：代码 `8187b0ac`，最终 hook PASS，票 59 保持 open 待整合；历史失败、无效变异与原 Closeout 不改写。
