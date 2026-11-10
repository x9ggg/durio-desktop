# 78：诊断导出被保存面板取消时给出可见提示

ID: 78
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-10 签名 A 原生复核通过：取消、Go to Folder Return、正常导出、blocked 导出四项均通过，三项验收均有证据，`DiagnosticsExport` CRAP 已经协调者裁定接受，本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-10 本地新建，远端恢复后创建真实映射；追加 2026-11-10 实施记录与合并记录：并入集成分支，仍 open 待签名 A 原生验收；追加 2026-11-10 签名 A 原生复核与 Closeout record：本地关闭）
Updated: 2026-11-10（签名 A 原生复核并入 `c2d75e26b`，本地 closed／completed）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 P1 阶段判定后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 诊断导出在保存面板返回取消或无路径时，界面显示「未导出」与原因，而不是静默恢复按钮；Go to Folder 中按 Return 导致整个面板关闭的行为如实提示。

**来源：** 74 观察项：Go to Folder 用 Return 收起会关闭整个保存面板，不写文件，界面无提示；Escape 只关 Go to Folder（[native-048ea270 §3a](../deliveries/native-048ea270-2026-11-10/README.md)）。Spec 复审 #4（[SPEC](../deliveries/p1-coordinator/review-048ea270-20261110/SPEC.md)）。

## Acceptance criteria

- [x] 保存面板取消或未返回路径时，导出入口显示未导出及原因，按钮状态与事实一致。
- [x] 正常导出与 blocked 场景导出的既有证据与行为不变。
- [x] 在签名 A 上复核 Return 收起 Go to Folder 的路径。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。涉及界面的项以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Comments

- 2026-11-10：协调者按用户裁定「都按你建议」新建。来源为候选 048ea270 的两轴复审与原生复核观察（[处置记录](../deliveries/p1-coordinator/review-048ea270-20261110/README.md)）。未认领、未实施；未推送、未写 GitHub。
- 2026-11-10（集成 code-review，协调者裁定）：`DiagnosticsExport` CRAP 20 不再拆：决策已抽到 `exportNotice` 并有单测，剩余是 try/catch 与状态，只有 WebKit 夹具覆盖，接受。为供夹具而 export 该组件，已裁定接受。
- 2026-11-10（评审修复 F4，分支 `codex/p1-fu-review`）：`App.tsx` 的 `DiagnosticsExport` 提示状态改用 `runView.ts` 既有的 `Tone`，不再内联 `'ok' | 'active' | 'err'`；纯类型重构，`pnpm --filter @durio/desktop typecheck` 前后 PASS（`.scratch/checks/fu-rv-f4/check-before`／`check-after`）。

## 实施记录（2026-11-10）

分支 `codex/p1-fu-78`（起点 `codex/p1-followups-77-83`）。

**在哪一层区分：** 宿主 `export_diagnostics` 的返回形状是 `Result<Option<String>, String>`，`choose_path` 把保存面板取消和面板没有交回路径都映射为 `Ok(None)`，宿主自己也分不出两者（Go to Folder 中按 Return 同样落在这里）。因此不改宿主与接口，在前端处理 `null`：`startupView.ts` 新增纯函数 `exportNotice(path)`，`null` 给出 `active` 色调的「未导出：保存面板已取消或没有返回保存位置，未写出文件。在「前往文件夹」里按 Return 会关闭整个保存面板；请双击候选目录后再存储。」；有路径时与原文案一致。`App.tsx` 的 `DiagnosticsExport` 改为对任何返回都设置提示，并导出该组件供 WebKit 夹具渲染。Rust 未改动。

**证据（`.scratch/checks/`）：**

