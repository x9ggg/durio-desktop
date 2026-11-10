# 77：切换 Workspace 后发送区不再沿用上一 Workspace 的续作 Task

ID: 77
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 签名 A 原生复核通过，三项验收均有证据，本地关闭；「切回后实际续作一轮」与「受理后列表刷新前再发送」只有自动化证据）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 实施记录与合并记录：并入集成分支，仍 open 待签名 A 原生复核；评审修复已并入集成分支；追加 2026-11-10 签名 A 原生复核与 Closeout record：本地关闭；追加 2026-11-10 并入 main 与评审记录）
Updated: 2026-11-10（`7a39f0337` 快进并入 main；评审跟进交票 84、85）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** RunsPanel 的续作 Task 状态随当前 Workspace 变化重置，Run 列表只显示当前 Workspace 的 Run，或至少不把别的 Workspace 的 Task 当作默认续作目标。

**来源：** 候选 048ea270 原生复核异常 (1)：用 `open -a` 切到 ws-card 后，发送区仍显示另一 Workspace 的「继续任务…第 4 轮」与其 Run 卡片（[native-048ea270 §异常](../deliveries/native-048ea270-2026-11-10/README.md)）。静态核对：宿主 `store/turns.rs` 对跨 Workspace 续作返回 `TaskElsewhere` 并拒收，消息不会发到错的 Workspace；缺陷在前端 `RunsPanel.tsx` 的 `task` 状态不随 `workspace` 变化重置，`list_runs` 不按 Workspace 过滤（[FACTS](../deliveries/p1-coordinator/review-048ea270-20261110/FACTS.md)）。

## Acceptance criteria

- [x] 切换到另一个 Workspace 后，发送区回到「新任务」，不显示其他 Workspace 的 Task 行与卡片；原 Workspace 的 Task 可在切回后继续。
- [x] 旧 Task 残留时直接发送，宿主仍返回「要继续的任务属于另一个 Workspace」，既有 `TaskElsewhere` 测试保留。
- [x] 在签名 A 上用 `open -a` 切换两个 Workspace 复核发送区与 Run 列表。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-77`，基于集成分支 `codex/p1-followups-77-83`。

**做了什么：** 在 `apps/desktop/src/turnContextView.ts` 新增纯函数 `inWorkspace(runs, workspaceId, picked)`：只保留当前 Workspace 的 Run；用户选过的续作 Task 与选中 Run 仅当仍在这些 Run 里时生效，否则为「新任务」／不选中。`RunsPanel.tsx` 的列表、发送区续作行、`taskId` 与 Trace 都改用它的结果。

**取舍：** 票面两种方案取「前端按 Workspace 过滤 Run 列表」，同时由过滤结果推出续作目标。不改宿主 `list_runs`（不动协议与 Rust），也不加随 `workspace` 重置 state 的 effect：用户的选择留在 state 里，按当前 Workspace 推出生效值，所以切回原 Workspace 时原 Task 无需重选即可继续，这一点由同一条用例覆盖。没有打开 Workspace 时列表为空，发送本来就禁用。已知窄窗口：刚受理的 Run 进入 `list_runs` 结果之前，发送区显示并按「新任务」处理；原实现在这段时间里也显示「新任务」，现在显示与实际发送一致。宿主 `TaskElsewhere` 拒收与它的测试（`store/turns/tests.rs::a_task_that_cannot_take_the_next_turn_refuses_it_and_leaves_nothing_behind`、`run_manager/tests/turns.rs::each_refused_acceptance_reads_as_its_own_reason`）不变。

**证据：** RED `.scratch/checks/fu-77-red/`（`TEST_FAILED`：别的 Workspace 的 `r1` 出现在列表中）；GREEN `.scratch/checks/fu-77-green/`（`PASS`）。用例：`turnContextView.test.ts` 的 `switching workspace shows only its runs and does not continue a task from another workspace`。

**度量：** crapper：`inWorkspace` CC 3／覆盖 100%／CRAP 3.0；`RunsPanel` CC 2／CRAP 6.0（组件无覆盖；把两处 `workspace?.workspace.id` 合为一个 `workspaceId`，避免 CC 升到 3、CRAP 12）。dryer：改动范围无 ≥0.8 的重复。mutator（`--lines 108,111,112`）：3/3 KILLED；它不覆盖的两个三元分支（`: null`、`: undefined` 改为保留原选择）手工变异，均被同一用例杀死，源码已按备份还原。

**验收项现状：**

- 切换 Workspace 后发送区回到「新任务」、不显示别的 Workspace 的 Task 行与 Run 卡片、切回后可继续：逻辑由上述用例覆盖（通过）；界面表现未验证（待原生验收）。本仓库没有 RunsPanel 的 WebKit 布局夹具，本票只改数据来源、不改布局，未新建夹具。
- 旧 Task 残留时直接发送仍被宿主以 `TaskElsewhere` 拒收：宿主代码与两处既有测试未改，随 `pnpm check` 通过（通过，提交 4aeb26160 的 pre-commit：`pnpm check` exit 0）。前端现在不再把别 Workspace 的 Task 作为 `taskId` 发出，这条拒收保留为宿主边界。
- 签名 A 上用 `open -a` 切换两个 Workspace 复核：未验证（待原生验收）。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-77` HEAD `0855c28adb4c533d8367bae5c0d138741c40f83e`（2 个提交：`4aeb2616` 实现与测试、`0855c28a` 实施记录）。
- 合并提交：`eedea72f8499190d2154314b79008e6d0a91580a`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `ad45d2f8`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行，exit 0——Rust 1128 passed／0 failed／26 ignored，desktop 427／0（含 `switching workspace shows only its runs and does not continue a task from another workspace`），gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-77-eedea72f/pnpm-check.log)）。

