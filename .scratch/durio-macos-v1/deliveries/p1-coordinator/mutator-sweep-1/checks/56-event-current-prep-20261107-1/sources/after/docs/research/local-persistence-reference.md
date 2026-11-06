# 本地持久化参考：SQLite、参考产品落盘做法与 macOS 数据目录的第一方事实

调查日期：2026-10-31。供 [本地持久化的写入责任、恢复一致性与保留边界是什么？](../../.scratch/durio-macos-v1/issues/19-storage.md) 讨论使用；不构成 durio 的产品决议、支持矩阵或验收结论。

存放说明：暂存于主工作树 `docs/research/`，**未提交、未推送**。按仓库约定留在主工作树，未建分支。没有做任何数据库实验，没有安装依赖，没有调用模型，没有读取凭证。源码是下载到会话临时目录后阅读的（npm／crates.io tarball、`raw.githubusercontent.com` 固定 commit、blobless 浅克隆只用来列文件）。

## 基线与证据等级

| 对象 | 本次基线 | 获取方式与限制 |
| --- | --- | --- |
| SQLite 文档 | `https://www.sqlite.org/{wal,pragma,lang_attach,lang_vacuum,backup,c3ref/backup_finish,limits,fts5,howtocorrupt}.html`，滚动版本；chronology 显示最新发布为 **3.54.1（2026-10-16）** | 整页 curl 后转文本，引文为原文；文档对应"当前版本"，没有逐页版本号 |
| macOS 系统手册 | 本机 `man 2 fsync`、`man fcntl`、`man tmutil`；macOS 27.2（Build 26B123） | 本机已安装的 Apple 手册页，属第一方；仅代表这一系统版本 |
| Apple 开发者文档 | File System Programming Guide 附录（archive，页脚 "Updated: 2018-04-09"）；`isExcludedFromBackupKey` 与 "Accessing files from the macOS App Sandbox" 的 DocC JSON | archive 页较旧；DocC 页没有修订日期 |
| Claude Code 文档 | `https://code.claude.com/docs/en/{sessions,checkpointing,claude-directory,data-usage,settings}.md`，滚动版本，HTTP 200 | 只用文档，没有读源码（闭源）；CLI 版本号未取得 |
| Codex 源码 | `openai/codex` tag `rust-v0.166.0`，commit `6ff1e1ca3b30fc8b914720681fcf5fe62e95f856`（npm `@openai/codex@0.166.0`，2026-10-29） | 只读了 `codex-rs/state`、`codex-rs/rollout` 的部分文件 |
| Codex 文档 | `https://developers.openai.com/codex/config-reference`、`/config-advanced`（308 跳转到 `learn.chatgpt.com/docs/config-file/...`），HTTP 200 | 滚动版本 |
| OpenCode 源码 | `anomalyco/opencode` tag `v1.19.5`，commit `810c0eba1a7348036f8bdf61e6632d0c36c6876c`（npm `opencode-ai@1.19.5`，2026-10-28） | 只读了 snapshot、storage、database、global、db 命令等文件；没读文档站 |
| LangGraph.js | npm `@langchain/langgraph-checkpoint-sqlite@1.1.0`（2026-10-12）`dist/index.js` | 读的是发布产物，不是仓库源码；npm 元数据没有 `gitHead` |
| Rust crates | crates.io：`rusqlite 0.41.1`（2026-10-28）、`libsqlite3-sys 0.39.1`（2026-10-25）、`sqlite-vec 0.1.9`（2026-03-31，最新预发布 `0.1.10-alpha.4`，2026-05-18）、`tauri 2.12.5`、`tauri-plugin-sql 2.6.0`、`dirs 7.0.0` | 读的是 crate 包源码；GitHub API 被限流，`gh` 账户不可用，所以没有 GitHub release 页数据 |

证据标记：**事实**是本次读到的第一方正文或源码；**推断**是从事实推出、没有直接原文的结论；**未核实**是没有找到第一方来源的内容。

---

## 一、已核实的第一方事实

### 1. SQLite（sqlite.org，查阅 2026-10-31，对应 3.54.x 文档）

