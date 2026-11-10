# 80：降级实例退出时清理残留的 activate.sock

ID: 80
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 签名 A 原生复核通过：降级启动、运行期转交、⌘Q 后 `run/` 为空，真实数据区对照亦为空；两项验收均有证据，本地关闭；强行结束路径与下次启动清理残留本轮未原生复核）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 实施记录与合并记录：并入集成分支，仍 open 待签名 A 原生验收；评审修复已并入集成分支；追加 2026-11-10 签名 A 原生复核与 Closeout record：本地关闭；追加 2026-11-10 并入 main 与评审记录）
Updated: 2026-11-10（`7a39f0337` 快进并入 main；追加强退措辞澄清）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 隔离自检失败进入降级模式的实例在正常退出时清理自己建立的 `run/activate.sock`，与 `gateway.sock` 一致。

**来源：** 候选 048ea270 原生复核异常 (4)：D1 降级实例 ⌘Q 后隔离数据区残留 `run/activate.sock`，`gateway.sock` 已清理；下次启动会先删残留 socket（[native-048ea270 §3c](../deliveries/native-048ea270-2026-11-10/README.md)）。

## Acceptance criteria

- [x] 降级实例正常退出后数据区 `run/` 下不残留 activate.sock；强退路径仍由下次启动清理，行为不变。
- [x] 以真实入口夹具复现并覆盖降级退出路径。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
- 2026-11-10（集成 code-review，协调者裁定）：本票同时修正了正常（非降级）退出路径的 activate.sock 收束，已裁定接受，不修。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-80`（自 `codex/p1-followups-77-83`），实现者子 agent。

**根因：** `gateway.sock` 由 `ControlSocket` 的 Drop 移除，`Host::shutdown` 取出并收束 Gateway 时触发。`activate.sock` 同样靠 `instance::Endpoint` 的 Drop 移除，但 Endpoint 归属 `start_application` 分离到 Tauri 全局运行时上的 `Primary::serve` 任务。这个运行时是静态的，进程退出前不会析构，任务也就从不被丢弃，没有任何退出路径收回它。所以不止降级退出，所有正常退出都会残留：R7 的正常退出也是 `run/` 下只剩 `activate.sock`（[r7-r2 README](../deliveries/r7-r2-2026-11-09/README.md)）。

**修复：** `instance::Activation` 持有接收任务。`start_application` 经它开始接收；`close_exiting_runtime` 在宿主／被阻止实例收束之后中止并等待这个任务，由既有的 Endpoint Drop 在仍持有数据区锁时移除 socket。没有另加删除。被强行结束的进程不触发 `RunEvent::Exit`，残留的 socket 仍由下次启动的 `remove_stale_socket` 清理，这段代码未改。

**证据：**（都在 `.scratch/checks/` 下）

- 夹具：复用 `host::tests::an_unavailable_supervisor_socket_keeps_history_and_editing_but_refuses_new_runs`（监督器 socket 被目录占住，隔离自检失败，进入降级）。改为经 `instance::claim` 取得数据区，像 `start_application` 一样在 Tauri 运行时上接收激活，收束后回读 `run/`，只应剩占位的 `supervisor.sock`。
- RED `fu-80-degraded-exit-red`：`left: ["activate.sock", "supervisor.sock"]`，`gateway.sock` 已清理，与原生复核现象一致。
- GREEN `fu-80-degraded-exit-green`；rustfmt 之后重跑为 `fu-80-degraded-exit-green-fmt`。
- 变异：删掉 `task.await`、删掉保存句柄，两处都 KILLED（`fu-80-compare-no-await-report.json`、`fu-80-compare-no-keep-report.json`）。删掉 `abort()` 时 `serve` 永不返回，`stop` 会一直挂起，按构造不跑。mutator 只给出 `self.0 → self.1` 这类编译不过的点位。

**度量：** crapper：`Activation::serve` CC 2、`Activation::stop` CC 1，两者都被上述用例覆盖，CRAP 小于 10。`close_exiting_runtime` CC 4、`start_application` CC 4，只是 Tauri 胶水，没有单测入口。本次没有新增分支。dryer 没有报出涉及这些函数的重复。

**验收项：**

- 降级实例正常退出后 `run/` 不残留 activate.sock：宿主层通过（GREEN）。签名构建上 ⌘Q 后的回读未验证（待原生验收）。强行结束由下次启动清理，这条行为没有改动。
- 以真实入口夹具复现并覆盖降级退出路径：通过（RED／GREEN 如上）。`main.rs` 的 `close_exiting_runtime` 这一接线没有单测入口，由原生验收覆盖。

`pnpm check`：PASS（提交 f4db270a7 的 pre-commit）。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-80` HEAD `f6d3e22ed`（`f4db270a7` 修复与测试、`98d5bc9d9` 实施记录、`f6d3e22ed` 合入集成分支）。
- 合并提交：`cb319d8e54d76f6e0231952cadf514283d1d04b0`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `f9b7d852`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行，exit 0——Rust 1128 passed／0 failed／26 ignored（本票改写既有用例，未新增），desktop 429／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-80-cb319d8e/pnpm-check.log)）。
- 协调者裁定：修复针对同一根因（激活接收任务从不被收回），因此同时覆盖正常退出（R7 正常退出同样残留 `activate.sock`），接受；界面「仍然退出」走 `close_exiting_runtime`，同样清理 `activate.sock`，接受。