| 验收项                                                                                   | 现状                                                                                       |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| 切换 Workspace 后发送区回到「新任务」、不显示别的 Workspace 的 Task 行与卡片、切回可继续 | 逻辑通过（`fu-77-red`／`fu-77-green` 与合并后 `pnpm check`）；界面表现未验证（待原生验收） |
| 旧 Task 残留时直接发送仍被宿主以 `TaskElsewhere` 拒收                                    | 通过：宿主代码与两处既有测试未改，合并后 `pnpm check` 通过                                 |
| 签名 A 上用 `open -a` 切换两个 Workspace 复核发送区与 Run 列表                           | 未验证（待原生验收）                                                                       |

State 保持 open：剩签名 A 原生复核（第 1 项界面表现与第 3 项）。未推送、未合 main、未写 GitHub。

## 评审修复记录（2026-11-10）

- 分支 `codex/p1-fu-review`（集成 code-review 修复 F2）。
- 核实原行为：main `b8fccb7c3` 的 `RunsPanel` 直接把 `onStarted` 收到的 Task 作为下一输入的 `taskId`，受理后、列表刷新前再发送仍续作该 Task（发送区说明行因列表尚无该 Task 暂显「新任务」）；选中 Run 的 Trace 照常按 id 读取。本票首版的 `inWorkspace` 要求 Task／Run 已出现在 `list_runs` 结果里才生效，这段窗口内再发送会开新 Task、Trace 为空——是回归，前提成立，照修。
- 做法：先改数据形状。选择改为 `Picked = { workspaceId, task, run }`：点选 Run 时取该 Run 的 `workspaceId`，受理时取提交所用的 Workspace（`composerTarget`）。`inWorkspace` 的生效条件改为「选择属于当前 Workspace」，不再依赖列表是否已刷新。`RunsPanel` 的两个状态合为一个 `picked/setPicked`（消除 `picked/setPicked` 与 `pickedTask/setTask` 的命名不对称）；「新任务」只清除 `task`，保留选中的 Run。
- 证据（`.scratch/checks/fu-rv-f2/`）：RED `red`（`TEST_FAILED`：受理后列表未刷新，`task` 为 null、`run` 为 undefined）；GREEN `green`（`turnContextView.test.ts` 全部通过，含既有切换 Workspace 用例）。
- 度量：`inWorkspace` CC 1（`--no-coverage`，单测全覆盖）。mutator（`mutator.txt`）6 个变异点 5 KILLED、1 SURVIVED：`mine?.task ?? null` → `||`，Task id 不会是空串，二者等价，不再加测。dryer 无候选。
- 验收项：AC1 切换回到「新任务」、切回可继续：通过（自动化，既有用例与新用例）；AC2 `TaskElsewhere`：未改动，既有测试保留；AC3：未验证（待原生验收）。
- 合并记录（2026-11-10）：F2 随 `codex/p1-fu-review` `fdc001e51` 并入 `codex/p1-followups-77-83`，合并提交 `cd4b43d9`，`pnpm check` 经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行（pre-commit），exit 0——Rust 1129 passed／0 failed／26 ignored，desktop 430／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）；State 保持 open，待签名 A 原生验收。

## 原生复核（2026-11-10，候选 a38eaf6b 签名 A）