- RED：`fu-78-export-notice-red-2`（`exportNotice(null)` 返回 `undefined`，即原来的静默行为；有路径的用例同时通过）。`fu-78-export-notice-red-1-INVALID-missing-export` 是缺少导出时的加载失败，不作为 RED。
- GREEN：`fu-78-export-notice-green`、`fu-78-export-notice-green-2`（加入组件导出后的基线）。
- WebKit 夹具：`fu-78-export-harness/`（真实 `DiagnosticsExport` 与应用 CSS，Tauri invoke 逐次交回 null／路径／拒绝），GREEN `fu-78-export-webkit-green` 4/4：取消时导出中按钮为「正在导出诊断包…」且禁用，结束后恢复「导出诊断包」可用，并显示未导出及原因；400px 视口提示不溢出面板；正常导出仍显示「已导出到 …」；宿主错误仍原样显示。
- 变异：把组件接线还原为旧的 `if (path)`，`fu-78-compare-webkit-silent-cancel-report.json` KILLED；`exportNotice` 中 `if (!path)`、`if (true)` 两个手工变异 KILLED（`fu-78-compare-notice-negated-report.json`、`fu-78-compare-notice-always-path-report.json`）。`fu-78-invalid/` 保留基线过期导致的 INVALID 比较。

**度量：** crapper：`exportNotice` CC 2、覆盖 100%、CRAP 2.0；`DiagnosticsExport` CC 4、Node 覆盖 0%、CRAP 20.0（改前 CC 5、CRAP 30；该组件只由 WebKit 夹具覆盖，crapper 的 Node 覆盖看不到）。mutator 在 `exportNotice` 上无变异点，已手工变异。dryer（阈值 0.8）未报告涉及改动函数的重复。

**验收项现状：**

- 保存面板取消或未返回路径时显示未导出及原因、按钮状态与事实一致：通过（WebKit 夹具与单元测试；原生面板上的表现未验证（待原生验收））。
- 正常导出与 blocked 场景的既有证据与行为不变：宿主与导出接口未改，正常路径文案不变（单元测试与夹具覆盖）；blocked 场景仍走同一组件与同一宿主命令，原生复核未验证（待原生验收）。
- 在签名 A 上复核 Return 收起 Go to Folder 的路径：未验证（待原生验收）。

## 合并记录（2026-11-10）

- 来源：`codex/p1-fu-78` HEAD `0585eaa6736ad80264aa992cedbdae29a5277f59`（`cbf874b7` 实现与测试、`5d3047c9` 实施记录、`0585eaa6` 合入集成分支至 77）。
- 合并提交：`ae4f7496e0c612cc1268f3881c8685934dd84e01`（`--no-ff` 并入 `codex/p1-followups-77-83`，第一父 `20129c76`），无冲突。
- `pnpm check`：经 `scripts/agent-checks/heavy.sh` 在合并后的树上运行，exit 0——Rust 1128 passed／0 failed／26 ignored，desktop 429／0，gateway 48／0，scripts 145／0，文档 PASS（[日志](../../checks/merge-78-ae4f7496/pnpm-check.log)）。
- 协调者裁定：`DiagnosticsExport` CRAP 20（CC 4，只有 WebKit 夹具 `fu-78-export-harness/` 覆盖，crapper 读不到 Node 覆盖）暂接受，不为它新建 React 组件 Node 测试，留待集成 code-review 复核。

| 验收项                                                         | 现状                                                                                                                                                   |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 保存面板取消或未返回路径时显示未导出及原因，按钮状态与事实一致 | 逻辑与布局通过（`fu-78-export-notice-red-2`／`-green-2`、`fu-78-export-webkit-green` 与合并后 `pnpm check`）；原生保存面板上的表现未验证（待原生验收） |
| 正常导出与 blocked 场景导出的既有证据与行为不变                | 宿主与导出接口未改，正常路径文案不变（单元测试与 WebKit 夹具）；blocked 场景原生复核未验证（待原生验收）                                               |
| 在签名 A 上复核 Return 收起 Go to Folder 的路径                | 未验证（待原生验收）                                                                                                                                   |

