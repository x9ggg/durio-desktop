# 85：1100 宽窗口下发送区「继续任务」状态的按钮不被挤成多行

ID: 85
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-14 用户接受集中验收结果，本地关闭）
Assignee: none
Blocked by: none
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-14 本地 closed／completed，追加 main 合入记录；恢复远端后创建映射、同步实现／验收／关闭并回读）
Updated: 2026-11-14（已接受、本地关闭并合入 main）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其范围、领域契约、验证规则与授权边界；编号为本地编号。本票是 77–83 并入 main 后的跟进小修，不阻塞 47／76 的阶段判定与接受；修复产生新产品候选时，按 74／76 既有流程重新签名并做必要原生复核。

**What to build:** 发送区处于「继续任务…」状态且续作说明较长时，「新任务」与「加入编辑器选区」两个按钮各自保持单行；续作说明自己换行或截断。

**来源：** 票 77 在签名 A `a38eaf6b` 上的原生复核观察 1（[原生复核记录](../deliveries/native-a38eaf6b-2026-11-10/README.md)）。窗口宽 1100 时，续作说明把右侧两个按钮挤成窄列：「新任务」一字一行，「加入编辑器选区」拆成 3 行（[s1](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s1-ws60014fae-continuing.png)、[s3](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s3-switch2-back-ws60014fae.png)、[s5](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s5-switch4-back-ws60014fae.png)）。「新任务」状态下两个按钮都是单行（[s2](../deliveries/native-a38eaf6b-2026-11-10/t77/shots/s2-switch1-ws-card.png)）。两轴评审核对过：77–83 没有一张票覆盖它，79 只管审阅卡。

## Acceptance criteria

- [x] 1100 宽窗口、续作说明超过一行时，「新任务」与「加入编辑器选区」各自单行，发送区不产生横向滚动。
- [x] 「新任务」状态的布局不变，既有 1100／460／400 布局用例不回退。

## Scope and verification

按 ub-mode 与 [docs/agents/testing.md](../../../docs/agents/testing.md)：先取得真实 RED，再做最小实现；复用既有用例，不设测试数量配额。以 WebKit 布局夹具或签名 A 原生复核为证据，普通浏览器不替代。

## Implementation record（2026-11-14）

- 起点：`codex/84-relay-reason-by-stage`，HEAD `7eae4d735e27b43ec97cc4a038e15cd1d487f1a8`，工作区 clean。票 84 的全部产品改动与既有证据保留；本票只改 `RunsPanel.tsx` 的 `NextTurnLine` 共用按钮样式，增加 `shrink-0 whitespace-nowrap`，让续作说明使用剩余宽度自行换行。
- 新增 [WebKit 夹具](../../checks/fu-85-composer-harness/layout.test.mjs)，渲染真实 `RunsPanel`、应用 CSS 和 App 同款容器，Tauri／编辑器边界使用合成数据。1100／460／400 宽各核对续作、初始新任务与点击「新任务」复位；另补票 84 受理后列表尚未刷新时的显示、按钮可用性和再次发送 `taskId`。
- RED：[composer-red-2](../../checks/fu-85-composer-red-2/receipt.json) 为有效行为失败：1100 宽「新任务」3 行、「加入编辑器选区」4 行，窄窗亦挤压；7 项中 5 项失败。首次 [composer-red](../../checks/fu-85-composer-red/receipt.json) 保留，其中受理窗口用例因夹具 HTTP 来源无法使用 `crypto.randomUUID` 超时；改成拦截的 HTTPS 来源后，该用例在产品修复前已通过，不拿首次超时作为产品 RED。
- GREEN：[composer-green](../../checks/fu-85-composer-green/receipt.json) 7/7。1100 宽长说明 4 行，两个按钮各 1 行，页面与该行横向溢出均为 0；1100 新任务状态的几何测量与 RED 逐项相同。460／400 两状态按钮也均为 1 行、无横向滚动（修复前新任务按钮也会拆为 2 行，现一并改善）。[修复后截图](../../checks/fu-85-render-green/continuing-1100.png)、[测量](../../checks/fu-85-render-green/measure.json)。
- 既有审阅卡夹具未改：[review-green](../../checks/fu-85-review-green/receipt.json) 24/24，包含 1100／560／460／400。前端 `pnpm --filter @durio/desktop build` exit 0（[日志](../../checks/fu-85-desktop-build.log)）；其大 chunk 提示保留，不影响构建。
- `scripts/agent-checks/heavy.sh pnpm check` exit 0：[日志](../../checks/fu-85-pnpm-check.log)，Rust 1131 passed／0 failed／26 ignored，desktop 431、Gateway 48、scripts 145 全部通过；票 84 相关用例仍通过。维护文档检查通过。
- 度量：`crapper --no-coverage` 中 `NextTurnLine` CC 1，未生成覆盖率，CRAP 不作数值断言；`dryer --threshold 0.8` 改动前后输出相同，无新重复；`mutator --scan --lines 290` 无可变异 AST 站点（本次只改 CSS 类字符串），不宣称变异通过。工具输出在 [plans](../../checks/fu-85-plans/)。
- 全量检查、候选身份、两票逐项证据与原生复核步骤集中在 [84／85 验收包](../deliveries/84-85-acceptance-2026-11-14/README.md)。State 保持 open，等待用户集中接受；未提交、未推送、未合 main、未写 GitHub。