| 验收项                                                                   | 现状                                                                                                                                                                      |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 降级实例正常退出后 `run/` 不残留 activate.sock；强退路径仍由下次启动清理 | 宿主层通过（`fu-80-degraded-exit-red`／`-green-fmt`、两处变异 KILLED 与合并后 `pnpm check`）；`remove_stale_socket` 未改；签名 A 上 ⌘Q 后回读 `run/` 未验证（待原生验收） |
| 以真实入口夹具复现并覆盖降级退出路径                                     | 通过（复用 `host::tests::an_unavailable_supervisor_socket_keeps_history_and_editing_but_refuses_new_runs`，RED／GREEN 如上）；`main.rs` 接线由原生验收覆盖                |

State 保持 open：剩签名 A 上 D1 降级实例 ⌘Q 后回读 `run/`（含 `close_exiting_runtime` 接线）。未推送、未合 main、未写 GitHub。

## 评审修复记录（2026-11-10）

- 分支 `codex/p1-fu-review`（集成 code-review 修复 F3）。
- 问题：真实入口用例 `host::tests::an_unavailable_supervisor_socket_keeps_history_and_editing_but_refuses_new_runs` 手动调 `activation.stop()`，不经 `main.rs` 的退出路径；删掉 `close_exiting_runtime` 里停 Activation 的一步，用例仍通过。
- 做法：把退出收束中与 Tauri 无关的顺序抽成 `main.rs` 的 `close_exiting(shutdown, &Activation)`：先等宿主（或被阻断的启动／只有数据区）的收束完成，再停二次启动接收。`close_exiting_runtime` 只负责从 Tauri 状态取出要收束的对象并调用它；上述用例改为 `crate::close_exiting(host.shutdown(), &activation)`。
- 证据（`.scratch/checks/fu-rv-f3/`）：GREEN `green`；变异「删掉 `close_exiting` 里的 `activation.stop()`」`mutant-no-stop` 失败于「a degraded exit leaves no socket it created」（`run/` 残留 `activate.sock`），比较结论 KILLED（`compare-no-stop-report.json`）。
- 度量：`close_exiting` CC 1（用例覆盖）；`close_exiting_runtime` CC 4，复杂度与改动前相同，仍只经 Tauri `RunEvent::Exit` 进入，没有自动化覆盖。
- 仍未由自动化覆盖：`close_exiting_runtime` 按 Tauri 状态的分派与 `.manage(Activation)` 的接线——由签名 A 原生验收覆盖。
- 验收项：AC1 降级实例正常退出后 `run/` 不残留 activate.sock：通过（自动化，经共用的收束顺序函数）；签名 A 上的实际退出：未验证（待原生验收）。AC2 以真实入口夹具复现并覆盖降级退出路径：通过（同上）。
- 合并记录（2026-11-10）：F3 随 `codex/p1-fu-review` `fdc001e51` 并入 `codex/p1-followups-77-83`，合并提交 `cd4b43d9`，`pnpm check` 经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行（pre-commit），exit 0——Rust 1129 passed／0 failed／26 ignored，desktop 430／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）；State 保持 open，待签名 A 原生验收。