**WAL 并发与主机约束**（`wal.html`）
- **事实** "readers do not block writers and a writer does not block readers"；但 "since there is only one WAL file, there can only be one writer at a time."
- **事实** "All processes using a database must be on the same host computer; WAL does not work over a network filesystem. This is because WAL requires all processes to share a small amount of memory…"
- **事实** 同页缺点列表还写道："Transactions that involve changes against multiple ATTACHed databases are atomic for each individual database, but are not atomic across all databases as a set."

**ATTACH 跨库事务**（`lang_attach.html`，原话）
- **事实** "Transactions involving multiple attached databases are atomic, assuming that the main database is not ":memory:" and the journal_mode is not WAL. If the main database is ":memory:" or if the journal_mode is WAL, then transactions continue to be atomic within each individual database file. But if the host computer crashes in the middle of a COMMIT where two or more database files are updated, some of those files might get the changes where others might not."

**`PRAGMA synchronous` 在 WAL 下的耐久含义**（`pragma.html`、`wal.html`）
- **事实（所有级别都适用）** "Transactions are durable across application crashes regardless of the synchronous setting or journal mode." 也就是说，进程崩溃不会因为 synchronous 级别丢失已提交事务。
- **事实 EXTRA** "EXTRA is no different from FULL in WAL mode."
- **事实 FULL** 使用 VFS 的 xSync，"ensures that an operating system crash or power failure will not corrupt the database"；"FULL is atomic, consistent, isolated, and durable (ACID) in WAL mode"。`wal.html`："Writers sync the WAL on every transaction commit if PRAGMA synchronous is set to FULL but omit this sync if PRAGMA synchronous is set to NORMAL."
- **事实 NORMAL** "WAL mode is safe from corruption with synchronous=NORMAL … WAL mode does lose durability. A transaction committed in WAL mode with synchronous=NORMAL might roll back following a power loss or system crash." 这时只有 checkpoint 会发出 sync。
- **事实 OFF** "If the application running SQLite crashes, the data will be safe, but the database might become corrupted if the operating system crashes or the computer loses power"（整句在 OFF 条目中，本次摘录在 "operating system" 处截断）。
- **事实 默认值**（`libsqlite3-sys 0.39.1` 附带的 `sqlite3.c` 3.54.1）：`SQLITE_DEFAULT_SYNCHRONOUS` 为 2（FULL），`SQLITE_DEFAULT_WAL_SYNCHRONOUS` 默认等于前者。
- 汇总（依据上面的原文）：

| 级别（WAL） | 进程崩溃 | OS 崩溃／断电 |
| --- | --- | --- |
| OFF | 已提交事务保留 | 可能损坏数据库 |
| NORMAL | 已提交事务保留 | 不会损坏，但最近提交的事务可能回滚 |
| FULL／EXTRA | 已提交事务保留 | 文档称 ACID 且不损坏，前提是下层 sync 可信（见下面 macOS 一项） |

**macOS 的 fullfsync 与 F_FULLFSYNC**
- **事实**（`pragma.html`）`fullfsync`："The default value of the fullfsync flag is off. Only Mac OS X supports F_FULLFSYNC." `checkpoint_fullfsync` 的默认值也是 off，仅在 checkpoint 时使用 F_FULLFSYNC；"If the fullfsync flag is set … the checkpoint_fullfsync setting is irrelevant."
- **事实**（本机 `man 2 fsync`，macOS 27.2）："while fsync() will flush all data from the host to the drive … the drive itself may not physically write the data to the platters for quite some time and it may be written in an out-of-order sequence. Specifically, if the drive loses power or the OS crashes, the application may find that only some or none of their data was written." 并说 "This is not a theoretical edge case."，建议数据库使用 F_FULLFSYNC。
- **事实**（本机 `man fcntl`）`F_FULLFSYNC`："Does the same thing as fsync(2) then asks the drive to flush all buffered data to the permanent storage device"，"currently implemented on HFS, MS-DOS (FAT), Universal Disk Format (UDF) and APFS"；另有 `F_BARRIERFSYNC`（fsync 加写屏障，"no assumption should be made on what has been persisted or not when this call returns"）。
- **事实**（`howtocorrupt.html`）"SQLite must believe whatever the operating system and hardware tell it about the status of sync requests." 在 WAL 模式下 "the only time that a failed sync operation can cause database corruption is during a checkpoint operation. A sync failure during a COMMIT might result in loss of durability but not in a corrupt database file."

