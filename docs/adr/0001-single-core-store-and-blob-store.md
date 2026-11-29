---
status: accepted
date: 2026-10-31
---

# 单一核心库加内容寻址 Blob 库，宿主独占写入

> 2026-11-01 范围修订（[票 38](../../.scratch/durio-macos-v1/issues/38-embedding-service-selection.md#answer)、[ADR 0005](0005-parse-level-engine-typescript6-language-service.md)）：Codebase Intelligence 模块整体移出 macOS 初版，下文所述「按 Workspace 独立的可丢弃代码索引库」随之移出初版，初版现行有效的文件集合为 3 个（SQLite 核心库、内容寻址 Blob 库、Agent Provider 私有目录）。原文保留作历史依据。

durio 的应用事实（身份与关系、审批与授权、审计、Trace 元数据与用量、验证与评测记录、项目与全局记忆）全部保存在一个由 Rust 宿主进程独占打开与写入的 SQLite 核心库；大对象（附件快照、原始请求与响应记录、完整工具结果、代码检查点文件内容、评测快照）保存在按内容标识去重的 Blob 库，引用与计数记在核心库；代码索引按 Workspace 放独立的可丢弃索引库；Agent Provider 的私有状态放宿主分配的私有目录，不作为事实来源。命令受理（Accepted）以核心库事务提交为准。这样做是为了让“Rust 宿主是唯一写入权威”有单一事务边界，让跨项目查询、先无项目后绑定的 Session、Trace 清除与记忆的联动不跨库，并把 Provider 与 TS 进程完全挡在核心库文件之外。详细契约见决策票 [本地持久化的写入责任、恢复一致性与保留边界是什么？](../../.scratch/durio-macos-v1/issues/19-storage.md#answer)（GitHub：nineofoursyrup/durio-desktop#19）。

## Considered Options

- **按 Project 分库**：便于“删文件即清除”，但 Session 先无项目后绑定要搬行，跨项目用量与全局记忆仍需一个全局库，且 WAL 下跨 ATTACH 库事务不保证原子。未采用。
- **记忆单独 `memory.db`**（设计稿示意）：保留“复制 SQLite 文件”迁移，但 Trace 彻底清除联动与来源 Task 引用跨库不原子。未采用；记忆迁移只走 JSON 导出。
- **TS 进程只读直连核心库**：省一层查询 API，但表结构会变成跨进程契约。未采用；读写均经宿主 API。
- **代码检查点用影子 Git 仓库**（OpenCode 做法）：白得增量压缩与 diff，但引入 git 子进程以及项目可控配置／filters 的执行风险。未采用；检查点复用 Blob 库与核心库的文件版本集合记录。

## Consequences

- 四个文件集合之间没有跨文件事务：写入顺序固定（Blob 先落盘再写引用；索引库只引用核心库身份），并需要孤儿回收与缺失核对。
- 核心库 WAL + `synchronous=FULL`、不开 `fullfsync`：已提交事务在进程崩溃后不丢失；OS 崩溃与断电下 macOS 的 fsync 不保证落盘，最近的 Accepted 可能丢失，该边界写入契约，是否开启 fullfsync 交质量票实测。
- 数据目录固定在 Tauri `app_data_dir`，初版不可配置；撤销与清除记入独立账本，备份恢复后重放。