- 对象：签名 A（[构建与签名记录](../deliveries/final-a38eaf6b-2026-11-10/README.md)，外层 CDHash `f82df176…b576`，从集成 HEAD `a38eaf6b3` 构建；按用户授权只出 A）。
- 记录：原生记录分支 `codex/p1-native-a38eaf6b` `c2d75e26b`（只改 `.scratch/`）快进进入 `codex/p1-followups-77-83`；复用 `a38eaf6b3` 的检查回执（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）。[原生复核记录](../deliveries/native-a38eaf6b-2026-11-10/README.md)「0 收尾与启动」与「票 77」两节。
- 界面工具 cmux-cua，用 `open -a` 在 ws-60014fae 与 ws-card 之间切换两个来回；全程未点发送，ModelRequest、Attempt 与 Run 数不变（[db-before](../deliveries/native-a38eaf6b-2026-11-10/t77/db-before.txt)／[db-after](../deliveries/native-a38eaf6b-2026-11-10/t77/db-after.txt)）。SecurityAgent 监视 0 次命中。

## Closeout record（2026-11-10，签名 A 原生复核后本地关闭）

| 验收项                                                                                                     | 结论 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ---------------------------------------------------------------------------------------------------------- | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 切换到另一个 Workspace 后发送区回到「新任务」，不显示其他 Workspace 的 Task 行与卡片；切回后原 Task 可继续 | 通过 | 原生：切走两次均显示「新任务」、Run 列表只有 ws-card 的 1 张卡片（[ax-03](../deliveries/native-a38eaf6b-2026-11-10/t77/ax-03-switch1-ws-card.tsv)、[ax-05](../deliveries/native-a38eaf6b-2026-11-10/t77/ax-05-switch3-ws-card.tsv)、[s2](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s2-switch1-ws-card.png)、[s4](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s4-switch3-ws-card.png)）；切回两次续作行恢复为原 Task `01a1c110` 第 4 轮、4 张卡片且无 ws-card 卡片（[ax-04](../deliveries/native-a38eaf6b-2026-11-10/t77/ax-04-switch2-back-ws60014fae.tsv)、[ax-06](../deliveries/native-a38eaf6b-2026-11-10/t77/ax-06-switch4-back-ws60014fae.tsv)、[s3](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s3-switch2-back-ws60014fae.png)、[s5](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s5-switch4-back-ws60014fae.png)）。自动化：`fu-77-red`／`fu-77-green`、评审修复 F2 [`fu-rv-f2`](../../checks/fu-rv-f2/) |
| 旧 Task 残留时直接发送，宿主仍返回 `TaskElsewhere`，既有测试保留                                           | 通过 | 宿主 `TaskElsewhere` 的两处既有测试未改，`a38eaf6b3` 上 `pnpm check` exit 0（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)；builder 普通 hook 同样 exit 0，见[构建与签名记录](../deliveries/final-a38eaf6b-2026-11-10/README.md)第 2 节）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| 在签名 A 上用 `open -a` 切换两个 Workspace 复核发送区与 Run 列表                                           | 通过 | [timeline](../deliveries/native-a38eaf6b-2026-11-10/t77/timeline.txt)、`t77/ax-01`–`ax-06`、`t77/shots/s1`–`s5`；退出为 `shutdown forced:false`（[quit](../deliveries/native-a38eaf6b-2026-11-10/t77/quit.txt)）                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

限制：原生复核未点发送。「切回后实际续作一轮」与「受理后、列表刷新前再发送」只有自动化证据（`turnContextView.test.ts` 与评审修复 F2 用例），未在签名 A 上发真实请求。窄窗口下续作说明挤压右侧按钮的现象记为原生记录中的观察，不在本票范围。

未推送、未合 main、未写 GitHub。

## 并入 main 与评审记录（2026-11-10）

`codex/p1-followups-77-83` `7a39f0337` 已快进并入 `main`。并入前的两轴评审（`b8fccb7c3...7a39f0337`）对本票有两点记录，State 不变：

- 「切回后可继续」的自动化证据是 `inWorkspace` 的纯函数用例，证明续作目标选对了；没有用例经发送区带 `taskId` 真正续作一轮。宿主侧未改。
- 实施记录里「显示与实际发送一致」在评审修复 `930fa9954` 之后不完全成立：受理后、列表刷新前，发送区显示「新任务」，实际发送续作刚受理的 Task。`main` 在本票之前也是这样，不违背本票验收；交[票 84](84-relay-reason-by-stage-review-followups.md) 第 3 项。

窄窗口下按钮被挤压的观察另立[票 85](85-composer-narrow-buttons.md)。未推送、未写 GitHub。