**WAL 大小与 checkpoint**（`pragma.html`、`wal.html`）
- **事实** `wal_autocheckpoint` 默认 1000 页（`SQLITE_DEFAULT_WAL_AUTOCHECKPOINT`）；"All automatic checkpoints are PASSIVE."；设为 0 或负数则关闭。自动 checkpoint 由触发阈值的那次 COMMIT 所在线程执行，所以个别 COMMIT 会明显变慢。
- **事实** WAL 默认 checkpoint 后不截断，而是从头覆盖重用；"The checkpoint does not normally truncate the WAL file (unless the journal_size_limit pragma is set)." 1000 页 "about 4MB"。
- **事实** `journal_size_limit` 默认 -1（无限制）；每次提交或 WAL 重置时，超出限制就截断到该值；设 0 则总是截断到最小；**只作用于指定的单个库**，"There is no way to change the journal size limit on all attached databases using a single PRAGMA statement."

**`VACUUM INTO`**（`lang_vacuum.html`）
- **事实** "The VACUUM INTO command is transactional in the sense that the generated output database is a consistent snapshot of the original database. However, if the VACUUM INTO command is interrupted by an unplanned shutdown or power loss, then the generated output database might be incomplete and corrupt." 原库 synchronous 为 NORMAL 或 FULL 时，写完会 fsync 输出文件。
- **事实** 目标文件 "must not previously exist, or else it must be an empty file"；输出 "fully vacuumed"，"all deleted content is purged from the backup, leaving behind no forensic traces"；与 backup API 相比 "the backup API uses fewer CPU cycles and can be executed incrementally."
- **事实** "VACUUM (but not VACUUM INTO) is a write operation"。如果连接上有未结束的事务，VACUUM 会失败。

**Online Backup API**（`backup.html`、`c3ref/backup_finish.html`）
- **事实** 每次 `sqlite3_backup_step()` 只在调用期间持有共享锁；两次调用之间，如果有**其他连接或进程**写源库，"the backup will be automatically restarted by the next call"；如果是**同一连接**写入，目标库会同步更新。"when the backup operation is completed the backup database contains a consistent and up-to-date snapshot of the original"，但 "If the backup process is restarted frequently enough it may never run to completion"。

**`integrity_check` 与 `quick_check`**（`pragma.html`）
- **事实** `integrity_check` 检查乱序条目、格式错误的记录、缺页、多出或缺少的索引条目、UNIQUE／CHECK／NOT NULL 约束、freelist，以及页面重复使用或从未使用；默认最多报 100 条；**不检查 FOREIGN KEY**（要用 `foreign_key_check`）；支持按表做部分检查（3.33.0 起）。
- **事实** `quick_check` "does not verify UNIQUE constraints and does not verify that index content matches table content"；"PRAGMA quick_check runs in O(N) time whereas PRAGMA integrity_check requires O(NlogN) time where N is the total number of rows"。

**大小上限**（`limits.html`）
- **事实** `SQLITE_MAX_LENGTH` 默认 1,000,000,000 字节；实现上限 2147483645；"the complete content of each row in the database is encoded as a single BLOB. So the SQLITE_MAX_LENGTH parameter also determines the maximum number of bytes in a row."；文档建议安全敏感场景把它降到 "a few million"；运行时可以用 `sqlite3_limit(db,SQLITE_LIMIT_LENGTH,…)` 调低。

**FTS5 `trigram`**（`fts5.html`）
- **事实** "The trigram tokenizer extends FTS5 to support substring matching in general"；选项 `case_sensitive`（默认 0）、`remove_diacritics`（默认 0）；没有设置 `remove_diacritics` 时，支持带索引的 `LIKE`／`GLOB`（`case_sensitive=1` 时只能加速 GLOB）。
- **事实（限制）** "Substrings consisting of fewer than 3 unicode characters do not match any rows when used with a full-text query." LIKE／GLOB 模式里如果没有足够的非通配字符序列，"FTS5 falls back to a linear scan of the entire table." `detail=none`／`detail=column` 时，全文查询不能包含长于 3 个字符的 token。
- **未核实** 文档没有点名 CJK。**推断**：trigram 按 Unicode 字符切三元组，所以能对中文做 ≥3 字的子串匹配；1 到 2 字的中文词（很常见）在全文查询里匹配不到。

