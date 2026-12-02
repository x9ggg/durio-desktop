# 157：全局替换、手动代码检查点与撤销替换

ID: 157
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: 155, 158
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track D1 · Wave 2，与 [156](156-rule-files-and-path-matched-injection.md) 并行；**唯一 Wave 2 Schema 迁移：v56 → v57**；依赖 [155](155-global-instructions-and-instruction-management.md) 串行化核心库迁移序列，依赖 [158](158-file-tree-move-and-batch-operations.md) 避免 `store/review.rs`、`FilesPanel.tsx` 与编辑器交接热点碰撞）。依据：[票 22 Answer](22-project-workbench.md#answer)（Q17）、[票 09 Answer](09-file-git-recovery.md#answer)、[票 19 Answer](19-storage.md#answer)（Q10／Q12）与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

将全局搜索升级为「搜索与替换」，支持在当前工作目录或整个项目范围内预览替换并执行逐处、逐文件或全部替换：非脏磁盘文件严格遵循两段式协议（先落原字节检查点与逐文件意图，再持实时编辑器交接写盘），已打开的未保存脏缓冲留在编辑器内存中以单次 `⌘Z` 可撤销、绝不静默写盘，正在被活跃 Run 写入的文件默认跳过并支持二次确认针对具体跳过集合强制替换；支持一键「撤销替换」，经版本、实时脏缓冲与工作目录对象身份三重预检安全回退磁盘改动（任一冲突默认整批暂缓，支持仅恢复干净项），且全程不污染 Agent 改动批次但完整纳入混合来源归因与 5 GB 共享检查点保留上限。

## Blocked by

- [155：全局指令、按文件说明开关与说明文件管理页](155-global-instructions-and-instruction-management.md)（串行化 Schema 迁移 v55 → v56 → v57）
- [158：文件树同根拖放移动与多选批量操作](158-file-tree-move-and-batch-operations.md)（收敛用户写入归因与文件面板共享接缝）

## Scope & Implementation Contracts

- **独立两段式检查点存储（Schema v56 → v57，绝不写入 `change_batch`）**：
  - 新增 `replace_operation`（`STRICT`，操作身份、`project_id`、查询摘要、时间、状态 `pending`／`applied`／`partiallyApplied`／`undone`／`partiallyUndone`／`cleared`／`unknown` 与脏缓冲项说明）、`replace_checkpoint_entry`（`STRICT`，关联 `operation_id`、`workspace_id`、`root_volume`、`root_object`、`rel_path`、`before_blob TEXT REFERENCES blob(id)`、期望 `before` 版本、`after` 版本、编码／BOM 元信息、逐项状态 `pending`／`applied`／`skipped`／`failed`／`unknown`／`restored`／`held`／`cleared` 与跳过原因）及 `replace_undo_attempt`（记录每次撤销尝试的意图与结果）。
  - **两段式耐久顺序（票 19 Q10）**：应用替换前先将全部目标磁盘文件原文存入 `Blob Store`，再在核心库提交 `replace_operation` 与逐文件 `pending` 意图记录；提交成功之后才开始写盘并逐项写入实际结局。持久化失败绝不开启新磁盘写入；崩溃重启后对悬停 `pending` 项按磁盘核对分类。
  - **显式 Blob 归属与 5 GB（`5,000,000,000` bytes）共享容量**：在项目彻底清除（含 `project_blob_select_sql` 与 `blob_referenced_outside_project`）、追踪清理、追踪彻底清除与完整备份中显式登记 `replace_checkpoint_entry.before_blob` 归属；将替换手动检查点与 Agent 批次检查点统一按 Blob ID 去重计入 `5,000,000,000` bytes（5 GB）／30 天保留清理，清理事务内重查撤销中／暂缓保护，并在同一事务释放引用与将 `replace_operation` 标为 `cleared`（不可恢复）。
- **同源匹配器、预览边界与编码／行尾保真**：
  - 预览替换与执行替换共用同一匹配器：磁盘文件基于真实解码内容与 `FileVersion` 计算精确匹配和正则捕获组替换，脏缓冲基于编辑器当前内容与 revision 计算（支持发现仅在脏缓冲中出现的新匹配），绝不从搜索 200 字符截断片段拼凑替换结果。
  - 当搜索触发 `SEARCH_LIMITS`（10,000 处／2,000 文件／30 s）或部分不可用工作目录被跳过时，禁用无边界「全部替换」或显式限定并标注为「仅替换当前已预览范围」。
  - 磁盘写回按原文件 UTF-8／UTF-16 BOM 与字节区间精准替换，完整保留非 BMP 字符及未改动行的原始行尾（含混合行尾），不经会统一全文件行尾的常规路径静默改写未改动行。
- **实时编辑器交接、脏缓冲双轨、强制 busy 与混合来源归因**：
  - 宿主在最终写盘前通过 `Buffers::reserve_editor` 取得并持有 `EditorWrite` 交接直至落盘（等待用户先释放再复核），使用替换专属策略（不使用通用 `WriteFirst`）：预览时已脏的文件在前端以**单次 Monaco 编辑事务**内存替换并保持未保存（一次 `⌘Z` 撤销）；临发布前新变脏的磁盘目标跳过写盘并列明原因；干净打开标签同步更新基准与展示，若更新间隙变脏则保留内存并报冲突。
  - 命中活跃 Run 正在写入的 busy 文件默认跳过并逐项列明原因；用户点击「强制替换被跳过项」二次确认后，**仅放行已确认的具体 busy 文件集合**，且仍严格复核原预览 `FileVersion`、实时编辑器交接、目录对象身份与发布条件，绝不静默改用磁盘最新版本。
  - `BatchWriters` 用户写入查询纳入 `replace_checkpoint_entry`（含替换写盘、撤销写盘及结果未知的悬停意图），确保与活跃 Run 并发命中同路径时标「混合来源」且 Agent 恢复绝不覆写用户替换。
- **撤销替换与三重恢复预检**：
  - 撤销同样先写撤销意图记录并保有恢复前依据；整批预检逐文件核对：`current_version == after_version`、目标 Workspace 实时 `DirectoryIdentity` 与原 `(root_volume, root_object)` 一致（阻止异对象重新定位后将旧检查点写入拷贝目录）、以及实时编辑器非脏（已变脏判为 **Held（暂缓）**）。
  - 任一文件冲突默认整批暂缓、零磁盘写入；用户显式选择「仅恢复干净项」时仍逐项临发布复核版本、交接与对象身份后写回 `before_blob`；重复撤销幂等，绝不二次覆写已恢复项；对仅在脏缓冲替换的项明确提示用户在对应标签使用 `⌘Z` 撤销。

## Acceptance Criteria

- [x] 非空 v56 核心库升级到 v57 后旧数据完好、`PRAGMA foreign_key_check` 零异常，且旧库逆向升级测试与核心库表清点断言全部通过。
- [x] 搜索面板支持替换预览（含正则捕获组）及逐处／逐文件／全部替换；命中搜索上限或有不可用根时限制或诚实标注仅替换已预览范围；磁盘替换保留 UTF-8／UTF-16 BOM、非 BMP 字符与未改行的混合行尾。
- [x] 两段式耐久与实时交接成立：原字节 Blob 与逐文件意图在任何磁盘写入之前提交，写盘途中模拟持久化失败或崩溃重启按事实核对状态；预览时脏缓冲仅在编辑器内存以单次 Monaco 事务替换且保未保存；临发布前由干净变为脏的文件跳过写盘并列原因；版本已变、受限、只读、busy 文件均跳过并逐项报原因；二次强制 busy 仅放行已确认子集且复核原版本。
- [x] 撤销替换经三重预检：全部一致时写回 `before_blob` 并幂等；任一文件在磁盘被修改、在编辑器变脏或所属 Workspace 经异对象重新定位后，默认整批暂缓零写入；选择「仅恢复干净项」仅恢复未冲突项并复核最终条件；脏缓冲替换项提示在编辑器用 `⌘Z` 撤销。
- [x] 替换与撤销（含结果未知意图）不进入 Agent `Change Batch`，但准确计入 `BatchWriters`：活跃 Run 与用户替换命中同路径时标「混合来源」，Agent 恢复不覆盖用户改动。
- [x] 替换检查点与 Agent 批次检查点按 Blob ID 去重共享 `5,000,000,000` bytes（5 GB）／30 天保留上限，清理事务重查恢复／暂缓保护并同步标不可恢复；同一 `before_blob` 被另一项目或 Trace 共享引用时，项目彻底清除与追踪清理均不误删该 Blob，且完整备份与恢复准确保留。
- [x] 完整 `pnpm check` exit 0，含接缝 ① 与接缝 ③ 新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track D1 · Wave 2，Blocked by `155, 158`，推进唯一 Wave 2 Schema 迁移 v56 → v57），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/157-global-replace-checkpoint-undo` @ `5fb57727c` [主实现 `bfcd81bcc` ＋ 修复 `5fb57727c`]，Wave 2，合并提交 `fa200da6c`，双轴评审加固 `8bdf40c9d`，Schema v56 → v57，待用户接受）：完成 `replace_operation`／`replace_checkpoint_entry`／`replace_undo_attempt` 两段式耐久表（绝不写入 `change_batch`）、`before_blob` 显式归属与 5 GB（`5,000,000,000` bytes）／30 天共享去重保留清理；落地同源预览与执行匹配器（含 UTF-8／UTF-16 BOM、非 BMP 与混合行尾保真、单文件／脏缓冲匹配上限截断识别）、实时 `EditorWrite` 交接与脏缓冲单次 Monaco 原子撤销替换、强制 busy 二次子集复核、三重预检撤销替换（版本／`DirectoryIdentity`／实时非脏）与 `BatchWriters` 混合来源归因。双路独立核验通过（`verifier-rust-157` #85、`verifier-ts-157` #86），随后在双轴 `code-review` 修复 `8bdf40c9d` 中补齐多 Workspace 原子 `WriteCoordinator::publish_all_async`（消除 AB-BA 死锁）、将 `replace_operation` 纳入 Q6 `execution_blockers` 与失败收束、新增 `ReplaceUndoStatus::Unknown` 如实汇报 Phase-2 持久化失败已写盘文件、优化 `store/review.rs` `workspace` 关联与 `coalesce(ended_at, settled_at)` 并新增 Seam B/C 回归测试，获终审批准（`review-154-std` #141、`review-154-spec` #142），完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
