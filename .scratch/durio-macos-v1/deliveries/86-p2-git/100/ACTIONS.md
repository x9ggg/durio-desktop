# 100 实现者行动日志

角色：票 100 实现者（全新上下文）。原始证据根 `/Users/nineofour/Durio-artifacts/p2-git-86/100/`（下称 `EVIDENCE/`）。

| 时间（UTC+8） | 动作 | 理由 |
| --- | --- | --- |
| 2026-11-18 | 读 ORIGINAL-REQUEST、HANDOFF、SESSION、规格 86、票 100／41 Q8、92／93／94／96 交付与 SCENARIOS、docs/agents、CODING_STANDARDS | 执行契约与上游契约（93 两段式记录、collection pending、92 观察三态） |
| 2026-11-18 | `git worktree add .claude/worktrees/100-durio-commit-marks-and-operation-log -b ticket/100-… 0c3accb68` | 起点为 INT 当前 HEAD；已核对 `int/p2-git-86` 仍为 `0c3accb68` |
| 2026-11-18 | `cp -a` INT 树 ignored sidecars（`diff -r` 一致）；`pnpm install --offline --frozen-lockfile` | 票树缺 sidecars 与依赖；沿用 98 merger 的物化做法，不改锁文件 |
| 2026-11-18 | 设计数据形状：协议 `GitOperationLog {entries, marks}`、`GitLogEntry::{Panel, Effect}`、`GitCommitMark`；宿主 `GitPanel::operation_log` 由既有 `git_panel_operation` 与 `tool_call.git_effects` 读取合并，不新增表或列 | 票「不另建存储」；SHA→Run/ToolCall 的标记判定只在宿主一处（CODING_STANDARDS「一个结论只有一个来源」） |
| 2026-11-18 | run_manager 夹具新增 `fx_with_real_git`（工具链登记真实 CLT）与 `panel`／`area`／`panel_parts` 字段 | 接缝②需要同一 Workspace 的真实面板 Git 与脚本化 Run 共用一份工具链登记；默认夹具的合成 CLT 不变 |
| 2026-11-18 | 先加返回空值的 `operation_log` 桩以便编译，再存 RED：`red-log`（effect 列表为空的断言失败，面板提交已真实成功） → 实现 `git_panel/log.rs` 与 `CoreStore::workspace_git_effects` → `green-log` PASS | 编译失败不算 RED |
| 2026-11-18 | 前端纯视图：`red-log-view`（8 例断言失败）→ `gitOperationLogView.ts`；`red-log-flow`（3 例）→ 读取流程、跳转事件与聚焦滚动；`gitPanelResultText` 抽出 `gitPanelOutcome` 复用 | 面板只做呈现；结果未记下／收束 pending 沿用 93 文案 |
| 2026-11-18 | `red-uncertain`（Run 期间面板提交，归属仍为 false）→ `store/git_effects.rs` 把终端交叠与面板操作交叠合为 `user_overlap` 一处 SQL → `green-uncertain` PASS | 场景 14 归属部分；一处判定 |
| 2026-11-18 | 写 `red-unrecorded`：结果没能记下的面板操作（Blob 只读）之后的 Git 效果须为归属不确定 | 93 契约：`result: null` 不能当作已结束 |
| 2026-11-18 | 薄 JSX：`GitRecords`（历史＋操作记录共用一次读取）、`DurioMark`／`ToolCallLink`、RunsPanel 订阅跳转、ToolCallCard 聚焦 | 薄组件 CC≤2，逻辑在纯视图 |
| 2026-11-18 | `green-views`：4 个视图测试文件 73 例 PASS | 视图 GREEN 与相邻回归 |
| 2026-11-18 | `red-unrecorded` → 加 `ended_at IS NULL` → `green-unrecorded` PASS | 结果未记下 = 仍在进行 |
| 2026-11-18 | 覆盖率：`coverage-rust`／`coverage-rust-2`（`git_` 109 例）、`coverage-protocol`（5 例）、`coverage-ts`（73 例）；crapper `--use-existing-coverage` → 40 个变更函数全部 <10（最高 9.01）；dryer 0.8 仅原有未改的 main.rs 对 | 度量门槛 |
| 2026-11-18 | 删去 `marks` 的 SHA 去重与面板交叠里的「意图早于观察结束」条件 | 前者由界面 `find` 取第一条，属死代码；后者见 A3，否则就是无法杀死的存活 |
| 2026-11-18 | 补强宿主用例：非 Git 时与无变化的 ToolCall、面板暂存与被 hook 拒绝的提交、Agent 在并发窗口内提交、另一 Workspace 结果未记下 | 为变异补测试；首次运行时另一 Workspace 的登记切换了当前 Workspace，导致第二次面板操作在登记意图前被拒，于是改为重新登记原 Workspace（baseline-2 失败原件保留） |
| 2026-11-18 | 变异：TS 24／24 K，Rust 17／17 K（manual-mutate.py → run-mutation-isolated.py，receipt＋compare） | 只认 receipt＋compare |
| 2026-11-18 | Prettier 格式化变更文件；docs:check PASS | 提交前格式门槛；格式变化的适用性已在 README 写明 |
| 2026-11-18 | 经 heavy.sh 做产品提交 `414ece7d7`，正常 hook 完整 `pnpm check` exit 0 | 正常完整 hook |
| 2026-11-18 | 合入 INT tip `42fa0f33e` → `f6afbe281`（无冲突）；merge 不跑 pre-commit，另经 heavy.sh 在合并树上跑完整 `pnpm check`，exit 0 | 交回前合入 INT 并重跑受影响检查 |