**sqlite-vec**（crates.io，查阅 2026-10-31）
- **事实** 最新稳定版 `0.1.9`（2026-03-31）；最新是预发布 `0.1.10-alpha.4`（2026-05-18），仍是 0.x。
- **事实** crate 的 `build.rs` 用 `cc` 把 `sqlite-vec.c` 带 `SQLITE_CORE` 宏编译成静态库 `sqlite_vec0`；`src/lib.rs` 只暴露 `sqlite3_vec_init`，测试代码用 `rusqlite::ffi::sqlite3_auto_extension` 注册。也就是说，它能静态链接进 Rust 进程，不依赖 `load_extension`。dev-dependency 是 `rusqlite = "0.31.0"`。

### 2. 参考产品的落盘做法

**Claude Code（文档，code.claude.com，查阅 2026-10-31，滚动版本）**
- **事实** transcript 位于 `~/.claude/projects/<project>/<session-id>.jsonl`；`<project>` 是工作目录路径，把非字母数字字符替换为 `-`，超过 200 字符时截断并加哈希。每行是一个 JSON 对象（消息、工具调用或结果、发给模型的请求记录、元数据）；"The entry format is internal to Claude Code and changes between versions"。（`sessions.md`）
- **事实** 子目录：`<session>/subagents/`、`<session>/tool-results/`（大工具输出溢写）、`<session>/mcp-tasks/`；被替换的旧 transcript 不覆盖，而是改名为 `.orphaned-<ts>-<suffix>.jsonl` 或 `.jsonl.superseded-<ts>`。（`claude-directory.md`）
- **事实** `~/.claude.json` 存放 "App state, account details, UI toggles, personal MCP servers"，以及每个项目的信任状态等。改写前备份到 `~/.claude/backups/`，"keeps the five newest, plus a copy of any version it couldn't parse"；解析失败时复制为 `.claude.json.corrupted.<timestamp>`，并让用户选择退出手修或重置。（`claude-directory.md`、`settings.md`）
- **事实** 检查点：用户每个开启一轮的提示都会创建一个 checkpoint。文件快照存在 `~/.claude/file-history/<session>/`，"keeps file snapshots for the 100 most recent checkpoints in a session"，每个文件的首个快照会保留；只跟踪文件编辑工具做的修改，"A file that only Bash commands changed isn't tracked"，外部修改也不跟踪。（`checkpointing.md`）
- **事实** 清理：`cleanupPeriodDays` 默认 30 天，最小 1，设为 0 会报校验错误。到期删除 transcript、file-history、plans、debug、paste-cache 等；无法安全确定保留期时暂停清理（`retention_sweep` 事件）。transcript 和 history "are not encrypted at rest. OS file permissions are the only protection."（`claude-directory.md`、`data-usage.md`）
- **未核实** 文档没写 Claude Code 使用 SQLite。

