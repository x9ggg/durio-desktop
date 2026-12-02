# 156：`.durio/rules/*.md` 规则文件解析与按路径单次注入

ID: 156
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: 155
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track C2 · Wave 2，与 [157](157-global-replace-checkpoint-and-undo.md) 并行；**不改动核心库 Schema**，复用 [票 155](155-global-instructions-and-instruction-management.md) 的 `turn_context.role = 'ruleFile'`、`trigger_path`、`workspace_instruction_override` 与项目页分节骨架）。依据：[票 22 Answer](22-project-workbench.md#answer)、[票 25 Answer](25-isolation-route.md#answer)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

让目标工作目录顶层 `.durio/rules/*.md` 中的路径条件规则文件在 Run 启动时被安全解析并快照，仅在用户本轮目标附件或 Agent 经宿主文件工具（`read`／`write`／`edit`）读写命中对应路径时，通过与原始文件字节分离的结构化通道向模型单次注入清晰定界的规则内容并写入 Trace（不命中绝不注入、绝不污染原文件内容或工具输出 Blob、失败／放弃释放预留、不猜测 `bash` 路径），同时在项目页「说明文件与规则」分节完整展示每条规则的匹配模式、状态、解析错误与单文件开关。

## Blocked by

- [155：全局指令、按文件说明开关与说明文件管理页](155-global-instructions-and-instruction-management.md)

## Scope & Implementation Contracts

- **顶层发现、安全边界与限额**：
  - 仅扫描目标 Workspace 根下 `.durio/rules/` **顶层** `.md` 普通文件（不递归子目录），并校验 `.durio`、`.durio/rules` 目录与候选文件 canonicalize 后均未通过 symlink 逃出目标 Workspace。
  - 实施明确的候选数上限（64 个）与单文件读取／解析护栏，避免目录膨胀导致全量预读；超限项如实记为 `NotLoaded`（注明原因）。
  - 解析标准 YAML frontmatter（`---` 起止）中的 `paths`（字符串或字符串数组，`globs` 接受为同义别名），模式必须为相对目标 Workspace 根的 glob（拒绝 `/` 开头与 `..` 段）。缺少 frontmatter、`paths` 为空、YAML 错误、非法 glob、非 UTF-8、越界 symlink 或命中已知秘密（含 `pending`/`confirmed`）的文件绝不自动注入，记为 `NotLoaded` 或 `Missing` 并写明具体原因。
- **启动快照、独立预算与去重**：
  - Run 受理前若目标 Workspace 未关闭说明文件总开关，对全部已启用（经 `workspace_instruction_override` 过滤）的有效规则拍下内存只读快照；在途 Run 始终使用启动快照，磁盘外部修改仅在下一个 Run 生效。
  - 规则文件使用独立于全局指令（32 KiB）与根说明文件（32 KiB）的 **单次 Run 规则合计 32 KiB 预算**（单条超限按 UTF-8 字符边界截断；剩余预算不足以容纳后续命中规则时记为 `NotLoaded` 并标明原因）。
  - 同 Run 共享一套去重与预算状态（覆盖 Turn 附件与并发 ToolCall）：Turn 目标 Workspace 附件优先占用预算，同批次多条命中规则按相对路径字典序处理；兄弟 Workspace 同名相对路径绝不误触发目标 Workspace 规则。
- **三时点严格分离（文件字节 ≠ 模型工具结果 ≠ Trace `sent`）**：
  - 绝不向原始文件步骤输出字节或持久化 `ToolOutput` Blob 拼接规则正文（保护 Pi `edit` 首读计算全文、`write` 丢弃步骤返回值与 `read` 分页截断／offset 报错语义）。
  - 宿主通过协议中与原始 `output` 独立的结构化字段返回本次文件操作新命中的已脱敏规则；Gateway 在 `read`／`write`／`edit` 完成正常分页、截断或结果消息并形成最终 `AgentToolResult` **之后**，将转义定界的 `<durio-rule path=".durio/rules/...">...</durio-rule>` 作为独立内容块附加到 `AgentToolResult` 交给模型，完整保留原分页提示与原文件字节。
  - 仅在规则确定交付到启动上下文或最终 `AgentToolResult` 时，在同一事务中分配 `ordinal`、核验同 Run 去重并写入 `turn_context(role = ruleFile, state = sent, trigger_path, snapshot_blob)`；若步骤失败、`abandon`、取消、offset 越界报错或传输缺口导致模型未收到，必须释放该规则的预留占用且不记为 `sent`，使后续成功读写仍可触发。
  - 显式语义：Turn 目标附件命中在首个模型请求前注入；`read` 命中在返回内容时即刻注入；未经先读的盲 `write`／`edit` 命中时，规则随该次工具结果返回并自模型下一步生效；`bash` 不做静态路径猜测触发。
- **项目页与 Trace 呈现**：
  - 接入票 155 预留的项目页「说明文件与规则」规则子区，完整展示每条顶层 `.durio/rules/*.md` 的匹配模式、单文件开关、启用／停用／无效原因、截断与估算。
  - Trace `TurnContextCard` 展示每条已注入或未加载规则的「规则文件」角色、触发路径、快照查看入口与 `≈` token 估算。

## Acceptance Criteria

- [x] 顶层 `.durio/rules/*.md` 解析支持 `paths`（字符串与数组）及 `globs` 别名；拒绝子目录扫描、越界 symlink（目录或文件）、`/` 开头与 `..` 模式、缺失 frontmatter、空 `paths`、YAML 语法错误、已知秘密与超候选上限文件，上述情形均记 `NotLoaded`/`Missing` 并附明确原因，绝不在 Run 开始自动注入。
- [x] 端到端 Run 夹具（假上游）证明：未命中规则的读写及兄弟 Workspace 同名相对路径时，模型请求零出现目标规则；Turn 目标附件命中时在首个模型请求前注入；`read`、`write`、`edit` 命中目标路径时，首次可见请求收到独立 `<durio-rule>` 块且同 Run 后续重复读写不再重复注入；回读被 `edit` 修改的磁盘源码、原 `read` 分页提示与完整工具输出 Blob 均零污染，Trace `turn_context` 准确记录 `role = ruleFile`、`trigger_path` 与内容快照。
- [x] 工具步失败、`abandon`、取消或 `read` offset 越界报错时，未交付给模型的规则不会记为 `sent` 且释放预留，随后同一 Run 对命中路径的成功读写仍能正常注入；单次 Run 规则累计超过 32 KiB 预算时按序截断／记 `NotLoaded` 不挤压全局指令与根说明文件。
- [x] Run 启动后在磁盘修改或新增 `.durio/rules/*.md`，在途 Run 仍使用启动快照，下一个 Run 读取最新内容；按文件开关关闭或 Workspace 总开关关闭时对应规则不注入。
- [x] 项目页完整展示顶层规则文件清单、匹配模式、异常原因与单文件开关，Trace 与前端视图测试覆盖全部状态。
- [x] 完整 `pnpm check` exit 0，含接缝 ①②③ 新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track C2 · Wave 2，Blocked by `155`，不改动核心库 Schema），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/156-rule-files-path-injection` @ `69403edfb` [主实现 `7dfc046c2` ＋ 修复 `69403edfb`]，Wave 2，合并提交 `dbef007a0`，无 Schema 变更，`PROTOCOL_VERSION = 14`，待用户接受）：完成顶层 `.durio/rules/*.md` 发现、symlink 边界、64 文件候选上限与 YAML frontmatter `paths`/`globs` 解析（`instructions/rules.rs`）；落地 Run 启动内存快照、独立 32 KiB 规则预算、同 Run 跨附件与并发 ToolCall 去重，以及三时点严格分离（控制协议独立 `RuleInjection` 字段、Gateway `fileTools.ts` 在最终 `AgentToolResult` 后附加 `<durio-rule>` 块且零污染原始文件字节与工具输出 Blob、失败／`abandon`／取消／越界释放预留不记 `sent`）；接入项目页 `rules-slot` 与绝对路径 watch 刷新及 Trace 展示。双路独立核验通过（`verifier-ts` #74、`verifier-rust` #75；Seam 1 `instructions::rules::tests`、Seam 2 `run_manager::tests::rules` E2E 与 Seam 3 Gateway/前端测试全绿），并在 `8bdf40c9d` 补齐 Seam A 跨票测试、通过双轴 `code-review` 终审（`review-154-std` #141、`review-154-spec` #142）与完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，cmux 原生界面验收与缺陷修复（`fix/154-native-findings` @ `eaf5cacc3`，待用户接受）：Round 1（`91768d302`）中 S1.3 负向与 S1.4 正向规则注入／去重通过，S1.2 检出缺少 frontmatter 的无效规则虽显示「无效规则」「当前不注入」，仍渲染已勾选复选框「单文件已启用」。随后在 `eaf5cacc3` 修改 `apps/desktop/src-tauri/src/instructions/rules.rs` 对全部 `Invalid`（含候选超限溢出）与 `Missing` 规则统一置 `toggleable: false`（补 Rust 单测与前端视图测试），获独立双轴复审 `review-native-fix`（#151）0 findings 与全量 `pnpm check` 2,680 通过；Round 2（`eaf5cacc3`）R2-S1.2 定向复验通过，无效规则渲染「无效规则」、原因与静态「不可启用」（0 复选框），3 条有效规则回归正常，详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)。保持 `State: open（已实现并通过 cmux 原生验收于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（含 R2-S1.2 无效规则复验通过，详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