State 保持 open：剩签名 A 原生验收（原生保存面板取消提示、blocked 场景复核、Return 收起 Go to Folder），以及集成 code-review 对 `DiagnosticsExport` CRAP 的复核。未推送、未合 main、未写 GitHub。

## 原生复核（2026-11-10，候选 a38eaf6b 签名 A）

- 对象：签名 A（[构建与签名记录](../deliveries/final-a38eaf6b-2026-11-10/README.md)，外层 CDHash `f82df176…b576`，从集成 HEAD `a38eaf6b3` 构建；按用户授权只出 A）。
- 记录：原生记录分支 `codex/p1-native-a38eaf6b` `c2d75e26b`（只改 `.scratch/`）快进进入 `codex/p1-followups-77-83`；复用 `a38eaf6b3` 的检查回执（[日志](../../checks/merge-review-cd4b43d9/pnpm-check.log)）。[原生复核记录](../deliveries/native-a38eaf6b-2026-11-10/README.md)「票 78」一节。
- 界面工具 cmux-cua，保存面板经 `openAndSavePanelService` 发键与区域截图；全程未点发送，SecurityAgent 监视 0 次命中（[securityagent-watch](../deliveries/native-a38eaf6b-2026-11-10/t78/securityagent-watch.txt)）。

## Closeout record（2026-11-10，签名 A 原生复核后本地关闭）

| 验收项                                                                   | 结论 | 证据                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| ------------------------------------------------------------------------ | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 保存面板取消或未返回路径时，导出入口显示未导出及原因，按钮状态与事实一致 | 通过 | (1) Escape 取消：显示「诊断包 未导出」及原因，按钮恢复可用，未写出文件（[c1-01](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/c1-01-panel-open.png)、[c1-02](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/c1-02-after-cancel.png)、[ax-c1](../deliveries/native-a38eaf6b-2026-11-10/t78/ax-c1-after-cancel.tsv)）；(2) Go to Folder 中按 Return 关闭整个面板后显示新的未导出提示，无写入（[g1](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/g1-goto-opened.png)、[g3](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/g3-after-return.png)、[ax-g3](../deliveries/native-a38eaf6b-2026-11-10/t78/ax-g3-after-return.tsv)、[g-no-write](../deliveries/native-a38eaf6b-2026-11-10/t78/g-no-write.txt)）。自动化：`fu-78-export-notice-red-2`／`-green-2`、`fu-78-export-webkit-green` |
| 正常导出与 blocked 场景导出的既有证据与行为不变                          | 通过 | (3) 正常导出到数据区外，26 行、结构与 048ea270 §3b 相同，脱敏扫描无凭证样值（[n3](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/n3-exported.png)、[ax-n3](../deliveries/native-a38eaf6b-2026-11-10/t78/ax-n3-exported.tsv)、[n-export-structure](../deliveries/native-a38eaf6b-2026-11-10/t78/n-export-structure.txt)）；(4) blocked 场景导出 501 B、仅 metadata 与 summary，与 048ea270 一致（[b-launch](../deliveries/native-a38eaf6b-2026-11-10/t78/b-launch.txt)、[b1](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/b1-blocked-diagnostics.png)、[b6](../deliveries/native-a38eaf6b-2026-11-10/t78/shots/b6-blocked-exported.png)、[b-export-structure](../deliveries/native-a38eaf6b-2026-11-10/t78/b-export-structure.txt)）                                                           |
| 在签名 A 上复核 Return 收起 Go to Folder 的路径                          | 通过 | 同 (2)：Return 仍关闭整个保存面板，界面如实提示未导出                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

`DiagnosticsExport` CRAP 20 已由协调者在集成 code-review 中裁定接受（见 Comments）。退出均为自然退出（[quit-real](../deliveries/native-a38eaf6b-2026-11-10/t78/quit-real.txt)、[b-quit](../deliveries/native-a38eaf6b-2026-11-10/t78/b-quit.txt)）。

未推送、未合 main、未写 GitHub。