**Codex（源码 commit `6ff1e1ca…`／`rust-v0.166.0`；文档查阅 2026-10-31）**
- **事实（文档）** "Codex stores its local state under CODEX_HOME (defaults to ~/.codex)"，包括 `config.toml`、`auth.json`（文件凭证模式）、`history.jsonl`（"if history persistence is enabled"）、日志和缓存。`history.persistence = save-all | none`，`history.max_bytes` 超限时丢弃最旧条目并压缩文件。`log_dir` 默认 `$CODEX_HOME/log`。`sqlite_home`："Directory where Codex stores the SQLite-backed state DB used by agent jobs and other resumable runtime state."（文档里 `history.jsonl` 被描述成"session transcripts"，和源码里的 rollout 位置不一致，见未核实项。）
- **事实（源码）** rollout：`codex-rs/rollout/src/lib.rs` 定义 `SESSIONS_SUBDIR = "sessions"`、`ARCHIVED_SESSIONS_SUBDIR = "archived_sessions"`；`recorder.rs` 按 `年/月/日` 建目录，文件名为 `rollout-<timestamp>-<conversation_id>.jsonl`，`thread/revert` 产生 `…_<rollout_id>.jsonl`。有 rollout 压缩与迁移任务，二者通过 `$CODEX_HOME/.tmp/rollout-maintenance.lock` 文件锁互斥，"publish by renaming a replacement over an existing rollout path"。
- **事实（源码）** 有 SQLite 状态库，而且是**多个独立库**（`codex-rs/state/src/sqlite.rs`）：`state_5.sqlite`、`logs_2.sqlite`、`goals_1.sqlite`、`memories_1.sqlite`、`memories_v2_1.sqlite`、`queue_1.sqlite`、`thread_history_1.sqlite`；文件名里带 schema 代号；`logs` 可以放在单独的 logs home。使用 sqlx，连接池 `max_connections(5)`，busy_timeout 5 秒。
- **事实（源码）** `sqlite/connection.rs`：新库设 `auto_vacuum = INCREMENTAL`；journal 为 WAL 时设 `synchronous = NORMAL`，为 DELETE 时设 `synchronous = EXTRA`；检测到 NFS 时要求使用 DELETE journal（`RequireDelete`，否则报 "NFS database requires DELETE journaling"）。
- **事实（源码）** 损坏恢复（`runtime/recovery.rs`）："Codex keeps several independent runtime SQLite databases under one SQLite home. When SQLite reports that one of them is corrupt, automatic recovery moves only that database file and its sidecars into a backup folder so the other databases keep their data."，备份目录为 `db-backups`；`thread_history` 库的恢复模式是 `Unavailable`，其余是 `BackupAndRebuild`。`sqlite/validation.rs` 跑 `PRAGMA quick_check(1)`，有时间预算，"Each file identity is checked at most once per shared SQLite configuration."
- **事实（源码）** 诊断日志保留：`runtime/logs_maintenance.rs` 中 `LOG_RETENTION_SECONDS = 10 days`，并按容量预算把保留期减半，直到满足预算。
- **未核实** rollout JSONL 的默认自动删除期限；`sqlite_home` 的默认值（推测是 `CODEX_HOME`，没读到原文）。

**OpenCode（源码 commit `810c0eba…`／`v1.19.5`）**
- **事实** 数据目录：`packages/core/src/global.ts` 用 `xdg-basedir`，`data = path.join(xdgData, "opencode")`。在 macOS 上没有设置 `XDG_DATA_HOME` 时，**推断**为 `~/.local/share/opencode`（xdg-basedir 的默认值，本次没读它的源码）。
- **事实** SQLite 主库：`packages/core/src/database/database.ts` 默认 `<data>/opencode.db`（非 latest/beta/prod 渠道用 `opencode-<channel>.db`，可以用 `OPENCODE_DB` 覆盖）；连接时执行 `journal_mode = WAL`、`synchronous = NORMAL`、`busy_timeout = 5000`、`foreign_keys = ON`、`wal_checkpoint(PASSIVE)`；Drizzle 迁移位于 `packages/core/src/database/migration/`（最早 `20260127222353_…`）；`opencode db` 命令可以打开 sqlite3 shell。
- **事实** 旧 JSON 存储模块仍在：`packages/opencode/src/storage/storage.ts` 以 `<data>/storage/**.json` 存 session、message、part 等，用 `storage/migration` 标记文件记录 JSON 布局迁移进度；另有 `data_migration` 表（`name`、`time_completed`）。**未核实** 从 JSON 迁移到 SQLite 的具体版本和迁移代码（v1.19.5 里没找到明确的 JSON→SQLite 导入器）。
- **事实** snapshot 用**影子 Git 仓库**（`packages/opencode/src/snapshot/index.ts`）：`gitdir = <data>/snapshot/<project.id>/<Hash.fast(worktree)>`，所有命令都以 `--git-dir <gitdir> --work-tree <worktree>` 调用系统 `git`；`git init` 时设置 `GIT_DIR`／`GIT_WORK_TREE`，并配置 `core.autocrlf=false`、`core.fsmonitor=false`、`feature.manyFiles=true`、`index.version=4` 等。
- **事实** 为了加速大仓库，它把项目自己的 `objects`（及其 alternates）写进影子库的 `objects/info/alternates`（注释："Share the source object database … so seeded blobs resolve"）。未跟踪文件中超过 `2 * 1024 * 1024` 字节的被排除在快照外；清理是 `git gc --prune=7.days`。
- **事实（旁证）** `packages/desktop/src/main/migrate.ts` 显示 OpenCode 桌面版已从 Tauri 迁到 Electron，并会读取旧 Tauri 数据目录 `~/Library/Application Support/ai.opencode.desktop[.beta|.dev]`。