## Comments

- 2026-11-10：按用户裁定「按建议做」新建。未认领、未实施；未推送、未写 GitHub。
- 2026-11-14：用户要求实现本票、保留票 84 并准备集中验收。实现及 WebKit 验证完成，见上；尚未制作本轮签名 A 或执行原生复核。
- 2026-11-14：用户随后明确授权构建、签名新 A 并完成集中原生验收。新 A CDHash `5dc67827fde5759064901d19ce05a4d10840542a`，strict 验签通过。实测 1100×760 窗口：长续作说明 3 行、两个按钮单行，横向滚动探测无位移；新任务、重选原任务与 Workspace 往返均通过。前后 Run／ModelRequest／Attempt 为 5／23／25，未发送模型请求，正常退出；精确尺寸和原始 AX／截图见 [集中原生验收](../deliveries/native-84-85-2026-11-14/README.md)。460／400 继续复用 WebKit 回归。State 保持 open 待用户集中接受，未提交、未推送、未合 main、未写 GitHub。

## Closeout record（2026-11-14，用户接受并本地关闭）

用户原话：「接受 #84／#85 的集中验收结果，关闭两票，并本地提交实现和验收证据，暂不推送。」据此设置 `State: closed`、`Resolution: completed`；`GitHub: none`、`Sync: pending` 保持，不声称远端已关闭。

两项验收均已满足：1100×760 新 A 原生长说明换行、两按钮单行及横向探测通过；新任务／复选／Workspace 往返通过。1100 新任务布局几何不变及 460／400 回归由已绑定 WebKit 证据承担，可选窄窗原生项没有扩测。

接受候选为 `7eae4d735` 加 #85 已评审补丁（SHA-256 `73e9acfcbfc8ab55c96ae97fb2b7b3b6829d3a2c31ab5f3e9eef249551b07683`），新 A CDHash `5dc67827fde5759064901d19ce05a4d10840542a`。本地两轴评审无发现，原生完成后源码和签名包回读一致；Run／ModelRequest／Attempt 保持 5／23／25。完整 [集中验收包](../deliveries/84-85-acceptance-2026-11-14/README.md)、[原生报告](../deliveries/native-84-85-2026-11-14/README.md) 及历史失败／限制保留。

本次授权覆盖实现、验收证据和关闭记录的本地提交；#84 已有提交 `7eae4d735` 保留，不改写历史。不推送、不合 main、不写 GitHub。

## Main integration record（2026-11-14）

用户随后明确要求「把 #84／#85 的实现和验收记录本地合入 main，暂不推送」。`main` 从 `042e74c6aec2e34e23e7743db64fa0cfd550309f` 快进到来源分支 `codex/84-relay-reason-by-stage` 的 `33d58189bb5f27d00699528ce55977ee55730441`，包含 #84 的 `7eae4d735` 与 #85／集中验收的 `33d58189b`。无冲突、未生成新的产品代码，复用该提交已通过的 pre-commit `pnpm check` 和已接受原生证据；[合入回读](../deliveries/native-84-85-2026-11-14/main-merge.json) 记录树身份与检查日志哈希。State 保持 closed／completed，来源分支保留。后续只提交合入记账；未推送、未写 GitHub。