## 原生复核（2026-11-10，候选 a38eaf6b 签名 A）

- 对象：签名 A（[构建与签名记录](../deliveries/final-a38eaf6b-2026-11-10/README.md)，外层 CDHash `f82df176…b576`，从集成 HEAD `a38eaf6b3` 构建；按用户授权只出 A）。
- 记录：原生记录分支 `codex/p1-native-a38eaf6b` `c2d75e26b`（只改 `.scratch/`）快进进入 `codex/p1-followups-77-83`；复用 `a38eaf6b3` 的检查回执（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）。[原生复核记录](../deliveries/native-a38eaf6b-2026-11-10/README.md)「票 80」一节。
- 隔离 HOME `~/Durio-artifacts/dg`；全程未点发送、未向进程发信号。启动前把 048ea270 D1 遗留的 `activate.sock` 从 `run/` 移出作为旁证（stat 见 [stale](../deliveries/native-a38eaf6b-2026-11-10/t80/stale/prev-048ea270-activate.sock.stat.txt)）；该 socket 文件 git 不收录，删除记录 worktree 前已移到 `~/Durio-artifacts/2026-11-10/final-a38eaf6b/stale-activate.sock`。

## Closeout record（2026-11-10，签名 A 原生复核后本地关闭）

| 验收项                                                                                     | 结论                 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------ | -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 降级实例正常退出后数据区 `run/` 下不残留 activate.sock；强退路径仍由下次启动清理，行为不变 | 通过（正常退出部分） | (1) 降级启动：隔离自检 ✕（SUN_LEN），运行期 `run/` 有 `activate.sock`（[s1-startup](../deliveries/native-a38eaf6b-2026-11-10/t80/s1-startup.txt)、[s1](../deliveries/native-a38eaf6b-2026-11-10/t80/shots/s1-startup.png)）；(2) 二次打开经 `activate.sock` 转交（[s2-second-open](../deliveries/native-a38eaf6b-2026-11-10/t80/s2-second-open.txt)）；(3) ⌘Q 后 `shutdown forced:false`，`run/` 无任何条目（[s3-quit-readback](../deliveries/native-a38eaf6b-2026-11-10/t80/s3-quit-readback.txt)）；(4) 对照：真实数据区正常退出后 `run/` 亦为空（[s4-real](../deliveries/native-a38eaf6b-2026-11-10/t80/s4-real.txt)）。自动化：`fu-80` RED／GREEN 与评审修复 F3 [`fu-rv-f3`](../../checks/fu-rv-f3/)（`mutant-no-stop` KILLED） |
| 以真实入口夹具复现并覆盖降级退出路径                                                       | 通过                 | 实施记录复用真实入口用例 `host::tests::an_unavailable_supervisor_socket_keeps_history_and_editing_but_refuses_new_runs`（`fu-80-degraded-exit-red`／`-green`），评审修复 F3 让它经共用收束函数 `close_exiting` 并以「a degraded exit leaves no socket it created」杀死 `mutant-no-stop`；`main.rs` 接线由上行原生 (3)(4) 覆盖；`a38eaf6b3` 上 `pnpm check` exit 0（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）                                                                                                                                                                                                                                                                                                      |

限制：强行结束路径与「下次启动清理残留」（`remove_stale_socket`）本轮未原生复核；这部分代码未改。本轮启动前已人工移走残留，所以 (1) 也不构成对该清理的复核。

未推送、未合 main、未写 GitHub。

## 并入 main 与评审记录（2026-11-10）

`codex/p1-followups-77-83` `7a39f0337` 已快进并入 `main`。并入前的两轴评审对 Closeout 的限制一句作一处澄清，State 不变：「强行结束路径未原生复核、代码未改」指进程被 SIGKILL 等信号结束，这时不触发 `RunEvent::Exit`，残留由下次启动的 `remove_stale_socket` 清理，该函数与 `claim` 未改。应用内的「仍然退出」走 `force_quit`，经 `RunEvent::Exit` 进入 `close_exiting_runtime`，这条路径随本票改动，现在也会移除 activate.sock（合并记录已登记协调者接受）。未推送、未写 GitHub。