### 3. macOS 应用数据目录

- **事实**（Apple File System Programming Guide 附录，archive，2018-04-09）Application Support "Contains all app-specific data and support files … can include files that contain user data. By convention, all of these items should be put in a subdirectory whose name matches the bundle identifier of the app … `~/Library/Application Support/com.example.MyApp/`. Your app is responsible for creating this directory as needed." Caches 则是 "cached data that can be regenerated as needed. Apps should never rely on the existence of cache files."
- **事实**（`tauri 2.12.5` `src/path/desktop.rs`）`app_data_dir()` 解析为 `dirs::data_dir()/<identifier>`，`app_local_data_dir()` 解析为 `dirs::data_local_dir()/<identifier>`，两者都可以被 `app > appDirectoriesOverride` 覆盖。`dirs 7.0.0` 文档表格里，macOS 上 `data_dir` 和 `data_local_dir` **都是** `$HOME/Library/Application Support`。所以在 macOS 上两者解析到同一个目录。
- **事实**（Apple `isExcludedFromBackupKey` DocC，macOS 10.8+）"A key for indicating whether the system excludes the resource from all backups of app data … Set this property each time you save a file because some common file operations cause this property to reset to `false`."
- **事实**（本机 `man tmutil`）`tmutil addexclusion` 默认添加 "sticky" 排除，跟随文件或目录移动和复制，**不需要 root**；`-p`（固定路径）和 `-v`（卷）"Both require root and Full Disk Access privileges."
- **事实**（Apple "Accessing files from the macOS App Sandbox" DocC）沙盒应用首次启动时，系统 "creates a sandbox container on the file system (in `~/Library/Containers`)"；macOS 14 起用代码签名关联容器，访问其他应用的容器需要用户授权。**未核实** 容器内 Application Support 的确切子路径（常见说法是 `~/Library/Containers/<bundle id>/Data/Library/Application Support`，本次没拿到第一方原文）。
- **未核实** Spotlight `.noindex` 目录后缀：没找到 Apple 第一方文档，只有第三方文章和论坛。

### 4. LangGraph.js `@langchain/langgraph-checkpoint-sqlite@1.1.0`（npm 发布产物 `dist/index.js`）

- **事实** 依赖 `better-sqlite3 ^12.10.0`；peer 依赖 `@langchain/core ^1.1.44`、`@langchain/langgraph-checkpoint ^1.2.0`。
- **事实** `SqliteSaver.fromConnString(connStringOrLocalPath)` 等于 `new Database(path)`，可以指定任意文件路径；构造函数也接受外部传入的 `better-sqlite3` 连接。
- **事实** `setup()` 执行 `journal_mode=WAL`（只读错误会被吞掉），建 `checkpoints` 表（`thread_id, checkpoint_ns, checkpoint_id, parent_checkpoint_id, type, checkpoint BLOB, metadata BLOB`，主键为前三列）和 `writes` 表（主键 `thread_id, checkpoint_ns, checkpoint_id, task_id, idx`，另有 `task_path, channel, type, value BLOB`），并尝试 `ALTER TABLE writes ADD COLUMN task_path`。
- **事实** `put()` 是单条 `INSERT OR REPLACE`（自动提交，没有显式事务）；`putWrites()` 和 `deleteThread()` 用 `db.transaction(...)` 包裹。没有设置 `synchronous`、`busy_timeout`，也没有进程锁。
- **推断** 多进程打开同一文件的安全性完全取决于 SQLite 本身：同主机、非网络文件系统、单写者，加上 better-sqlite3 的默认 busy 行为（**未核实** 它的默认 timeout 和编译选项）。

### 5. Rust 侧 SQLite 绑定

