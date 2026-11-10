# 79：窄窗口下审阅卡「重命名（自 …）」不溢出，版本事实行「字节」不拆行

ID: 79
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 并入集成分支 `codex/p1-followups-77-83` 合并提交 `a26a03ee`，`pnpm check` PASS，合并后 WebKit 布局夹具 24/24，两项验收按票面以夹具为证据，本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 实施记录、合并记录与 Closeout record：并入集成分支后本地关闭）
Updated: 2026-11-10（并入集成分支 `a26a03ee`，本地 closed／completed）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 审阅卡的重命名来源标签在窄宽度下换行或截断，版本事实行的单位与数值不被拆成两行。

**来源：** 候选 048ea270 原生复核与 review-card-layout 评审中记录的两项既知观察（[native-048ea270 §2](../deliveries/native-048ea270-2026-11-10/README.md)、[review-card-layout 整合](../integrations/review-fix-a9928e98-2026-11-09/README.md)）。

## Acceptance criteria

- [ ] 400px 与 460px 窗宽下，「重命名（自 …）」不产生横向滚动，「字节」与数值同在一行。
- [ ] WebKit 布局夹具覆盖这两个用例，既有 1100／460／400 用例不回退。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
- 2026-11-10（集成 code-review，协调者裁定）：`Facts` 的修改连带作用于运行卡，已裁定接受，不修。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-79`（worktree `.claude/worktrees/t79`，起点 `codex/p1-followups-77-83`）。

**根因与改动**

- 重命名标签 `{row.change}` 所在 span 没有任何断行规则，长路径在窄宽下撑出卡片，页面随之横向滚动。改为与旁边路径一样 `break-all`（`ReviewPanel.tsx` `FileRowView`）。
- 版本事实值 `Facts` 的 `dd` 用 `break-all`，CJK 任意处可断，于是「字／节」被拆。改为 `break-keep [overflow-wrap:anywhere]`：中文词保持完整，只有比列还宽的整段才被强行折断（`RunsPanel.tsx` `Facts`，运行卡共用）。
- 仅靠 keep-all 时数值与「字节」之间的空格仍是断点（变异 V1 证实 400px 下会断在这里），`versionText` 改用不换行空格 ` ` 连接数值与单位；`reviewView.test.ts`、`restoreView.test.ts` 的期望字面量同步。

**证据**（WebKit 布局夹具 `.scratch/checks/review-card-layout-harness/`，Playwright WebKit 2359）

- 夹具新增：每张卡右溢出量、页面横向滚动量、每个「N 字节」区间的行数；新增用例 460／400 各三项（重命名不溢出且无横向滚动、长事实值不溢出、字节不拆行），并加入长符号链接目标的 `link` 卡。
- RED：`.scratch/checks/fu-79-narrow-red-2/`（最终匹配式，修复前代码）：460 重命名溢出 68px、400 溢出 128px（页面横滚 63px）、400 「54 字节」两行；460 字节用例修复前已通过，与原生观察「400 下拆字」一致。`fu-79-narrow-red/` 为首次运行，保留。截图 `before-review-460/400.png`。
- GREEN：`.scratch/checks/fu-79-narrow-green/` 22/22；加入 link 卡后 `.scratch/checks/fu-79-narrow-green-2/` 24/24，既有 1100／560／460／400 用例均通过。截图 `after-review-*.png`。
- `pnpm check`：提交 hook 首次因 `terminal::tests::a_ready_server_whose_listener_goes_away…` 端口 55217 被占用失败（与本改动无关，见 `fu-79-narrow-green/hook-1-port-flake.log`），重试 PASS（`hook-2-pass.log`：Rust 996 通过／22 ignored，前端 426，Gateway 48，脚本 145）。

**度量**（`.scratch/checks/fu-79-quality/`、`.scratch/checks/fu-79-mutants/`）

- CRAP：`versionText` CC 5、覆盖 100%、CRAP 5.0；`FileRowView`、`Facts` CC 1（TSX 无单测加载）。
- dryer 0.8：`reviewView.ts:42-53`（`versionText`）与 editorView／modelServiceView／pauseView／toolchainView 的结构性重复在改动前已存在，本票未引入，未处理。
- 变异（收据＋compare）：R1 重命名去 `break-all`、F1 dd 改回 `break-all`、F2 dd 去 `break-keep`、V1 不换行空格改回空格均 KILLED（基线 `baseline`）；F3 dd 去 `overflow-wrap:anywhere` 在旧夹具 SURVIVED，补 link 卡后 F3-r2 KILLED（基线 `baseline-2`）。

**验收项**

- [x] 400px 与 460px 窗宽下「重命名（自 …）」不产生横向滚动，「字节」与数值同在一行：WebKit 夹具通过（green-2）。签名 A 原生复核：未验证（待原生验收）。
- [x] WebKit 布局夹具覆盖这两个用例，既有 1100／460／400 用例不回退：green-2 24/24。
- 交回前已并入集成分支 `codex/p1-followups-77-83`（含 77、83；无冲突）：合并后 WebKit 夹具 `.scratch/checks/fu-79-narrow-green-3-merged/` 24/24，`pnpm check` exit 0（Rust 996／22 ignored，前端 427，Gateway 48，脚本 145，日志 `pnpm-check-merged.log`）。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-79` HEAD `601e6717c`（实现提交 `cef9c829b` 夹具用例、`77d0ef875` 修复、`6b89be1c0` 长事实值用例与度量、`282c7c944` 实施记录，及两次并入集成分支的合并）。
- 合并提交：`a26a03ee`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `3d80db807`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 由合并提交的 pre-commit 运行于合并后的树，PASS——Rust 1128 passed／0 failed／26 ignored，desktop 429／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-79-a26a03ee/pnpm-check.log)）。实施记录中 worktree 内的 Rust 996／22 与此不符，以合并后的计数为准。
- 合并后 WebKit 布局夹具：在集成树 `a26a03ee` 上经 `pnpm check:evidence run` 重跑，PASS 24/24（[收据](../../checks/merge-79-a26a03ee/webkit-layout/receipt.json)，Playwright WebKit 2359）。
- 协调者裁定：`Facts` 为运行卡共用组件，运行卡事实值的断行随之改为中文词不拆，接受；运行卡其他「N 字节」处的普通空格不在本票范围。

## Closeout record（2026-11-10，并入集成分支后本地关闭）

两项验收按票面以 WebKit 布局夹具为证据；签名 A 原生复核不是本票必需项（协调者确认）。

| 验收项                                                                        | 结论 | 证据                                                                                                                                                                                                                                                                                                                                |
| ----------------------------------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 400px 与 460px 窗宽下「重命名（自 …）」不产生横向滚动，「字节」与数值同在一行 | 通过 | RED [`fu-79-narrow-red-2`](../../checks/fu-79-narrow-red-2/)（460 溢出 68px、400 溢出 128px 且横滚 63px、400「54 字节」两行）；合并后夹具 [`merge-79-a26a03ee/webkit-layout`](../../checks/merge-79-a26a03ee/webkit-layout/) 中 460／400 重命名与字节用例通过；变异 R1、V1 KILLED（[`fu-79-mutants`](../../checks/fu-79-mutants/)） |
| WebKit 布局夹具覆盖这两个用例，既有 1100／460／400 用例不回退                 | 通过 | 夹具新增 460／400 各三项用例；合并后 24/24，既有 1100／560／460／400 用例均通过；变异 F1、F2、F3-r2 KILLED                                                                                                                                                                                                                          |

未推送、未合 main、未写 GitHub。
