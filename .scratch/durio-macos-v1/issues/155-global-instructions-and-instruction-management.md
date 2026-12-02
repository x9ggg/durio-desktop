# 155：全局指令、按文件说明开关与说明文件管理页

ID: 155
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: none
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track C1 · Wave 1，与 [158](158-file-tree-move-and-batch-operations.md) 并行；**唯一 Wave 1 Schema 迁移：v55 → v56**）。依据：[票 22 Answer](22-project-workbench.md#answer)、[票 19 Answer](19-storage.md#answer)、[ADR 0001](../../../docs/adr/0001-single-core-store-and-blob-store.md)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

让用户可以在应用顶层全局「指令」面板编写、启停并持久化跨所有项目生效的全局指令（严格先于目标工作目录的根说明文件注入，即使该工作目录关闭了项目说明文件总开关也照常生效，且在保存、Turn 准备与完整备份三处均受已知秘密防线保护），同时在项目页新增「说明文件与规则」管理分节展示当前工作目录的说明文件加载顺序、覆盖关系、截断、估算与按需说明文件，并支持按单个说明文件启停加载——停用后无论是发往模型的 Turn 上下文还是 Verification Plan 都不会再读取该文件，且 Trace 与 ContextBreakdown 显式区分全局指令、说明文件与规则文件并呈现实际注入 `≈` token 估算。

本票拥有 Schema `v55 → v56`、全局指令、根说明单文件开关、统一说明文件解析入口与项目页分节骨架；`.durio/rules/*.md` 的发现、解析与按路径运行时注入由后续 [票 156](156-rule-files-and-path-matched-injection.md) 承接，本票不预先承诺规则解析能力。

## Blocked by

None (can start immediately)

## Scope & Implementation Contracts

- **Core Store 前向迁移（v55 → v56）**：
  - 新增应用级单行表 `global_instructions`（`STRICT`，正文、启用开关、更新时间）：随完整备份快照导出，绝不受项目彻底清除或 Workspace 移除影响。
  - 新增 `workspace_instruction_override`（`STRICT`，复合主键 `(workspace_id, rel_path)`，外键关联 `workspace(id)`，启用标志、更新时间）：纳入项目彻底清除删除链与核心库表清点清单。
  - 在单事务内重建 `turn_context` 表，完整保留 `STRICT`、`(turn_id, ordinal)` 主键、成对 `NULL`／状态 `CHECK`、出向外键、`turn_context_snapshot_blob` 索引及既有 `workspace_id`（含历史 `NULL`）；扩展 `role` 约束显式支持 `globalInstructions`、`instructionFile`、`ruleFile`、`projectManifest`、`projectFacts`、`attachment`；新增可空 `trigger_path` 列（历史行保持 `NULL`，不回填虚构值）。
  - 适配下游：追踪内容清理清空 `trigger_path = NULL` 且附件枚举不计入 `globalInstructions`/`ruleFile`；Trace 导出对 `trigger_path` 保持与路径一致的脱敏和清理边界；核心库 FTS5 保持既有来源白名单（全局指令与规则不入 FTS）；更新旧库升级逆向测试辅助。
- **三处已知秘密防线与全局指令 CRUD**：
  - 宿主提供全局指令读取与保存命令；保存边界校验 UTF-8 ≤ 32 KiB 并复用含 `pending`＋`confirmed` 集合的 `KnownSecrets` 检查，命中已知秘密即拒绝保存。
  - Turn 准备时使用宿主最新 `Redactor` 复核（覆盖「先存全局指令、后登记凭证」场景）：命中时拒绝注入并记为 `Missing`，零明文落入 `snapshot_blob`、提示词、Trace 或导出；顶层「指令」面板如实提示已存内容命中当前已知秘密需清理。
  - 完整备份创建前核查全局指令：若已存内容命中当前已知秘密则直接拒绝创建备份并说明原因（不静默改写备份快照，严守票 19 Q12 备份不含凭证契约）。
- **统一说明文件解析（单源决策）**：
  - 抽出单一解析入口决定目标 Workspace 生效的根说明文件，由项目页只读清单查询、`turn_context` 准备与 Verification Plan 材料读取三处共同使用。
  - 严格遵守票 22 存在优先规则：`AGENTS.md` 与 `CLAUDE.md` 并存时，若仅经单文件开关停用 `AGENTS.md`，不静默回退到 `CLAUDE.md`（两者分别记 `NotLoaded` 及明确原因），且 Verification Plan 同步不读取已停用文件。
  - 全局指令独立 32 KiB 预算，与目标根说明文件 32 KiB 预算互不挤压；工作目录总开关关闭时跳过项目说明文件但保留全局指令注入。
- **前端界面与 Trace**：
  - 应用顶层面板区新增全局「指令」面板（启用开关、编辑保存、字节与 `≈` token 估算、秘密告警反馈）。
  - 项目页新增「说明文件与规则」分节骨架（直达全局指令入口、Workspace 总开关、根说明文件加载顺序／覆盖关系／单文件启停开关／截断与估算、按需说明文件列表，并预留规则文件子区供票 156 挂接）。
  - Trace `TurnContextCard`／ContextBreakdown 显式区分「全局指令」「说明文件」「规则文件」，展示实际注入字节数与 `≈` token 估算。

## Acceptance Criteria

- [x] 非空 v55 核心库（含既有 `sent`/`notLoaded` 及 `workspace_id = NULL` 的 `turn_context` 行）前向迁移到 v56 后原记录完整可读、`trigger_path` 为 `NULL`、`PRAGMA foreign_key_check` 零异常，且旧库逆向升级测试链全部通过。
- [x] 全局指令支持读写与启停，超过 32 KiB 或命中 `KnownSecrets`（含 `pending` 与 `confirmed`）时保存被拒绝；关闭或为空时不注入空块；随完整备份导出且在项目彻底清除与 Workspace 移除后保持不变。
- [x] 「先保存全局指令，后登记同名凭证」场景下：Turn 准备拒绝注入该全局指令并记 `Missing`（零明文进 Blob／提示词／Trace／导出），全局「指令」面板显示告警，且 `create_full_backup` 明确拒绝创建备份并提示清理全局指令。
- [x] 端到端 Run 夹具（假上游）证明：启用全局指令与目标根 `AGENTS.md` 时，真实模型请求中全局指令严格先于 `AGENTS.md`；关闭目标 Workspace 说明文件总开关时，项目说明不注入而全局指令照常生效；单文件关闭 `AGENTS.md`（含与 `CLAUDE.md` 并存场景）时，不静默回退至 `CLAUDE.md`，且真实请求与 Verification Plan 均不包含被停用文件内容。
- [x] 追踪内容清理正确将 `turn_context.trigger_path` 置空且不将 `globalInstructions`/`ruleFile` 归入附件；全局指令正文与路径不进入核心库 FTS5；项目页「说明文件与规则」分节与 Trace `TurnContextCard` 准确展示加载顺序、状态、截断及实际注入 `≈` token 估算。
- [x] 完整 `pnpm check` exit 0，含接缝 ①②③ 新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track C1 · Wave 1，推进唯一 Wave 1 Schema 迁移 v55 → v56），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/155-global-instructions-and-management` @ `e9167623c` [主实现 `ed646d855` ＋ 修复 `a99fc350d`/`e9167623c`]，Wave 1，合并提交 `82654e608`，双轴评审加固 `8bdf40c9d`，Schema v55 → v56，待用户接受）：完成 `global_instructions`、`workspace_instruction_override` 与 `turn_context`（`globalInstructions`/`instructionFile`/`ruleFile`＋`trigger_path`）迁移及清理／导出／FTS5 适配；落地三处已知秘密防线（保存边界、Turn 准备 `contains_secret_any` 含 `pending`+`confirmed` 并在 `8bdf40c9d` 补齐 Seam A 回归测试、完整备份 fail-closed 核验）、单源说明文件解析（项目页、`turn_context` 与 Verification Plan 共用）及顶层 `<GlobalInstructionsPanel />`、项目页「说明文件与规则」分节与 Trace `TurnContextCard` 展示。双路独立核验通过（`verifier-rust-2` #36、`verifier-ts` #42），并在 `8bdf40c9d` 补齐 Seam A（`pending_known_secret_blocks_both_global_instructions_and_rules_during_turn_prep`）与 Seam C（`seam_c_unified_155_157_159_backup_erasure_ledger_and_restore_reconcile`），通过双轴 `code-review` 终审（`review-154-std` #141、`review-154-spec` #142）与完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