- **事实** `rusqlite 0.41.1` 的 `bundled` feature 指向 `libsqlite3-sys?/bundled` 和 `modern_sqlite`；依赖 `libsqlite3-sys` 0.39 系列；`libsqlite3-sys 0.39.1` 附带的 `sqlite3.c` 是 `SQLITE_VERSION "3.54.1"`。
- **事实** `libsqlite3-sys 0.39.1` 的 `build.rs` 在 bundled 编译时固定加上 `-DSQLITE_ENABLE_FTS5`、`-DSQLITE_ENABLE_FTS3`、`-DSQLITE_ENABLE_LOAD_EXTENSION=1`、`-DSQLITE_ENABLE_JSON1`、`-DSQLITE_ENABLE_RTREE`、`-DSQLITE_ENABLE_DBSTAT_VTAB`、`-DSQLITE_THREADSAFE=1`、`-DSQLITE_USE_URI`、`-DSQLITE_DEFAULT_FOREIGN_KEYS=1` 等。rusqlite 侧的 `load_extension` 是独立的 feature。
- **事实** `tauri-plugin-sql 2.6.0`：`build.rs` 的 `COMMANDS = ["load", "execute", "select", "close"]`，都是暴露给前端 webview 的 IPC 命令，并附带 `api-iife.js` 全局脚本；默认权限集是 `allow-close`、`allow-load`、`allow-select`（`execute` 要另外授权）；底层用 `sqlx 0.8`。

---

## 二、对 durio 的建议（逐条核对工作假设；讨论用，不是决议）

1. **Rust 宿主唯一写入、TS 进程不直接打开核心库**：和 SQLite 的约束一致（单写者、同主机）。LangGraph SqliteSaver 会在 TS 进程里用 better-sqlite3 自己打开一个文件并设为 WAL，所以 Provider 私有 checkpoint 必须指向**单独的文件**，路径由宿主分配，**不能**是核心库，也不能被核心库 ATTACH 进事务。它的 `put()` 不在显式事务内；宿主不应把它当作权威来源。**没有矛盾。**
2. **单一核心库、WAL、`synchronous=FULL`、不开 fullfsync**：**有张力，需要明确取舍。** SQLite 文档说 FULL 在 WAL 下是 ACID，但它 "must believe whatever the operating system … tell it"；macOS 自己的 `fsync(2)` 写明 fsync 不保证落到介质，断电或 OS 崩溃时可能只写入部分数据或乱序。所以"FULL 但不开 fullfsync"在 macOS 上**无法**单靠文档保证 OS 崩溃或断电后的耐久性。它的实际收益是否明显优于 NORMAL，本次没有找到第一方说明（**未核实**），属于需要决策的风险。另外两个参考点：Codex 和 OpenCode 都用 WAL 加 `NORMAL`，都**不**开 fullfsync。进程崩溃在任何级别都不会丢失已提交事务。至于"单一核心库"，Codex 的做法正好相反：7 个独立库，损坏时只隔离坏掉的那个库并重建。这是一个可以对照的反例，不构成矛盾，但值得在拓扑讨论中权衡。
3. **大对象放内容寻址 Blob 库（temp + fsync + rename）**：和 `SQLITE_MAX_LENGTH`（默认 1e9，而且整行会编码成单个 BLOB）相符，支持把大 payload 移出表外。同样受第 2 条的 macOS fsync 语义影响：如果要求 Blob 能撑过断电，就需要 `F_FULLFSYNC`（或 `F_BARRIERFSYNC` 加排序）；rename 后是否还要 fsync 父目录，在 APFS 上的要求**未核实**。Blob 和 DB 之间不存在原子事务，需要用"先写 Blob、后登记引用"加孤儿回收来收束（推断）。
4. **每 Workspace 独立索引库**：可行，也符合 17 号票"可丢弃、可重建"。但注意：WAL 下 ATTACH 跨库事务**不是**原子的（官方原话见上），`journal_size_limit` 也要逐库设置。所以索引和核心库之间不能依赖同一事务；要用来源版本标识核对新鲜度，而不是靠跨库提交。**没有矛盾**，前提是索引不被当作权威来源。
5. **代码检查点用自研内容寻址存储而非影子 Git**：OpenCode 的影子 Git 通过 `objects/info/alternates` **引用项目自己的 `.git/objects`**，还排除超过 2MB 的未跟踪文件，并按 `gc --prune=7.days` 清理。这正好违反 09 号票"独立于项目可写 Git 数据的恢复依据"，所以支持 durio 的假设。Claude Code 的 file-history（每个会话保留 100 个 checkpoint、默认 30 天、不跟踪 Bash 和外部修改）可以作为保留期和覆盖范围的对照。
6. **数据目录用 Application Support**：和 Apple 指引一致；Tauri 2 的 `app_data_dir()` 与 `app_local_data_dir()` 在 macOS 上**是同一目录** `~/Library/Application Support/<identifier>`，所以不能靠二者区分"同步／本机"数据。可丢弃的派生数据（索引、缓存）可以考虑放 Caches，或者用 `isExcludedFromBackupKey`／`tmutil addexclusion`（sticky，不需要 root）排除出 Time Machine；Apple 提醒这个属性在某些文件操作后会被重置。如果以后启用 App Sandbox，路径会移到 `~/Library/Containers/…`，需要迁移设计。
7. **迁移前用 `VACUUM INTO` 做快照**：一致性有官方保证（"consistent snapshot"）；要求目标文件不存在、空间约为库的大小，中断时输出可能损坏，所以要先写临时名，完成后校验并改名（推断）。注意两点：它会清除已删除内容，这对隐私删除有利；但快照本身会**保留**快照时刻之后用户才删除的数据，这和 11、15 号票"清除一致性、备份恢复不复活已删除或已撤权内容"直接相关，需要给快照设保留和清理规则。backup API 在其他连接写入时会重启，宿主作为唯一写入者，如果用同一连接做备份，就没有这个问题。
8. **非正常退出后跑 `quick_check`**：可行，Codex 就是这样做的（`quick_check(1)`、有时间预算、每个文件只查一次）。但要知道：quick_check 仍然是 O(N) 全库扫描，不检查索引和表的一致性，也不检查 UNIQUE 和外键；而且按官方说法，**进程崩溃本身不会损坏 WAL 库**，真正的风险来自 OS 崩溃、断电或硬件。所以"非正常退出"作为触发条件，覆盖的主要是后者；如果需要更强的保证，要另外安排 `integrity_check` 或 `foreign_key_check`。**没有矛盾**，只是收益边界要写清楚。
9. **记忆或全文检索如果用 FTS5 trigram**：1 到 2 字的中文查询在全文查询里匹配不到，LIKE 模式缺少足够的连续非通配字符时会退化为全表扫描。这会影响 18 号票的"全文索引"验收，需要单独决策（例如短词回退方案）。
10. **`tauri-plugin-sql` 不适合"只有 Rust 宿主写库"**：它的职责就是把 `load`／`select`／`execute` 作为 IPC 暴露给 webview。即使不授权 `execute`，默认也开放读取和任意路径的 `load`。建议宿主直接用 `rusqlite`（bundled 3.54.1，已含 FTS5，可以静态链接 sqlite-vec 而不开 `load_extension`）。sqlite-vec 仍是 0.x，最新的是 alpha，选型时要算进这个风险。

---

## 三、未核实或存疑项

- 不开 fullfsync 时，macOS 上 `synchronous=FULL` 相对 NORMAL 的实际耐久收益；SQLite 的 macOS VFS 是否默认用 `F_BARRIERFSYNC`（没读 `os_unix.c`）。
- APFS 上 rename 之后是否需要 fsync 父目录才能保证持久。
- FTS5 trigram 对 CJK 的官方表述（文档没有点名 CJK，上面的结论是推断）。
- Codex：rollout JSONL 的默认保留和清理期限；`sqlite_home` 的默认值；文档把 `history.jsonl` 称作 "session transcripts"，和源码 `sessions/YYYY/MM/DD/rollout-*.jsonl` 的关系没有在文档里核实。
- OpenCode：从 JSON 文件迁移到 SQLite 的版本与迁移实现；`xdg-basedir` 在 macOS 上的实际默认路径（没读它的源码）；文档站没读。
- Claude Code：CLI 具体版本号；是否有任何 SQLite 存储（文档没提）。
- App Sandbox 容器内 Application Support 的确切路径（缺当前第一方原文）。
- Spotlight `.noindex` 后缀（没有 Apple 第一方来源）。
- better-sqlite3 12.x 的默认 busy timeout 和内置 SQLite 编译选项。
- 研究问题都覆盖到了，没有条目整项"未研究"；但第 5 项里 sqlx、Tauri 其他 SQLite 方案没有展开。
