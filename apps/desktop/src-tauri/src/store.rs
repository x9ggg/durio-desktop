//! 核心库（票 19、ADR 0001）：只由宿主进程打开，WAL＋synchronous=FULL。
//! 票 43 建 Project／Workspace；票 44 加 Run 领域链与模型调用记录（见 [`runs`]）；
//! 票 45 加 shell ToolCall 及其与模型调用的来源关联（见 [`tools`]）；票 49 加当前 Workspace；
//! 票 54 加项目工具链登记（见 [`toolchain`]）；
//! 票 53 加 Change Batch 与写入前基线（见 [`batches`]）；票 69 加模型服务设置修订（见 [`model_settings`]）；
//! 票 55 在 ToolCall 上记下执行它的有效授权；
//! 票 51 加缓冲草稿、未保存门控决定与用户保存结果（见 [`buffers`]）；
//! 票 62 加 Change Batch 的结果与改动接受（见 [`review`]）；
//! 票 56 加命令受理回执与 Gateway 事件流（见 [`events`]）；票 57 加越界审批与 Workspace 权限规则（见 [`approvals`]）；
//! 票 58 加 Run 的暂停与控制请求（见 [`pauses`]）；
//! 票 60 加同一 Task 的多个 Turn 与每个 Turn 的上下文记录（见 [`turns`]）；
//! 票 64 加用户在工作台运行的终端会话与进程实例（见 [`terminals`]）；票 65 让终端会话可以是开发服务器。

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use durio_platform::DirectoryIdentity;
use durio_protocol::app::{
    CoreStoreCorruption, MigrationProgress, StoreCorruptionSource, StoreStartup, Workspace,
};

use crate::data_area::AppDataArea;
use crate::storage_gate::{
    RevocationQuarantine, StorageErrorKind, StorageFullGate, classify_sqlite_error,
    read_sqlite_disk_full, sqlite_system_errno,
};
use crate::workspace_files::RegisteredRoot;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

mod approvals;
mod batches;
mod blobs;
mod buffers;
mod checkpoints;
mod cleanup;
mod clone;
mod erasure;
mod events;
mod export;
mod file_ops;
mod followups;
mod fts;
mod git_effects;
mod git_panel;
mod instructions;
mod model_settings;
mod pauses;
mod prices;
mod process_release;
mod project_erasure;
mod projects;
mod queue;
mod recovery;
mod replace;
mod restore;
mod review;
mod runs;
mod startup;
mod terminals;
mod tool_steps;
mod toolchain;
mod tools;
mod turns;
mod verification;
pub use approvals::{ApprovalEnd, ApprovalTarget, Decided, NewApproval, SavedRule};
pub use batches::{BaselineEntry, BaselineObject};
pub(crate) use blobs::blob_reference_columns_on;
#[cfg(test)]
pub use buffers::SaveRow;
pub use buffers::{Occasion, SaveKind, StoredDraft};
pub use checkpoints::RetentionCandidate;
pub use cleanup::{CLEARED_INPUT, Cleaning};
pub use clone::{NewCloneOperation, StoredCloneOperation};
#[cfg(test)]
pub use erasure::ERASED_EVIDENCE;
pub use erasure::{ERASED_INPUT, Erasing};
#[cfg(test)]
pub use events::RunEvents;
pub use events::{CommandReceipt, EventRecord, Receipted};
pub use export::{ENTITIES, Entity, ExportRow, TraceSnapshot};
pub use followups::{FollowUpStoreError, NewFollowUp};
#[cfg(test)]
pub use fts::search_history_at;
pub(crate) use fts::search_history_observed;
pub(crate) use git_effects::RecordedGitEffect;
pub(crate) use git_panel::StoredGitPanel;
pub use instructions::StoredGlobalInstructions;
pub(crate) use instructions::global_instructions_on;
pub use model_settings::ServiceUnchanged;
pub(crate) use model_settings::{latest as model_settings_on, service_state};
pub use pauses::PauseEnd;
pub use project_erasure::{EraseProjectStored, ProjectErasing};
pub use projects::{
    AddWorkspaceStored, ArchiveStored, OpenedWorkspace, ProjectRecord, RegisteredWorkspace,
    RelocateCommitStored, RelocatePreviewStored, RelocateTarget, RemoveWorkspaceStored,
    RunTargetLookup, StoredProjectWorkspace,
};
pub use queue::{ClaimedQueueItem, NewQueuedRun};
#[cfg(test)]
pub use recovery::{COLLECTION_CHECKING, IDENTITY_UNKNOWN, OUTCOME_UNKNOWN, RUN_INTERRUPTED};
pub use recovery::{
    Holder, LeftBatch, LeftDetachedJob, LeftProcess, Leftovers, StartupClaimant, StartupWriteClaim,
};
pub use replace::{
    BeginUndoOutcome, NewReplaceEntry, NewReplaceOperation, ReplaceRetentionCandidate,
    StoredReplaceEntry, UndoAttemptItem, UndoItemOutcome,
};
pub use restore::{NewRestoreItem, RestoredWrite};
pub(crate) use review::BatchWriters;
pub(crate) use review::RecordedAcceptance;
pub use review::{ReviewBatch, WrittenSave};
pub use runs::{AcceptError, AttemptEnd, AttemptIds, BeginError, NewRun, RunScope};
pub(crate) use startup::{run_quick_check, run_quick_check_on};
pub use terminals::{
    NewInstance, NewJob, NewSession, StoredBackgroundJob, TaskJobRecord, TerminalEnd,
    TerminalRecord,
};
pub(crate) use terminals::{strip_detached_runtime_fields_on_conn, workspace_label};
pub use tool_steps::NewToolStep;
pub use tools::{NewToolCall, RegisterError, ResultRequest, ToolCallBlobs, ToolCallEnd, ToolEnd};
pub use turns::{ContextOutcome, ContextRecord, Continuation, PriorTurnRecord, TurnInput};
pub use verification::{NewCheck, turn_label};

/// 按顺序执行的 schema 迁移；`PRAGMA user_version` 记录已执行到第几条。启动时的执行方式见 [`startup`]。
pub(crate) const MIGRATIONS: &[&str] = &["
    CREATE TABLE project (
        id TEXT PRIMARY KEY,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE workspace (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        root_path TEXT NOT NULL UNIQUE,
        registered_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 44：一次已接受输入的领域链（票 03）与经中继的模型调用记录（票 11）。
    CREATE TABLE session (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE task (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        session_id TEXT NOT NULL REFERENCES session(id),
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE turn (
        id TEXT PRIMARY KEY,
        session_id TEXT NOT NULL REFERENCES session(id),
        input TEXT NOT NULL,
        accepted_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE agent_instance (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        agent_provider TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE run (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        turn_id TEXT NOT NULL REFERENCES turn(id),
        agent_instance_id TEXT NOT NULL REFERENCES agent_instance(id),
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        workspace_root TEXT NOT NULL,
        agent_provider TEXT NOT NULL,
        sdk_package TEXT NOT NULL,
        sdk_version TEXT NOT NULL,
        adapter_version TEXT NOT NULL,
        model_service TEXT NOT NULL,
        model_id TEXT NOT NULL,
        protocol TEXT NOT NULL,
        upstream_base_url TEXT NOT NULL,
        relay_endpoint TEXT NOT NULL,
        status TEXT NOT NULL CHECK (status IN ('accepted', 'running', 'completed', 'failed', 'aborted')),
        failure_stage TEXT CHECK (failure_stage IN ('dispatch', 'gateway', 'adapter', 'model')),
        status_detail TEXT,
        output TEXT,
        trace_gap TEXT,
        accepted_at INTEGER NOT NULL,
        ended_at INTEGER,
        CHECK ((status = 'failed') = (failure_stage IS NOT NULL)),
        CHECK ((status IN ('failed', 'aborted')) = (status_detail IS NOT NULL)),
        CHECK ((status IN ('completed', 'failed', 'aborted')) = (ended_at IS NOT NULL))
    ) STRICT;
    CREATE TABLE blob (
        id TEXT PRIMARY KEY,
        byte_len INTEGER NOT NULL,
        media_type TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE model_request (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        purpose TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        UNIQUE (run_id, seq)
    ) STRICT;
    CREATE TABLE attempt (
        id TEXT PRIMARY KEY,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        attempt_no INTEGER NOT NULL,
        method TEXT NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('inFlight', 'completed', 'httpError', 'streamInterrupted', 'upstreamUnreachable')),
        request_blob TEXT NOT NULL REFERENCES blob(id),
        response_blob TEXT REFERENCES blob(id),
        recorded_at INTEGER NOT NULL,
        sent_at INTEGER,
        http_status INTEGER,
        ended_at INTEGER,
        usage_raw TEXT,
        usage_source TEXT,
        input_tokens INTEGER,
        cached_input_tokens INTEGER,
        output_tokens INTEGER,
        reasoning_tokens INTEGER,
        total_tokens INTEGER,
        error TEXT,
        UNIQUE (model_request_id, attempt_no)
    ) STRICT;
", "
    -- 票 44：上游以 failed／incomplete 终止的 Attempt 不记为完成；usage 原值、来源与各字段成对出现。
    -- SQLite 不能修改 CHECK，按官方步骤重建表并保留已有记录（attempt 不被其他表引用）。
    CREATE TABLE attempt_v3 (
        id TEXT PRIMARY KEY,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        attempt_no INTEGER NOT NULL,
        method TEXT NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('inFlight', 'completed', 'upstreamFailed', 'httpError', 'streamInterrupted', 'upstreamUnreachable')),
        request_blob TEXT NOT NULL REFERENCES blob(id),
        response_blob TEXT REFERENCES blob(id),
        recorded_at INTEGER NOT NULL,
        sent_at INTEGER,
        http_status INTEGER,
        ended_at INTEGER,
        usage_raw TEXT,
        usage_source TEXT,
        input_tokens INTEGER,
        cached_input_tokens INTEGER,
        output_tokens INTEGER,
        reasoning_tokens INTEGER,
        total_tokens INTEGER,
        error TEXT,
        UNIQUE (model_request_id, attempt_no),
        CHECK ((usage_raw IS NULL) = (usage_source IS NULL)),
        CHECK (usage_raw IS NOT NULL OR coalesce(input_tokens, cached_input_tokens, output_tokens,
            reasoning_tokens, total_tokens) IS NULL)
    ) STRICT;
    INSERT INTO attempt_v3 SELECT * FROM attempt;
    DROP TABLE attempt;
    ALTER TABLE attempt_v3 RENAME TO attempt;
", "
    -- 票 44 评审 R3：最终报告之外的累计 usage 快照另存，不与最终值相加；已有行的 usage 列仍是最终报告。
    ALTER TABLE attempt ADD COLUMN snapshot_raw TEXT;
    ALTER TABLE attempt ADD COLUMN snapshot_source TEXT
        CHECK ((snapshot_raw IS NULL) = (snapshot_source IS NULL));
    ALTER TABLE attempt ADD COLUMN snapshot_input_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_input_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_cached_input_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_cached_input_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_output_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_output_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_reasoning_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_reasoning_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_total_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_total_tokens IS NULL);
", "
    -- 票 45：shell ToolCall（Host Tool Execution）。来源关联都按模型协议里的工具调用标识（call_id）：
    -- 中继在保存响应时登记该响应提出的调用（tool_call_proposal）；ToolCall 只能由已登记的提议产生；
    -- 首个携带其结果的模型请求记为 result_request_id。已结束的命令必有完整输出 Blob。
    CREATE TABLE tool_call_proposal (
        run_id TEXT NOT NULL REFERENCES run(id),
        model_call_id TEXT NOT NULL,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        PRIMARY KEY (run_id, model_call_id)
    ) STRICT;
    CREATE TABLE tool_call (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        provider_call_id TEXT NOT NULL,
        model_call_id TEXT NOT NULL,
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        workspace_root TEXT NOT NULL,
        executor TEXT NOT NULL,
        supervisor_pid INTEGER,
        proposed_by TEXT NOT NULL REFERENCES model_request(id),
        result_request_id TEXT REFERENCES model_request(id),
        state TEXT NOT NULL CHECK (state IN ('running', 'exited', 'cancelled', 'notStarted', 'unknown')),
        exit_code INTEGER,
        detail TEXT,
        output_blob TEXT REFERENCES blob(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        UNIQUE (run_id, seq),
        UNIQUE (run_id, provider_call_id),
        UNIQUE (run_id, model_call_id),
        FOREIGN KEY (run_id, model_call_id) REFERENCES tool_call_proposal(run_id, model_call_id),
        CHECK ((state = 'exited') = (exit_code IS NOT NULL)),
        CHECK ((state IN ('notStarted', 'unknown')) = (detail IS NOT NULL)),
        CHECK ((state = 'running') = (ended_at IS NULL)),
        CHECK ((state IN ('exited', 'cancelled')) = (output_blob IS NOT NULL))
    ) STRICT;
", "
    -- 票 45：被信号终止的命令另存信号值（exit_code 按 128＋信号值记录）。
    ALTER TABLE tool_call ADD COLUMN signal INTEGER CHECK (signal IS NULL OR state = 'exited');
", "
    -- 票 45 评审 R2：Provider 的停止请求与命令的实际结局分开记录。不再有 cancelled 状态；stop_requested
    -- 只表示请求过停止，退出码／信号仍按实际记录。旧的 cancelled 行当时没有保存退出事实：改记 unknown
    -- 并保留其输出与「请求过停止」，不补造退出码。CHECK 不能修改，只能重建表：没有其他表引用 tool_call，
    -- 原表也没有另建索引，所以直接建新表、复制、删旧表、改名。
    CREATE TABLE tool_call_v7 (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        provider_call_id TEXT NOT NULL,
        model_call_id TEXT NOT NULL,
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        workspace_root TEXT NOT NULL,
        executor TEXT NOT NULL,
        supervisor_pid INTEGER,
        proposed_by TEXT NOT NULL REFERENCES model_request(id),
        result_request_id TEXT REFERENCES model_request(id),
        state TEXT NOT NULL CHECK (state IN ('running', 'exited', 'notStarted', 'unknown')),
        exit_code INTEGER,
        detail TEXT,
        output_blob TEXT REFERENCES blob(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        signal INTEGER CHECK (signal IS NULL OR state = 'exited'),
        stop_requested INTEGER NOT NULL DEFAULT 0 CHECK (stop_requested IN (0, 1)),
        UNIQUE (run_id, seq),
        UNIQUE (run_id, provider_call_id),
        UNIQUE (run_id, model_call_id),
        FOREIGN KEY (run_id, model_call_id) REFERENCES tool_call_proposal(run_id, model_call_id),
        CHECK ((state = 'exited') = (exit_code IS NOT NULL)),
        CHECK ((state IN ('notStarted', 'unknown')) = (detail IS NOT NULL)),
        CHECK ((state = 'running') = (ended_at IS NULL)),
        CHECK (state <> 'exited' OR output_blob IS NOT NULL),
        CHECK (state IN ('exited', 'unknown') OR output_blob IS NULL)
    ) STRICT;
    INSERT INTO tool_call_v7 (id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
        executor, supervisor_pid, proposed_by, result_request_id, state, exit_code, detail, output_blob,
        requested_at, ended_at, signal, stop_requested)
    SELECT id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
        executor, supervisor_pid, proposed_by, result_request_id,
        CASE state WHEN 'cancelled' THEN 'unknown' ELSE state END, exit_code,
        CASE state WHEN 'cancelled'
            THEN '迁移前的记录：Provider 请求停止后命令已结束，退出码与信号当时未保存'
            ELSE detail END,
        output_blob, requested_at, ended_at, signal, state = 'cancelled'
    FROM tool_call;
    DROP TABLE tool_call;
    ALTER TABLE tool_call_v7 RENAME TO tool_call;
", "
    -- 票 49：工作台当前打开的 Workspace，至多一行；打开文件夹时与登记在同一事务里写入。
    -- 旧库没有「打开」的事实，升级后为空，不按登记时间猜造。
    CREATE TABLE current_workspace (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        opened_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 49 复审 F1：只比较路径字符串分不清「同一个目录」与「原路径上新建的另一个目录」（票 22、票 03）。
    -- 登记时另存目录对象的身份（平台接缝：inode 与创建时间）；同一路径可以先后登记不同目录，
    -- 所以去掉 root_path 的 UNIQUE，改为同一路径上的同一目录只登记一次。
    -- 旧记录当时没有保存身份，保留为 NULL（未知），不按升级时路径上的目录补造。
    -- workspace 被 task、run、current_workspace 引用，而迁移在开启外键的事务里执行：先延迟外键检查，
    -- 复制原表（保留 rowid，即登记顺序）、删除、按新结构重建并写回；提交时核对全部引用仍然成立。
    PRAGMA defer_foreign_keys = ON;
    CREATE TABLE workspace_v8 AS
        SELECT rowid AS old_rowid, id, project_id, root_path, registered_at FROM workspace;
    DROP TABLE workspace;
    CREATE TABLE workspace (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        root_path TEXT NOT NULL,
        registered_at INTEGER NOT NULL,
        root_inode INTEGER,
        root_born_ns INTEGER,
        CHECK ((root_inode IS NULL) = (root_born_ns IS NULL)),
        UNIQUE (root_path, root_inode, root_born_ns)
    ) STRICT;
    INSERT INTO workspace (rowid, id, project_id, root_path, registered_at)
        SELECT old_rowid, id, project_id, root_path, registered_at FROM workspace_v8;
    DROP TABLE workspace_v8;
", "
    -- 票 49 复审 R1／R2：迁移 9 的目录身份（对象编号＋创建时间）不含卷，同一挂载路径上换成另一个卷
    -- 会被认成同一个目录；创建时间又会被只改时间的操作（touch -t）回拨，同一个目录被认成另一个。
    -- 改为卷 UUID（16 字节）＋卷内对象编号，只在对象编号可靠的卷上记录（平台接缝）。
    -- 迁移 9 的两列保留原值，作为当时记下的事实，不再用于匹配：它们没有卷，无法确认，这些记录与更早的
    -- 记录一样为「无法确认」；不按升级时路径上的目录补造卷。只加列，不重建表：行、rowid（登记顺序）
    -- 与 task、run、current_workspace 的引用都不动。
    ALTER TABLE workspace ADD COLUMN root_volume BLOB
        CHECK (root_volume IS NULL OR length(root_volume) = 16);
    ALTER TABLE workspace ADD COLUMN root_object INTEGER
        CHECK ((root_object IS NULL) = (root_volume IS NULL));
    CREATE UNIQUE INDEX workspace_root_object ON workspace (root_path, root_volume, root_object);
", "
    -- 票 54：用户确认登记的项目工具链（票 21、票 25），每种工具至多一个；确认时整体替换。保存命令路径、
    -- 实际文件与其身份（卷 UUID＋卷内对象编号、大小、修改时间），以及只读执行所需的目录与其身份。
    -- 没有「核对通过」之类的列：可用与否每次读取时按文件系统现状核对，旧结果不保存。
    -- 旧库没有登记的事实，升级后为空，不按升级时的 PATH 猜造。
    CREATE TABLE toolchain_tool (
        kind TEXT PRIMARY KEY CHECK (kind IN ('node', 'npm', 'pnpm')),
        command_path TEXT NOT NULL,
        real_path TEXT NOT NULL,
        source TEXT NOT NULL,
        file_volume BLOB NOT NULL CHECK (length(file_volume) = 16),
        file_object INTEGER NOT NULL,
        file_size INTEGER NOT NULL,
        file_modified_ns INTEGER NOT NULL,
        registered_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE toolchain_resource (
        kind TEXT NOT NULL REFERENCES toolchain_tool(kind) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        path TEXT NOT NULL,
        dir_volume BLOB NOT NULL CHECK (length(dir_volume) = 16),
        dir_object INTEGER NOT NULL,
        PRIMARY KEY (kind, position)
    ) STRICT;
", "
    -- 票 53：写入前基线与 Change Batch（票 09、票 19 Q3／Q10）。Run 取得 Workspace 写入归属后、首次受管写入前
    -- 登记批次（capturing），捕获完成后写入基线并改为 open（基线完整）或 blocked（不完整，不开始写入）；
    -- 写入者收束时改为 released。基线是代码检查点：文件版本集合，内容按 SHA-256 引用 Blob 库，这里记路径、
    -- 类型、权限位、修改时间与链接目标；保护范围的排除项与缺口一并记录。不使用影子 Git。
    -- 旧库没有任何批次或检查点的事实，升级后为空，不为已有 Run 补造基线。
    CREATE TABLE code_checkpoint (
        id TEXT PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        root_path TEXT NOT NULL,
        captured_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE checkpoint_entry (
        checkpoint_id TEXT NOT NULL REFERENCES code_checkpoint(id),
        path TEXT NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('file', 'directory', 'symlink')),
        mode INTEGER NOT NULL,
        modified_ns INTEGER NOT NULL,
        content_blob TEXT REFERENCES blob(id),
        byte_len INTEGER,
        link_target TEXT,
        PRIMARY KEY (checkpoint_id, path),
        CHECK ((kind = 'file') = (content_blob IS NOT NULL)),
        CHECK ((kind = 'file') = (byte_len IS NOT NULL)),
        CHECK ((kind = 'symlink') = (link_target IS NOT NULL))
    ) STRICT;
    CREATE TABLE checkpoint_exclusion (
        checkpoint_id TEXT NOT NULL REFERENCES code_checkpoint(id),
        path TEXT NOT NULL,
        rule TEXT NOT NULL CHECK (rule IN ('gitMetadata', 'dependencies')),
        PRIMARY KEY (checkpoint_id, path)
    ) STRICT;
    CREATE TABLE checkpoint_gap (
        checkpoint_id TEXT NOT NULL REFERENCES code_checkpoint(id),
        path TEXT NOT NULL,
        reason TEXT NOT NULL,
        PRIMARY KEY (checkpoint_id, path)
    ) STRICT;
    CREATE TABLE change_batch (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        state TEXT NOT NULL CHECK (state IN ('capturing', 'open', 'blocked', 'released')),
        baseline_id TEXT UNIQUE REFERENCES code_checkpoint(id),
        opened_at INTEGER NOT NULL,
        ended_at INTEGER,
        UNIQUE (run_id, seq),
        CHECK ((state IN ('capturing', 'open')) = (ended_at IS NULL)),
        CHECK (state <> 'capturing' OR baseline_id IS NULL),
        CHECK (state NOT IN ('open', 'blocked') OR baseline_id IS NOT NULL)
    ) STRICT;
", "
    -- 票 69：单路径模型服务的非秘密设置（票 15）。每次保存追加一个修订，最新修订即当前设置，旧修订不改写。
    -- 凭证只以命名引用（登录钥匙串 generic password 的账户名）出现，明文不入核心库。
    -- Run 另记受理时实际使用的凭证来源描述；早于本迁移的 Run 没有这项事实，保持 NULL（缺失），
    -- 不按升级时的设置补造。
    CREATE TABLE model_settings (
        revision INTEGER PRIMARY KEY AUTOINCREMENT,
        label TEXT NOT NULL,
        base_url TEXT NOT NULL,
        model_id TEXT NOT NULL,
        credential_name TEXT NOT NULL,
        saved_at INTEGER NOT NULL
    ) STRICT;
    ALTER TABLE run ADD COLUMN credential_source TEXT;
", "
    -- 票 55：宿主为每条命令下发的有效授权（Seatbelt profile 的依据，票 25）以 JSON 记在 ToolCall 上，与执行
    -- 监督器进程一同写入，作为该命令的执行身份；命令没有交给监督器时为空。旧库已有的 ToolCall 没有这项事实，
    -- 升级后为空，不按此刻的授权补造。
    ALTER TABLE tool_call ADD COLUMN execution_grant TEXT;
", "
    -- 票 51：未保存缓冲的草稿、未保存门控的决定与用户保存的实际结果（票 22「退出与崩溃」「双向同步」、
    -- 票 09、票 19）。草稿在应用数据区（不在 Workspace），每个 Workspace 的每个真实路径至多一份，随编辑替换；
    -- 内容另存 SHA-256，恢复时核对，不符即为损坏、不恢复。依据版本是缓冲打开时的磁盘版本，恢复时与此刻的
    -- 磁盘比较，不自动写盘。门控决定与保存结果分开：决定只说明用户选了什么（宿主写入的门控在用户选择前
    -- choice 为空）；保存先登记意图（outcome 为空）再记录实际结果，结果没能记下时保持为空（未知），
    -- 不把决定或意图当作已落盘。旧库没有这些事实，升级后为空。
    CREATE TABLE buffer_draft (
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        target TEXT NOT NULL,
        path TEXT NOT NULL,
        base_sha256 TEXT NOT NULL,
        base_size INTEGER NOT NULL,
        encoding TEXT NOT NULL,
        eol TEXT NOT NULL,
        content TEXT NOT NULL,
        content_sha256 TEXT NOT NULL,
        saved_at INTEGER NOT NULL,
        PRIMARY KEY (workspace_id, target)
    ) STRICT;
    CREATE TABLE buffer_decision (
        id TEXT PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        occasion TEXT NOT NULL CHECK (occasion IN ('sendTask', 'hostWrite')),
        run_id TEXT REFERENCES run(id),
        files TEXT NOT NULL,
        choice TEXT CHECK (choice IN
            ('save', 'saveAs', 'diskOnly', 'discard', 'writeFirst', 'cancel', 'withdrawn')),
        asked_at INTEGER NOT NULL,
        decided_at INTEGER,
        CHECK ((choice IS NULL) = (decided_at IS NULL))
    ) STRICT;
    CREATE TABLE file_save (
        id INTEGER PRIMARY KEY,
        kind TEXT NOT NULL CHECK (kind IN ('save', 'saveAs')),
        path TEXT NOT NULL,
        base_sha256 TEXT,
        decision_id TEXT REFERENCES buffer_decision(id),
        requested_at INTEGER NOT NULL,
        outcome TEXT,
        written_sha256 TEXT,
        ended_at INTEGER,
        CHECK ((kind = 'save') = (base_sha256 IS NOT NULL)),
        CHECK ((outcome IS NULL) = (ended_at IS NULL)),
        CHECK (written_sha256 IS NULL OR outcome IS NOT NULL)
    ) STRICT;
", "
    -- 票 52：用户在文件树中的文件操作（新建文件／文件夹、重命名、移到废纸篓；票 22「用户文件操作」）。
    -- 用户动作，不属于 Agent 改动批次。先登记意图（outcome 为空）再记录实际结果；结果没能记下时保持为空
    -- （未知），不把意图当作已完成。操作与结果按协议的 JSON 原样保存。旧库没有这项事实，升级后为空。
    CREATE TABLE file_operation (
        id INTEGER PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        operation TEXT NOT NULL,
        requested_at INTEGER NOT NULL,
        outcome TEXT,
        ended_at INTEGER,
        CHECK ((outcome IS NULL) = (ended_at IS NULL))
    ) STRICT;
", "
    -- 票 62：Change Batch 的结果与改动接受（票 09、票 20、票 22）。写入者收束（最后一个在途命令有结局）之后、
    -- 释放写入归属之前，按与基线相同的保护范围再捕获一次 Workspace，作为批次的结果检查点；基线与结果比较即
    -- 批次的创建、修改、删除与重命名。每个批次至多一个结果。改动接受是对某个已落盘版本（ObjectVersion 的 JSON）
    -- 的审阅决定，只追加不改写：内容之后变了，旧接受保留为历史，但不作用于新内容。旧库没有这些事实，升级后为空，
    -- 不为已有批次补造结果或接受。
    CREATE TABLE change_batch_result (
        batch_id TEXT PRIMARY KEY REFERENCES change_batch(id),
        checkpoint_id TEXT NOT NULL UNIQUE REFERENCES code_checkpoint(id)
    ) STRICT;
    CREATE TABLE change_acceptance (
        id INTEGER PRIMARY KEY,
        batch_id TEXT NOT NULL REFERENCES change_batch(id),
        path TEXT NOT NULL,
        version TEXT NOT NULL,
        scope TEXT NOT NULL CHECK (scope IN ('file', 'batch')),
        accepted_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 56：命令受理与 Gateway 事件流（票 07「Accepted、幂等、流与错误语义」、票 19 Q9）。客户端提交的
    -- 幂等键按作用范围唯一，与它受理的操作在同一事务里写入；内容只存摘要（已脱敏内容的 SHA-256），同键同内容
    -- 返回原操作，同键异内容是冲突。Gateway 的每个 Run 一条事件流，按 (run_id, seq) 唯一，只存类型与摘要
    -- （事实本身在各自的表里）；等不到的序号写显式缺口，不按快照补造。旧库没有这些记录，升级后为空。
    CREATE TABLE command_receipt (
        scope TEXT NOT NULL,
        idempotency_key TEXT NOT NULL,
        content_sha256 TEXT NOT NULL,
        operation_id TEXT NOT NULL,
        accepted_at INTEGER NOT NULL,
        PRIMARY KEY (scope, idempotency_key)
    ) STRICT;
    CREATE TABLE run_event (
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL CHECK (seq > 0),
        kind TEXT NOT NULL,
        digest TEXT NOT NULL,
        received_at INTEGER NOT NULL,
        PRIMARY KEY (run_id, seq)
    ) STRICT;
    CREATE TABLE run_event_gap (
        run_id TEXT NOT NULL REFERENCES run(id),
        from_seq INTEGER NOT NULL CHECK (from_seq > 0),
        to_seq INTEGER NOT NULL CHECK (to_seq >= from_seq),
        detail TEXT NOT NULL,
        recorded_at INTEGER NOT NULL,
        PRIMARY KEY (run_id, from_seq)
    ) STRICT;
", "
    -- 票 57：越界审批与 Workspace 权限规则（票 08「执行授权与生命周期」、票 20「过时审批」）。审批绑定一个已登记的
    -- ToolCall：超出有效授权的实际资源（JSON：声明的路径、实际路径、动作与对象身份）、模型给出的用途（已脱敏，
    -- 不构成授权）、请求时该 Workspace 的规则集版本与期限。状态只从 pending 转出一次（批准、拒绝、超时或过时），
    -- 之后的答复不改写它。规则只在用户批准时显式选择保存，每次保存使该 Workspace 的规则集版本加一；之后的 Run
    -- 按实际资源重验后才复用。ToolCall 另记授权中默认范围之外的部分及其来源（JSON）。旧库没有这些事实，升级后
    -- 为空，不补造审批、规则或来源。
    CREATE TABLE approval (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        tool_call_id TEXT NOT NULL UNIQUE REFERENCES tool_call(id),
        resources TEXT NOT NULL,
        purpose TEXT NOT NULL,
        rule_version INTEGER NOT NULL CHECK (rule_version >= 0),
        requested_at INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('pending', 'approved', 'denied', 'expired', 'stale')),
        saved_as_rule INTEGER NOT NULL DEFAULT 0 CHECK (saved_as_rule IN (0, 1)),
        detail TEXT,
        ended_at INTEGER,
        CHECK ((state = 'pending') = (ended_at IS NULL)),
        CHECK (saved_as_rule = 0 OR state = 'approved'),
        CHECK ((state = 'stale') = (detail IS NOT NULL))
    ) STRICT;
    CREATE TABLE workspace_rule_set (
        workspace_id TEXT PRIMARY KEY REFERENCES workspace(id),
        version INTEGER NOT NULL CHECK (version > 0)
    ) STRICT;
    CREATE TABLE workspace_rule (
        id INTEGER PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        path TEXT NOT NULL,
        action TEXT NOT NULL CHECK (action IN ('read', 'write')),
        purpose TEXT NOT NULL,
        approval_id TEXT NOT NULL REFERENCES approval(id),
        saved_at INTEGER NOT NULL
    ) STRICT;
    ALTER TABLE tool_call ADD COLUMN access_sources TEXT;
", "
    -- 票 58：暂停与明确继续（票 10「暂停、停止与控制范围」「继续、重连、重建和重试」）。暂停记受理时间、到达可继续
    -- 边界的时间与结束方式（用户继续、Run 结束、宿主重启）；每个 Run 同时至多一个未结束的暂停。暂停经幂等键受理
    -- （command_receipt，作用范围 pauseRun），与回执同一事务写入。每次暂停／继续请求及其结果（JSON）另记一行，
    -- 重复、迟到与未生效的请求也记下。旧库没有这些事实，升级后为空，不为已有 Run 补造暂停。
    CREATE TABLE run_pause (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        requested_at INTEGER NOT NULL,
        paused_at INTEGER,
        ended_at INTEGER,
        end_kind TEXT CHECK (end_kind IN ('resumed', 'runEnded', 'hostRestarted')),
        CHECK ((ended_at IS NULL) = (end_kind IS NULL))
    ) STRICT;
    CREATE UNIQUE INDEX run_pause_open ON run_pause (run_id) WHERE ended_at IS NULL;
    CREATE TABLE run_control (
        id INTEGER PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        kind TEXT NOT NULL CHECK (kind IN ('pause', 'resume')),
        pause_id TEXT REFERENCES run_pause(id),
        requested_at INTEGER NOT NULL,
        outcome TEXT NOT NULL
    ) STRICT;
", "
    -- 票 60：同一 Task 的多个 Turn 与每个 Turn 的上下文（票 03、票 11「附件与外部引用」、票 22「说明文件」）。
    -- turn.prompt_blob 是该 Turn 实际交给 Provider 的用户消息（用户输入及其附件快照），后续 Turn 据此重建历史；
    -- 旧库的 Turn 交出的就是输入本身，升级后为空，不补造。turn_context 逐项记下 Run 开始时加载的说明文件、
    -- 读取的项目清单、得出的项目事实与用户加入的附件：来源路径（选区另记行范围）、读取时的磁盘版本，以及交给
    -- 模型的内容快照（Blob）或没有交出的原因（未加载、不存在、读取失败）。快照之后不随文件变化改写。
    -- buffer_decision.turn_id 把发送前未保存门控的决定（票 51，受理前登记）绑定到它放行的 Turn，只绑定一次；
    -- 旧决定没有可证明的 Turn，升级后为空。
    ALTER TABLE turn ADD COLUMN prompt_blob TEXT REFERENCES blob(id);
    ALTER TABLE buffer_decision ADD COLUMN turn_id TEXT REFERENCES turn(id);
    CREATE TABLE turn_context (
        turn_id TEXT NOT NULL REFERENCES turn(id),
        ordinal INTEGER NOT NULL CHECK (ordinal > 0),
        role TEXT NOT NULL CHECK (role IN ('instructionFile', 'projectManifest', 'projectFacts', 'attachment')),
        path TEXT,
        start_line INTEGER,
        end_line INTEGER,
        sha256 TEXT,
        size INTEGER,
        state TEXT NOT NULL CHECK (state IN ('sent', 'read', 'notLoaded', 'absent', 'missing')),
        snapshot_blob TEXT REFERENCES blob(id),
        truncated INTEGER,
        detail TEXT,
        PRIMARY KEY (turn_id, ordinal),
        CHECK ((state = 'sent') = (snapshot_blob IS NOT NULL)),
        CHECK ((state = 'sent') = (truncated IS NOT NULL)),
        CHECK ((state IN ('notLoaded', 'missing')) = (detail IS NOT NULL)),
        CHECK ((sha256 IS NULL) = (size IS NULL)),
        CHECK ((start_line IS NULL) = (end_line IS NULL))
    ) STRICT;
", "
    -- 票 59：停止请求、撤销授权与进程收束（票 10「暂停、停止与控制范围」、票 08）。Run 另记用户的停止请求（时刻与
    -- 原因），与它的结局分开。ToolCall 另记宿主为何要求停止它（与 Provider 的停止请求、实际结局都分开）、命令
    -- 进程组的组长，以及该组的收束结果（JSON：已收束／未确认）；未确认时依赖它的资源保持占用。批准可被撤销
    -- （撤销时刻），撤销后不再授权任何命令；规则可被删除（删除时刻，记录保留），删除使规则集版本加一。
    -- 旧库没有这些事实，升级后为空，不补造停止请求、收束结果或撤销。
    -- 停止请求与它结束的暂停同一事务写入：暂停的结束方式加 stopped（票 58 的表按原样重建、记录原样搬过去；
    -- 控制记录一并重建，使它引用新表）。
    ALTER TABLE run ADD COLUMN stop_requested_at INTEGER;
    CREATE TABLE run_pause_59 (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        requested_at INTEGER NOT NULL,
        paused_at INTEGER,
        ended_at INTEGER,
        end_kind TEXT CHECK (end_kind IN ('resumed', 'runEnded', 'hostRestarted', 'stopped')),
        CHECK ((ended_at IS NULL) = (end_kind IS NULL))
    ) STRICT;
    INSERT INTO run_pause_59 SELECT id, run_id, requested_at, paused_at, ended_at, end_kind FROM run_pause;
    CREATE TABLE run_control_59 (
        id INTEGER PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        kind TEXT NOT NULL CHECK (kind IN ('pause', 'resume')),
        pause_id TEXT REFERENCES run_pause_59(id),
        requested_at INTEGER NOT NULL,
        outcome TEXT NOT NULL
    ) STRICT;
    INSERT INTO run_control_59 SELECT id, run_id, kind, pause_id, requested_at, outcome FROM run_control;
    DROP TABLE run_control;
    DROP TABLE run_pause;
    ALTER TABLE run_pause_59 RENAME TO run_pause;
    ALTER TABLE run_control_59 RENAME TO run_control;
    CREATE UNIQUE INDEX run_pause_open ON run_pause (run_id) WHERE ended_at IS NULL;
    ALTER TABLE run ADD COLUMN stop_reason TEXT;
    ALTER TABLE tool_call ADD COLUMN host_stop TEXT;
    ALTER TABLE tool_call ADD COLUMN process_leader INTEGER;
    ALTER TABLE tool_call ADD COLUMN collection TEXT;
    ALTER TABLE approval ADD COLUMN revoked_at INTEGER;
    ALTER TABLE workspace_rule ADD COLUMN removed_at INTEGER;
", "
    -- 票 63：按检查点拒绝与恢复改动（票 09「恢复、冲突与跨批次行为」、票 19）。一次恢复针对一个批次的选定改动，
    -- 恢复前依据是批次结果检查点（只在磁盘仍是结果版本时才写入，内容已在 Blob 库）。两段式：先在一个事务里记下
    -- 恢复与每一项的目标版本、恢复前此刻的对象（JSON），再逐项写入并记下实际结局；进程中断时没有结局的项保持
    -- NULL（效果未知），不补造。恢复只追加记录，不删改批次、检查点或改动接受。旧库没有恢复，升级后为空。
    CREATE TABLE checkpoint_restore (
        id TEXT PRIMARY KEY,
        batch_id TEXT NOT NULL REFERENCES change_batch(id),
        scope TEXT NOT NULL CHECK (scope IN ('file', 'batch')),
        on_conflict TEXT NOT NULL CHECK (on_conflict IN ('holdBatch', 'cleanOnly')),
        basis_checkpoint TEXT NOT NULL REFERENCES code_checkpoint(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER
    ) STRICT;
    CREATE TABLE restore_item (
        restore_id TEXT NOT NULL REFERENCES checkpoint_restore(id),
        seq INTEGER NOT NULL,
        path TEXT NOT NULL,
        change TEXT NOT NULL,
        target TEXT NOT NULL,
        before TEXT NOT NULL,
        outcome TEXT,
        ended_at INTEGER,
        PRIMARY KEY (restore_id, seq),
        CHECK ((outcome IS NULL) = (ended_at IS NULL))
    ) STRICT;
", "
    -- 票 64：用户在工作台运行的终端（票 10「终端、Shell 与进程控制」）。Terminal Session 记命令、运行方式与所属
    -- Workspace，独立于对话 Session 与 Run；每次运行是一个进程实例（重启追加一个，序号从 1 起）。实例记启动时的
    -- 有效授权（JSON，Seatbelt profile 的依据）及其中默认范围之外的部分与来源（JSON），命令进程组的组长、宿主的
    -- 停止请求（时刻与原因）与实际结局（退出码或信号、未启动或丢失的原因）分开记录，另记进程组的收束结果（JSON；
    -- 未确认时该会话保持占用，不能重启）。输出不在核心库里。旧库没有终端，升级后为空。
    CREATE TABLE terminal_session (
        id TEXT PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        command TEXT NOT NULL,
        pty INTEGER NOT NULL CHECK (pty IN (0, 1)),
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE terminal_instance (
        id TEXT PRIMARY KEY,
        session_id TEXT NOT NULL REFERENCES terminal_session(id),
        seq INTEGER NOT NULL CHECK (seq > 0),
        execution_grant TEXT NOT NULL,
        access_sources TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        process_leader INTEGER,
        stop_requested_at INTEGER,
        stop_reason TEXT,
        ended_at INTEGER,
        end_state TEXT CHECK (end_state IN ('exited', 'startFailed', 'lost')),
        exit_code INTEGER,
        signal INTEGER,
        detail TEXT,
        collection TEXT,
        UNIQUE (session_id, seq),
        CHECK ((ended_at IS NULL) = (end_state IS NULL)),
        CHECK ((stop_requested_at IS NULL) = (stop_reason IS NULL)),
        CHECK (end_state = 'exited' OR (exit_code IS NULL AND signal IS NULL)),
        CHECK (exit_code IS NULL OR signal IS NULL),
        CHECK ((end_state IN ('startFailed', 'lost')) = (detail IS NOT NULL))
    ) STRICT;
", "
    -- 票 61：文件工具 ToolCall 的逐步记录（票 11 工具过程、票 22「双向同步」的逐文件写入事实、票 19 两段式）。
    -- Pi 的 read／write／edit／ls 经 Operations 把文件动作一步一步交给宿主，grep／find 是宿主工具；每一步交出前先
    -- 登记（运行中：动作与目标的真实路径），有结局后记下实际结果（状态、退出码、说明与完整输出 Blob）。同一 ToolCall
    -- 的步骤从 0 起编号；最后一步的结局同时是 ToolCall 的结局，前面各步（edit 的读取）只在这里。abandon 是 Provider
    -- 在写入之前放弃：没有文件动作。旧库没有文件工具，升级后为空。
    CREATE TABLE tool_step (
        tool_call_id TEXT NOT NULL REFERENCES tool_call(id),
        step INTEGER NOT NULL CHECK (step >= 0),
        op TEXT NOT NULL CHECK (op IN ('read', 'write', 'list', 'grep', 'find', 'abandon')),
        target TEXT,
        state TEXT NOT NULL CHECK (state IN ('running', 'exited', 'notStarted', 'unknown')),
        exit_code INTEGER,
        signal INTEGER CHECK (signal IS NULL OR state = 'exited'),
        detail TEXT,
        output_blob TEXT REFERENCES blob(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        PRIMARY KEY (tool_call_id, step),
        CHECK ((state = 'exited') = (exit_code IS NOT NULL)),
        CHECK ((state IN ('notStarted', 'unknown')) = (detail IS NOT NULL)),
        CHECK ((state = 'running') = (ended_at IS NULL)),
        CHECK (state <> 'exited' OR output_blob IS NOT NULL)
    ) STRICT;
", "
    -- 票 67：Verification Plan 与检查证据（票 12、票 22「问题面板」、票 19）。计划属于 Task，按版本追加：Turn 受理时由
    -- 宿主发现（内容有变才成新版本），或用户调整一项（记条目与理由）；条目是 JSON（PlanItem 数组），旧版本不改写。
    -- 检查证据把一次 shell ToolCall 关联到当时计划的一个条目（ToolCall 结束后写入，每个 ToolCall 至多一份）：条目当时
    -- 的必需性、cwd、环境描述（JSON）、开始时的被测输入清单（Blob：路径→磁盘版本；inputs 是它的摘要）、未保存缓冲的
    -- 路径（JSON），以及按执行事实与输出得出的结果（JSON：分类、结论、检查期间变化的输入、可定位的问题）；命令、
    -- 退出事实与完整输出在 ToolCall 上。旧库没有这些事实，升级后为空，不为已有 Task 补造计划或证据。
    CREATE TABLE verification_plan (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        version INTEGER NOT NULL CHECK (version > 0),
        origin TEXT NOT NULL CHECK (origin IN ('discovered', 'adjusted')),
        turn_id TEXT REFERENCES turn(id),
        item_key TEXT,
        reason TEXT,
        items TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        UNIQUE (task_id, version),
        CHECK ((origin = 'discovered') = (turn_id IS NOT NULL)),
        CHECK ((origin = 'adjusted') = (item_key IS NOT NULL)),
        CHECK ((item_key IS NULL) = (reason IS NULL))
    ) STRICT;
    CREATE TABLE verification_check (
        tool_call_id TEXT PRIMARY KEY REFERENCES tool_call(id),
        plan_id TEXT NOT NULL REFERENCES verification_plan(id),
        item_key TEXT NOT NULL,
        necessity TEXT NOT NULL CHECK (necessity IN ('required', 'supplementary', 'excluded')),
        cwd TEXT NOT NULL,
        environment TEXT NOT NULL,
        inputs_blob TEXT NOT NULL REFERENCES blob(id),
        inputs TEXT NOT NULL,
        unsaved TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER NOT NULL,
        result TEXT NOT NULL
    ) STRICT;
", "
    -- 票 68：完成判断中的用户决定与修复预算的延长（票 12「完成判定、人工条件与带缺口交付」「自动修复与停止条件」、
    -- 票 19）。用户确认需求条目（人工验收）记当时的条目（JSON，含需求来源）、说明与磁盘清单（Blob），其后相关输入、
    -- 需求变化或恢复时不再适用；带缺口结束记所针对的计划版本、理由、当时的整体结论（只能是失败或未验证）与未通过的
    -- 条件（JSON），不改写结论；修复预算的延长按 Task 追加，限额只增不减、不重置。整体结论与修复用量每次从证据重算，
    -- 不另存。旧库没有这些决定，升级后为空，不为已有 Task 补造确认或结束。
    CREATE TABLE verification_confirmation (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        plan_id TEXT NOT NULL REFERENCES verification_plan(id),
        item TEXT NOT NULL,
        note TEXT NOT NULL,
        inputs_blob TEXT NOT NULL REFERENCES blob(id),
        confirmed_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE verification_gap_acceptance (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        plan_id TEXT NOT NULL REFERENCES verification_plan(id),
        reason TEXT NOT NULL,
        conclusion TEXT NOT NULL CHECK (conclusion IN ('failed', 'unverified')),
        gaps TEXT NOT NULL,
        accepted_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE repair_grant (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        reason TEXT NOT NULL,
        rounds INTEGER NOT NULL CHECK (rounds >= 0),
        minutes INTEGER NOT NULL CHECK (minutes >= 0),
        model_requests INTEGER NOT NULL CHECK (model_requests >= 0),
        granted_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 65：开发服务器（票 10 长期服务、票 25 本机例外）。终端会话可声明一个 loopback 端口（用户启动时指定）：
    -- 该会话每个实例的 Seatbelt profile 只放行这一个端口的 listen 与入站，记在实例的有效授权里，随实例结束失效。
    -- 实例记首次核对到就绪时的实际监听地址与时刻；启动中、未确认等核对过程不落库。旧库的终端都不是开发服务器。
    ALTER TABLE terminal_session ADD COLUMN service_port INTEGER CHECK (service_port BETWEEN 1 AND 65535);
    ALTER TABLE terminal_instance ADD COLUMN service_address TEXT;
    ALTER TABLE terminal_instance ADD COLUMN service_ready_at INTEGER;
", "
    -- 票 65：Agent 经宿主内置工具 dev_server 在 Run 内启动的开发服务器（方案 A）。实例记它属于哪个 Run（用户在
    -- 工作台启动的为 NULL）：该 Run 结束且未被接管时随之收束。监听例外按端口审批，可保存为 Workspace 规则，规则的
    -- 动作因此多一种 listen（路径写作 localhost:<端口>）。SQLite 不能修改 CHECK：按原结构重建 workspace_rule，
    -- 保留每条规则的 id 与全部列。旧库的实例都是用户启动的，旧规则不变。
    ALTER TABLE terminal_instance ADD COLUMN run_id TEXT REFERENCES run(id);
    CREATE TABLE workspace_rule_v65 (
        id INTEGER PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        path TEXT NOT NULL,
        action TEXT NOT NULL CHECK (action IN ('read', 'write', 'listen')),
        purpose TEXT NOT NULL,
        approval_id TEXT NOT NULL REFERENCES approval(id),
        saved_at INTEGER NOT NULL,
        removed_at INTEGER
    ) STRICT;
    INSERT INTO workspace_rule_v65 (id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at)
        SELECT id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at FROM workspace_rule;
    DROP TABLE workspace_rule;
    ALTER TABLE workspace_rule_v65 RENAME TO workspace_rule;
", "
    -- 票 66：把 Run 的开发服务器接管为 Background Job（票 10「后台作业的登记、授权和接管」、票 25 第 146 行）。一行即
    -- 一次接管，在来源 Run 仍在执行时与改变实例的监督归属一同成立：被接管的实例（只能接管一次）、来源 Run、接管时刻、
    -- 作业自己的授权（等于该实例启动时的实际边界，Seatbelt profile 随进程固定）及其中默认范围之外部分的来源（来源
    -- Run 的批准改由作业授权，Workspace 规则仍依赖该规则）。实例的归属据此读作该作业。旧库没有作业。
    CREATE TABLE background_job (
        id TEXT PRIMARY KEY,
        instance_id TEXT NOT NULL UNIQUE REFERENCES terminal_instance(id),
        source_run_id TEXT NOT NULL REFERENCES run(id),
        execution_grant TEXT NOT NULL,
        access_sources TEXT NOT NULL,
        handed_over_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 70：模型服务的身份与使用状态，以及 Run 受理时冻结的选择（票 15「轮换、停用、撤权与删除」「普通配置修订与
    -- 在途运行」）。设置修订归属一个服务；删除之后再保存建立另一个服务，已删除服务的旧 Run 不随新设置恢复发送。
    -- 停用、启用、撤权与删除逐次追加，最新一次即该服务的使用状态，旧记录不改写。升级前已保存的修订都归入同一个
    -- 启用中的服务（升级前没有删除）。Run 另记受理时选用的来源（JSON：开发接缝或设置修订）与交给 Provider 的参数
    -- （JSON，含来源与规则版本）；旧 Run 没有这些事实，保持 NULL，不按升级时的设置补造。
    CREATE TABLE model_service (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        created_at INTEGER NOT NULL
    ) STRICT;
    INSERT INTO model_service (id, created_at) SELECT 1, min(saved_at) FROM model_settings HAVING count(*) > 0;
    ALTER TABLE model_settings ADD COLUMN service_id INTEGER;
    UPDATE model_settings SET service_id = 1;
    CREATE TABLE model_service_change (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        service_id INTEGER NOT NULL REFERENCES model_service(id),
        action TEXT NOT NULL CHECK (action IN ('disable', 'enable', 'revoke', 'delete')),
        changed_at INTEGER NOT NULL
    ) STRICT;
    ALTER TABLE run ADD COLUMN model_source TEXT;
    ALTER TABLE run ADD COLUMN model_parameters TEXT;
", "
    -- 票 71：Attempt 的迟到 usage 报告与「宿主退出时仍在进行」。迟到报告是首个终止事件之后才到的 usage（JSON：原值、
    -- 来源与最后一次报告的计数），未采用，不改写最终报告的列。abandoned_at 是重开后启动时把上次进程留下的进行中
    -- Attempt 记为未记录的时刻：此后它的结束事实、响应与 usage 都保持未知，不再接受结束写入。加列而不放宽 state 的
    -- CHECK：后者要重建被多张表引用的 attempt 表。旧行两列为 NULL（没有迟到报告、不是遗留）。
    ALTER TABLE attempt ADD COLUMN late_usage TEXT;
    ALTER TABLE attempt ADD COLUMN abandoned_at INTEGER;
", "
    -- 票 75：用户维护的参考价格规则与汇率（票 15「价格、订阅额度与换算」，HITL Q1、Q2 采用 A）。每次保存追加一行，
    -- 版本在作用范围内递增（价格：服务 + 实际 model ID + 协议；汇率：币种对），旧版本不改写。单价（每百万 token）与汇率
    -- 按用户输入的十进制原文保存。来源都是用户配置，不是服务商账单。旧库没有价格与汇率，升级后为空。
    CREATE TABLE price_rule (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        model_service TEXT NOT NULL,
        model_id TEXT NOT NULL,
        protocol TEXT NOT NULL,
        version INTEGER NOT NULL CHECK (version > 0),
        currency TEXT NOT NULL,
        input_per_mtok TEXT NOT NULL,
        cached_input_per_mtok TEXT NOT NULL,
        output_per_mtok TEXT NOT NULL,
        effective_at INTEGER NOT NULL,
        note TEXT NOT NULL,
        saved_at INTEGER NOT NULL,
        UNIQUE (model_service, model_id, protocol, version)
    ) STRICT;
    CREATE TABLE exchange_rate (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        from_currency TEXT NOT NULL,
        to_currency TEXT NOT NULL,
        version INTEGER NOT NULL CHECK (version > 0),
        rate TEXT NOT NULL,
        effective_at INTEGER NOT NULL,
        note TEXT NOT NULL,
        saved_at INTEGER NOT NULL,
        UNIQUE (from_currency, to_currency, version),
        CHECK (from_currency <> to_currency)
    ) STRICT;
", "
    -- 票 72：崩溃与重启核对。ToolCall 与终端实例另记命令进程组长的启动时刻（微秒）：启动回报到达即与组长一起写下，
    -- 重开后据此确认遗留的组长仍是原进程才收束，pid 已被复用时不当作原进程。ToolCall 另记交出时刻：交给执行监督器
    -- 之前写下（暂停而没有交出时清除），重开后既没有它也没有组长的命令确定没有执行。Run 另记重开后启动时宿主把它
    -- 结束的时刻（上次进程留下的未结束 Run；需要继续时以新 Run 重建）。旧行为 NULL，不补造；只有升级时仍在执行的
    -- 旧 ToolCall 例外：升级前没有交出记录，不能断定没有执行，交出时刻按登记时刻记，重开后读作结局未知、身份不明。
    ALTER TABLE tool_call ADD COLUMN process_started INTEGER;
    ALTER TABLE tool_call ADD COLUMN handed_over_at INTEGER;
    UPDATE tool_call SET handed_over_at = requested_at WHERE state = 'running';
    ALTER TABLE terminal_instance ADD COLUMN process_started INTEGER;
    ALTER TABLE run ADD COLUMN reconciled_at INTEGER;
", "
    -- 票 75：参考价格与 Run 绑定复用模型配置的稳定服务身份。旧名称价格没有选择身份的证据，保留全部原值为未绑定；
    -- 旧 Run 仅从其持久设置修订精确回填，不按名称、地址或时间猜配。开发接缝和缺失来源继续为空。
    ALTER TABLE run ADD COLUMN model_service_id INTEGER REFERENCES model_service(id);
    UPDATE run SET model_service_id = (
        SELECT service_id FROM model_settings WHERE revision = json_extract(run.model_source, '$.revision')
    ) WHERE CASE WHEN json_valid(model_source) THEN
        json_extract(model_source, '$.kind') = 'settings' AND json_type(model_source, '$.revision') = 'integer'
    ELSE 0 END;
    ALTER TABLE price_rule RENAME TO price_rule_without_identity;
    CREATE TABLE price_rule (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        service_id INTEGER REFERENCES model_service(id),
        model_service TEXT NOT NULL,
        model_id TEXT NOT NULL,
        protocol TEXT NOT NULL,
        version INTEGER NOT NULL CHECK (version > 0),
        currency TEXT NOT NULL,
        input_per_mtok TEXT NOT NULL,
        cached_input_per_mtok TEXT NOT NULL,
        output_per_mtok TEXT NOT NULL,
        effective_at INTEGER NOT NULL,
        note TEXT NOT NULL,
        saved_at INTEGER NOT NULL,
        UNIQUE (service_id, model_id, protocol, version)
    ) STRICT;
    INSERT INTO price_rule (seq, model_service, model_id, protocol, version, currency, input_per_mtok,
        cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at)
    SELECT seq, model_service, model_id, protocol, version, currency, input_per_mtok,
        cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at FROM price_rule_without_identity;
    DROP TABLE price_rule_without_identity;
", "
    -- 票 72：用户针对原宿主遗留、已交出但身份无法核实的 writer 明确确认停止后解除占用；原结局和 collection 不改写。
    -- binding 固定原 Run、ToolCall/实例与当时命令、目录、身份、交出/结局时刻和 Pending；变化后的对象不沿用裁定。
    CREATE TABLE process_recovery (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL CHECK (kind IN ('toolCall', 'instance')),
        holder_id TEXT NOT NULL,
        binding TEXT NOT NULL CHECK (json_valid(binding)),
        recorded_at INTEGER NOT NULL,
        confirmed_at INTEGER,
        note TEXT,
        UNIQUE (kind, holder_id),
        CHECK ((confirmed_at IS NULL) = (note IS NULL)),
        CHECK (note IS NULL OR length(trim(note)) BETWEEN 1 AND 1000)
    ) STRICT;
    CREATE VIEW recovery_process_source AS
        SELECT 'toolCall' AS kind, c.id AS holder_id, c.run_id, NULL AS session_id,
               c.command, c.workspace_root, c.process_leader, c.process_started, c.collection,
               c.ended_at, c.handed_over_at, c.requested_at AS registered_at, r.ended_at AS run_ended_at,
               (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL) AS handed_over
        FROM tool_call c JOIN run r ON r.id = c.run_id
        UNION ALL
        SELECT 'instance', i.id, coalesce(j.source_run_id, i.run_id), i.session_id,
               s.command, w.root_path, i.process_leader, i.process_started, i.collection,
               i.ended_at, i.started_at, i.started_at, r.ended_at, 1
        FROM terminal_instance i JOIN terminal_session s ON s.id = i.session_id
        JOIN workspace w ON w.id = s.workspace_id
        LEFT JOIN background_job j ON j.instance_id = i.id
        JOIN run r ON r.id = coalesce(j.source_run_id, i.run_id);
    CREATE VIEW recovery_process_current AS
        SELECT *, json_object('run_id', run_id, 'session_id', session_id,
                   'command', command, 'workspace_root', workspace_root,
                   'process_leader', process_leader, 'process_started', process_started,
                   'collection', collection, 'ended_at', ended_at, 'handed_over_at', handed_over_at,
                   'registered_at', registered_at, 'run_ended_at', run_ended_at) AS binding,
               (run_ended_at IS NOT NULL AND ended_at IS NOT NULL AND handed_over
                 AND (process_leader IS NULL OR process_started IS NULL)
                 AND json_extract(collection, '$.state') = 'pending') AS eligible
        FROM recovery_process_source;
    CREATE VIEW recovery_process_release AS
        SELECT p.kind, p.holder_id FROM process_recovery p
        JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL AND c.eligible AND c.binding = p.binding;
    CREATE VIEW recovery_process_release_fact AS
        SELECT p.kind, p.holder_id,
               json_object('confirmedAt', p.confirmed_at, 'note', p.note, 'applies',
                 json(CASE WHEN c.eligible AND c.binding = p.binding THEN 'true' ELSE 'false' END)) AS fact
        FROM process_recovery p LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL;
", "
    -- 票 63：恢复时验证检查点中的对象身份；旧检查点保持 NULL，不能用当前磁盘补造身份。
    ALTER TABLE checkpoint_entry ADD COLUMN object_identity TEXT;
", "
    -- 票 73：正常退出的草稿事务提交后，允许下次宿主核实同一 prepared-quit 标记。
    CREATE TABLE quit_completion (
        singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
        quit_id TEXT NOT NULL
    ) STRICT;
", "
    -- 票 69／70／71：在实际发送登记上记录非秘密凭证观察版本。旧尝试的版本未知，保留 NULL。
    ALTER TABLE attempt ADD COLUMN credential_version TEXT;
", "
    -- 票 75：同一价格簿修订序列串联价格与汇率，Attempt 在发送登记时读取。旧数据无此顺序，保留 NULL。
    CREATE TABLE price_book_clock (
        singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
        revision INTEGER NOT NULL CHECK (revision >= 0)
    ) STRICT;
    INSERT INTO price_book_clock VALUES (1, 0);
    ALTER TABLE price_rule ADD COLUMN price_book_revision INTEGER;
    ALTER TABLE exchange_rate ADD COLUMN price_book_revision INTEGER;
    ALTER TABLE attempt ADD COLUMN price_book_revision INTEGER;
", "
    -- 票 91：捕获时的分支与 HEAD；既有检查点不回填当前仓库状态。
    ALTER TABLE code_checkpoint ADD COLUMN git_capture TEXT;
", "
    -- 票 92：Git 效果属于 ToolCall；既有数据不回填。
    ALTER TABLE tool_call ADD COLUMN git_effects TEXT;
", "
    -- 票 93：面板 Git 操作先记意图；结果大对象先落 Blob，再在事务里引用。
    CREATE TABLE git_panel_operation (
        id TEXT PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        action TEXT NOT NULL CHECK (json_valid(action)),
        before_head TEXT NOT NULL CHECK (json_valid(before_head)),
        started_at INTEGER NOT NULL,
        execution_grant TEXT NOT NULL CHECK (json_valid(execution_grant)),
        access_sources TEXT NOT NULL CHECK (json_valid(access_sources)),
        ended_at INTEGER,
        result_blob TEXT REFERENCES blob(id),
        CHECK ((ended_at IS NULL) = (result_blob IS NULL))
    ) STRICT;
    CREATE INDEX git_panel_workspace_time ON git_panel_operation(workspace_id, started_at);
", "
    -- 票 86 §6／100：结果没能记下的面板操作随发起它的那次应用运行结束；启动核对记下核对时刻，结果仍未记下。
    ALTER TABLE git_panel_operation ADD COLUMN reconciled_at INTEGER;
", "
    -- 票 116：保存规则的停用状态，值为原因；NULL 为启用。旧规则保持启用，快照恢复后的停用在迁移之后进行。
    ALTER TABLE workspace_rule ADD COLUMN disabled TEXT CHECK (disabled IN ('snapshotRestore'));
", "
    -- 票 132：Run 在 Task 中的轮次随受理记下（触发器写入，受理语句不变），按页读列表时不再逐行数整条 Task；
    -- 按 Workspace 分页、按 Task 读取走索引。
    ALTER TABLE run ADD COLUMN turn_seq INTEGER;
    UPDATE run SET turn_seq = s.n
        FROM (SELECT rowid AS rid, row_number() OVER (PARTITION BY task_id ORDER BY rowid) AS n FROM run) AS s
        WHERE s.rid = run.rowid;
    CREATE INDEX run_task_turn ON run(task_id, turn_seq);
    CREATE INDEX run_workspace ON run(workspace_id);
    CREATE TRIGGER run_turn_seq AFTER INSERT ON run WHEN NEW.turn_seq IS NULL BEGIN
        UPDATE run SET turn_seq = 1 + coalesce(
            (SELECT max(turn_seq) FROM run WHERE task_id = NEW.task_id AND rowid <> NEW.rowid), 0)
        WHERE rowid = NEW.rowid;
    END;
", "
    -- 票 126：Blob 回收按此刻的实际引用核对资格，每个引用列一个索引，核对一份 Blob 不扫全表。数据不变。
    CREATE INDEX attempt_request_blob ON attempt(request_blob);
    CREATE INDEX attempt_response_blob ON attempt(response_blob);
    CREATE INDEX checkpoint_entry_content_blob ON checkpoint_entry(content_blob);
    CREATE INDEX git_panel_operation_result_blob ON git_panel_operation(result_blob);
    CREATE INDEX tool_call_output_blob ON tool_call(output_blob);
    CREATE INDEX tool_step_output_blob ON tool_step(output_blob);
    CREATE INDEX turn_prompt_blob ON turn(prompt_blob);
    CREATE INDEX turn_context_snapshot_blob ON turn_context(snapshot_blob);
    CREATE INDEX verification_check_inputs_blob ON verification_check(inputs_blob);
    CREATE INDEX verification_confirmation_inputs_blob ON verification_confirmation(inputs_blob);
", "
    -- 票 129：追踪内容清理的时刻；NULL 为未清理。内容列在清理时就地清空，旧 Run 不变。
    ALTER TABLE run ADD COLUMN content_cleared_at INTEGER;
", "
    -- 票 127：检查点保留（票 09）。用户固定批次的时刻（NULL 为未固定），以及按保留规则清理检查点的时刻：清理删去
    -- 基线与结果检查点的条目（文件内容引用），批次、检查点身份与恢复记录保留。旧批次升级后未固定、完好。
    ALTER TABLE change_batch ADD COLUMN pinned_at INTEGER;
    ALTER TABLE change_batch ADD COLUMN checkpoint_cleared_at INTEGER;
", "
    -- 票 130：追踪彻底清除。删除所选 Run 的记录之后，仍属于存活对象的记录只断开指向被删对象的引用，并记下断开的
    -- 时刻：保存的规则保留，来源审批已清除时 approval_id 为空；Task 保留时它的发现计划仍在，来源 Turn 已清除时
    -- turn_id 为空（新发现的计划仍须绑定实际 Turn，调整的仍须为空）；未保存门控的决定绑定过的 Turn 被清除后记为已
    -- 使用，不能再次放行。历史缺口行只含范围（Workspace、所涉 Task）与时间，不含金额与内容。旧数据不变。
    -- verification_plan 被检查、确认与带缺口结束引用：照票 08 的做法延迟外键检查，复制、删除、按新结构重建并写回。
    PRAGMA defer_foreign_keys = ON;
    CREATE TABLE workspace_rule_v130 (
        id INTEGER PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        path TEXT NOT NULL,
        action TEXT NOT NULL CHECK (action IN ('read', 'write', 'listen')),
        purpose TEXT NOT NULL,
        approval_id TEXT REFERENCES approval(id),
        saved_at INTEGER NOT NULL,
        removed_at INTEGER,
        disabled TEXT CHECK (disabled IN ('snapshotRestore')),
        approval_erased_at INTEGER,
        CHECK ((approval_id IS NULL) = (approval_erased_at IS NOT NULL))
    ) STRICT;
    INSERT INTO workspace_rule_v130 (id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at, disabled)
        SELECT id, workspace_id, path, action, purpose, approval_id, saved_at, removed_at, disabled FROM workspace_rule;
    DROP TABLE workspace_rule;
    ALTER TABLE workspace_rule_v130 RENAME TO workspace_rule;
    CREATE TABLE verification_plan_v130 AS
        SELECT rowid AS old_rowid, id, task_id, version, origin, turn_id, item_key, reason, items, created_at
        FROM verification_plan;
    DROP TABLE verification_plan;
    CREATE TABLE verification_plan (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        version INTEGER NOT NULL CHECK (version > 0),
        origin TEXT NOT NULL CHECK (origin IN ('discovered', 'adjusted')),
        turn_id TEXT REFERENCES turn(id),
        item_key TEXT,
        reason TEXT,
        items TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        turn_erased_at INTEGER,
        UNIQUE (task_id, version),
        CHECK (origin = 'discovered' OR (turn_id IS NULL AND turn_erased_at IS NULL)),
        CHECK (origin = 'adjusted' OR (turn_id IS NULL) = (turn_erased_at IS NOT NULL)),
        CHECK ((origin = 'adjusted') = (item_key IS NOT NULL)),
        CHECK ((item_key IS NULL) = (reason IS NULL))
    ) STRICT;
    INSERT INTO verification_plan (rowid, id, task_id, version, origin, turn_id, item_key, reason, items, created_at)
        SELECT old_rowid, id, task_id, version, origin, turn_id, item_key, reason, items, created_at
        FROM verification_plan_v130 ORDER BY old_rowid;
    DROP TABLE verification_plan_v130;
    ALTER TABLE buffer_decision ADD COLUMN turn_erased_at INTEGER;
    CREATE TABLE history_gap (
        id INTEGER PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        task_ids TEXT NOT NULL CHECK (json_valid(task_ids)),
        from_at INTEGER NOT NULL,
        to_at INTEGER NOT NULL,
        erased_at INTEGER NOT NULL,
        CHECK (from_at <= to_at)
    ) STRICT;
    CREATE INDEX history_gap_workspace ON history_gap(workspace_id);
", "
    -- 评审修复 D-1（票 127／130）：中断的恢复被了结的时刻。这次执行从错误路径退出时当场了结，硬退出的在下次启动
    -- 核对时了结；了结只解除「恢复中」，结束时间与未记下的结局都不补。旧记录升级后为 NULL，下次启动照样了结。
    ALTER TABLE checkpoint_restore ADD COLUMN settled_at INTEGER;
", "
    -- 票 142：多项目与多 Workspace 底座（规格 141 §1.1、Q1／Q2）。
    -- 1. 扩展 project 元数据与活动 Workspace，既有单目录项目保持独立不合并（Q1），默认名回填首个 workspace 末级目录名。
    -- 2. 扩展 workspace 软移除与说明文件开关，并将 workspace_root_object 重建为 WHERE removed_at IS NULL 的部分唯一索引。
    -- 3. 建立 current_project 单例表并将工作台当前状态权威收敛至 current_project＋project.active_workspace_id，
    --    旧库无打开记录时不猜造当前项目；移除旧 current_workspace 表避免双写漂移。
    -- 4. 建立 project_tab_layout、补齐 file_save.workspace_id、history_gap.project_id 与 run_project 索引。
    ALTER TABLE project ADD COLUMN name TEXT NOT NULL DEFAULT '';
    ALTER TABLE project ADD COLUMN pinned_at INTEGER;
    ALTER TABLE project ADD COLUMN archived_at INTEGER;
    ALTER TABLE project ADD COLUMN last_opened_at INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE project ADD COLUMN active_workspace_id TEXT REFERENCES workspace(id);
    WITH RECURSIVE first_ws(project_id, tail) AS (
        SELECT p.id,
               rtrim(coalesce(
                   (SELECT w.root_path FROM workspace w WHERE w.project_id = p.id ORDER BY w.rowid ASC LIMIT 1),
                   ''
               ), '/')
        FROM project p
        UNION ALL
        SELECT project_id, substr(tail, instr(tail, '/') + 1)
        FROM first_ws
        WHERE instr(tail, '/') > 0
    )
    UPDATE project SET name = coalesce(
        (SELECT CASE WHEN tail IN ('', '.', '..') THEN NULL ELSE tail END
         FROM first_ws
         WHERE project_id = project.id AND instr(tail, '/') = 0
         LIMIT 1),
        '未命名项目'
    );
    UPDATE project SET last_opened_at = coalesce(
        (SELECT cw.opened_at FROM current_workspace cw
         JOIN workspace w ON w.id = cw.workspace_id
         WHERE w.project_id = project.id
         LIMIT 1),
        created_at
    );
    UPDATE project SET active_workspace_id = coalesce(
        (SELECT cw.workspace_id FROM current_workspace cw
         JOIN workspace w ON w.id = cw.workspace_id
         WHERE w.project_id = project.id
         LIMIT 1),
        (SELECT w.id FROM workspace w
         WHERE w.project_id = project.id
         ORDER BY w.rowid ASC
         LIMIT 1)
    );
    ALTER TABLE workspace ADD COLUMN removed_at INTEGER;
    ALTER TABLE workspace ADD COLUMN instructions_disabled INTEGER NOT NULL DEFAULT 0 CHECK (instructions_disabled IN (0, 1));
    DROP INDEX workspace_root_object;
    CREATE UNIQUE INDEX workspace_root_object
        ON workspace (root_path, root_volume, root_object)
        WHERE removed_at IS NULL;
    CREATE TABLE current_project (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        project_id TEXT NOT NULL REFERENCES project(id),
        opened_at INTEGER NOT NULL
    ) STRICT;
    INSERT INTO current_project (id, project_id, opened_at)
    SELECT 1, w.project_id, cw.opened_at
    FROM current_workspace cw
    JOIN workspace w ON w.id = cw.workspace_id
    WHERE cw.id = 1;
    DROP TABLE current_workspace;
    CREATE TABLE project_tab_layout (
        project_id TEXT PRIMARY KEY REFERENCES project(id),
        tabs_json TEXT NOT NULL CHECK (json_valid(tabs_json)),
        active_key TEXT,
        updated_at INTEGER NOT NULL
    ) STRICT;
    ALTER TABLE file_save ADD COLUMN workspace_id TEXT REFERENCES workspace(id);
    ALTER TABLE history_gap ADD COLUMN project_id TEXT REFERENCES project(id);
    UPDATE history_gap
    SET project_id = (SELECT w.project_id FROM workspace w WHERE w.id = history_gap.workspace_id);
    CREATE INDEX run_project ON run(project_id);
", "
    -- 票 145：Workspace 重新定位与目录对象身份连续性（规格 141 §2.1、Q3 裁定）。
    -- workspace 记录最近一次重新定位的时刻，以及最近一次更换为不同目录对象（或原记录无身份）的时刻；
    -- change_batch 记录该批次是否在重新定位到不同目录对象前捕获（1 表示只读审阅、禁止自动写回恢复；
    -- 0 表示目录对象连续、可按新路径继续核对与恢复）。旧库没有重新定位事实，全部保持默认。
    ALTER TABLE workspace ADD COLUMN relocated_at INTEGER;
    ALTER TABLE workspace ADD COLUMN identity_changed_at INTEGER
        CHECK (identity_changed_at IS NULL OR (relocated_at IS NOT NULL AND identity_changed_at <= relocated_at));
    ALTER TABLE change_batch ADD COLUMN relocation_identity_broken INTEGER NOT NULL DEFAULT 0
        CHECK (relocation_identity_broken IN (0, 1));
", "
    -- 票 148：Turn 上下文记录来源 Workspace（跨 Workspace 附件与非目标兄弟 Workspace 说明文件未加载归属）。
    -- 旧记录升级后 workspace_id 为 NULL，不猜造历史来源；新写入记录其实际来源 Workspace。
    ALTER TABLE turn_context ADD COLUMN workspace_id TEXT REFERENCES workspace(id);
", "
    -- 票 153：核心库 FTS5 全文检索与清除联动（票 19 Q19／Q22）。
    -- 建立伴生内容表 fts_document、外部内容 FTS5 trigram 虚表 fts_index 与三条同步触发器，
    -- 并在同一迁移事务内安全回填既有未清理记录（每条按 UTF-8 字符截断 ≤ 64 KiB，严格跳过已内容清理的 Run）。
    CREATE TABLE fts_document (
        id INTEGER PRIMARY KEY,
        entity_kind TEXT NOT NULL CHECK (entity_kind IN (
            'projectTitle', 'turnInput', 'runOutput',
            'verificationCheck', 'verificationConfirmation', 'verificationGap'
        )),
        entity_id TEXT NOT NULL,
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT REFERENCES workspace(id),
        task_id TEXT REFERENCES task(id),
        run_id TEXT REFERENCES run(id),
        turn_id TEXT REFERENCES turn(id),
        recorded_at INTEGER NOT NULL,
        body TEXT NOT NULL,
        UNIQUE (entity_kind, entity_id)
    ) STRICT;
    CREATE INDEX fts_document_project ON fts_document(project_id, recorded_at DESC);
    CREATE INDEX fts_document_run ON fts_document(run_id) WHERE run_id IS NOT NULL;
    CREATE INDEX fts_document_task ON fts_document(task_id) WHERE task_id IS NOT NULL;
    CREATE INDEX fts_document_turn ON fts_document(turn_id) WHERE turn_id IS NOT NULL;

    CREATE VIRTUAL TABLE fts_index USING fts5(
        body,
        content='fts_document',
        content_rowid='id',
        tokenize='trigram'
    );

    CREATE TRIGGER fts_document_ai AFTER INSERT ON fts_document BEGIN
        INSERT INTO fts_index(rowid, body) VALUES (new.id, new.body);
    END;
    CREATE TRIGGER fts_document_ad AFTER DELETE ON fts_document BEGIN
        INSERT INTO fts_index(fts_index, rowid, body) VALUES ('delete', old.id, old.body);
    END;
    CREATE TRIGGER fts_document_au AFTER UPDATE ON fts_document BEGIN
        INSERT INTO fts_index(fts_index, rowid, body) VALUES ('delete', old.id, old.body);
        INSERT INTO fts_index(rowid, body) VALUES (new.id, new.body);
    END;

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'projectTitle', p.id, p.id, NULL, NULL, NULL, NULL, p.created_at,
           substr(trim(p.name, char(9, 10, 13, 32)), 1, 16384)
    FROM project p
    WHERE trim(p.name, char(9, 10, 13, 32)) <> '';

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'turnInput', t.id, s.project_id, r.workspace_id, r.task_id, NULL, t.id, t.accepted_at,
           substr(trim(t.input, char(9, 10, 13, 32)), 1, 16384)
    FROM turn t
    JOIN session s ON s.id = t.session_id
    LEFT JOIN run r ON r.rowid = (
        SELECT min(r0.rowid) FROM run r0 WHERE r0.turn_id = t.id AND r0.content_cleared_at IS NULL
    )
    WHERE trim(t.input, char(9, 10, 13, 32)) <> ''
      AND NOT EXISTS (
          SELECT 1 FROM run r2 WHERE r2.turn_id = t.id AND r2.content_cleared_at IS NOT NULL
      );

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'runOutput', r.id, r.project_id, r.workspace_id, r.task_id, r.id, r.turn_id, coalesce(r.ended_at, r.accepted_at),
           substr(trim(r.output, char(9, 10, 13, 32)), 1, 16384)
    FROM run r
    WHERE r.content_cleared_at IS NULL
      AND r.output IS NOT NULL
      AND trim(r.output, char(9, 10, 13, 32)) <> '';

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'verificationCheck', c.tool_call_id, r.project_id, r.workspace_id, r.task_id, r.id, r.turn_id, c.ended_at,
           substr(trim(
               c.item_key
               || coalesce(' ' || CASE json_extract(c.result, '$.conclusion')
                      WHEN 'passed' THEN '通过 passed'
                      WHEN 'failed' THEN '失败 failed'
                      WHEN 'unverified' THEN '未验证 unverified'
                      ELSE json_extract(c.result, '$.conclusion')
                  END, '')
               || coalesce(' ' || json_extract(c.result, '$.outcome.detail'), '')
               || coalesce(' ' || (
                   SELECT group_concat(
                       trim(
                           coalesce(json_extract(p.value, '$.path'), '')
                           || ' '
                           || coalesce(json_extract(p.value, '$.message'), ''),
                           char(9, 10, 13, 32)
                       ),
                       ' '
                   )
                   FROM json_each(c.result, '$.problems') p
               ), ''),
               char(9, 10, 13, 32)
           ), 1, 16384)
    FROM verification_check c
    JOIN tool_call tc ON tc.id = c.tool_call_id
    JOIN run r ON r.id = tc.run_id
    WHERE r.content_cleared_at IS NULL
      AND json_valid(c.result)
      AND trim(
          c.item_key
          || coalesce(' ' || json_extract(c.result, '$.conclusion'), '')
          || coalesce(' ' || json_extract(c.result, '$.outcome.detail'), '')
          || coalesce(' ' || (
              SELECT group_concat(
                  trim(
                      coalesce(json_extract(p.value, '$.path'), '')
                      || ' '
                      || coalesce(json_extract(p.value, '$.message'), ''),
                      char(9, 10, 13, 32)
                  ),
                  ' '
              )
              FROM json_each(c.result, '$.problems') p
          ), ''),
          char(9, 10, 13, 32)
      ) <> '';

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'verificationConfirmation', vc.id, tk.project_id, tk.workspace_id, vc.task_id, NULL, NULL, vc.confirmed_at,
           substr(trim(vc.note, char(9, 10, 13, 32)), 1, 16384)
    FROM verification_confirmation vc
    JOIN task tk ON tk.id = vc.task_id
    WHERE trim(vc.note, char(9, 10, 13, 32)) <> '';

    INSERT INTO fts_document (entity_kind, entity_id, project_id, workspace_id, task_id, run_id, turn_id, recorded_at, body)
    SELECT 'verificationGap', vg.id, tk.project_id, tk.workspace_id, vg.task_id, NULL, NULL, vg.accepted_at,
           substr(trim(
               CASE vg.conclusion
                   WHEN 'failed' THEN '失败 failed'
                   WHEN 'unverified' THEN '未验证 unverified'
                   ELSE vg.conclusion
               END
               || ' ' || vg.reason,
               char(9, 10, 13, 32)
           ), 1, 16384)
    FROM verification_gap_acceptance vg
    JOIN task tk ON tk.id = vg.task_id
    WHERE trim(vg.conclusion || ' ' || vg.reason, char(9, 10, 13, 32)) <> '';
", "
    -- 票 155：全局指令、Workspace 按文件说明开关覆盖与 turn_context 表扩展（Schema v55 → v56）。
    -- global_instructions 为应用级单行表，随完整备份导出，绝不受项目彻底清除或 Workspace 移除影响；
    -- workspace_instruction_override 按 (workspace_id, rel_path) 记录单文件启停覆盖，纳入项目彻底清除链；
    -- 在单事务内重建 turn_context，保留 STRICT、(turn_id, ordinal) 主键、全部成对 CHECK、出向外键、
    -- turn_context_snapshot_blob 索引及既有 workspace_id（含历史 NULL），扩展 role 显式纳入
    -- globalInstructions 与 ruleFile，并新增可空 trigger_path（历史行保持 NULL）。
    CREATE TABLE global_instructions (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        content TEXT NOT NULL,
        enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
        updated_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE workspace_instruction_override (
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        rel_path TEXT NOT NULL CHECK (length(rel_path) > 0),
        enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (workspace_id, rel_path)
    ) STRICT;

    CREATE TABLE turn_context_56 (
        turn_id TEXT NOT NULL REFERENCES turn(id),
        ordinal INTEGER NOT NULL CHECK (ordinal > 0),
        role TEXT NOT NULL CHECK (role IN (
            'globalInstructions', 'instructionFile', 'ruleFile',
            'projectManifest', 'projectFacts', 'attachment'
        )),
        path TEXT,
        start_line INTEGER,
        end_line INTEGER,
        sha256 TEXT,
        size INTEGER,
        state TEXT NOT NULL CHECK (state IN ('sent', 'read', 'notLoaded', 'absent', 'missing')),
        snapshot_blob TEXT REFERENCES blob(id),
        truncated INTEGER,
        detail TEXT,
        workspace_id TEXT REFERENCES workspace(id),
        trigger_path TEXT,
        PRIMARY KEY (turn_id, ordinal),
        CHECK ((state = 'sent') = (snapshot_blob IS NOT NULL)),
        CHECK ((state = 'sent') = (truncated IS NOT NULL)),
        CHECK ((state IN ('notLoaded', 'missing')) = (detail IS NOT NULL)),
        CHECK ((sha256 IS NULL) = (size IS NULL)),
        CHECK ((start_line IS NULL) = (end_line IS NULL))
    ) STRICT;

    INSERT INTO turn_context_56 (
        rowid, turn_id, ordinal, role, path, start_line, end_line, sha256, size,
        state, snapshot_blob, truncated, detail, workspace_id, trigger_path
    )
    SELECT rowid, turn_id, ordinal, role, path, start_line, end_line, sha256, size,
           state, snapshot_blob, truncated, detail, workspace_id, NULL
    FROM turn_context
    ORDER BY rowid;

    DROP TABLE turn_context;
    ALTER TABLE turn_context_56 RENAME TO turn_context;
    CREATE INDEX turn_context_snapshot_blob ON turn_context(snapshot_blob);
", "
    -- 票 157：全局替换、两段式手动代码检查点与撤销替换（Schema v56 → v57）。
    -- 独立于 Agent change_batch；遵循票 19 Q10 先落原字节 Blob 与逐文件 pending 意图再写盘，
    -- 撤销替换同样先写 replace_undo_attempt 意图并保留恢复前依据，纳入 BatchWriters 混合来源归因、
    -- 项目彻底清除与 5 GB 共享检查点保留上限。
    CREATE TABLE replace_operation (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        scope_kind TEXT NOT NULL CHECK (scope_kind IN ('currentWorkspace', 'wholeProject')),
        workspace_id TEXT REFERENCES workspace(id),
        query_text TEXT NOT NULL,
        replacement TEXT NOT NULL,
        case_sensitive INTEGER NOT NULL CHECK (case_sensitive IN (0, 1)),
        whole_word INTEGER NOT NULL CHECK (whole_word IN (0, 1)),
        regex INTEGER NOT NULL CHECK (regex IN (0, 1)),
        include_globs TEXT NOT NULL,
        exclude_globs TEXT NOT NULL,
        include_ignored INTEGER NOT NULL CHECK (include_ignored IN (0, 1)),
        scope_limited INTEGER NOT NULL DEFAULT 0 CHECK (scope_limited IN (0, 1)),
        dirty_buffers TEXT NOT NULL DEFAULT '[]',
        status TEXT NOT NULL CHECK (status IN (
            'pending', 'applied', 'partiallyApplied', 'undone',
            'partiallyUndone', 'cleared', 'notStarted', 'unknown'
        )),
        created_at INTEGER NOT NULL,
        ended_at INTEGER,
        cleared_at INTEGER,
        CHECK ((status = 'cleared') = (cleared_at IS NOT NULL))
    ) STRICT;
    CREATE INDEX replace_operation_project ON replace_operation(project_id, created_at DESC);

    CREATE TABLE replace_checkpoint_entry (
        id INTEGER PRIMARY KEY,
        operation_id TEXT NOT NULL REFERENCES replace_operation(id),
        seq INTEGER NOT NULL CHECK (seq >= 0),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        root_path TEXT NOT NULL,
        root_volume BLOB CHECK (root_volume IS NULL OR length(root_volume) = 16),
        root_object INTEGER CHECK ((root_object IS NULL) = (root_volume IS NULL)),
        rel_path TEXT NOT NULL CHECK (length(rel_path) > 0),
        before_blob TEXT REFERENCES blob(id),
        expected_before_sha256 TEXT NOT NULL,
        expected_before_size INTEGER NOT NULL CHECK (expected_before_size >= 0),
        after_sha256 TEXT,
        after_size INTEGER CHECK (after_size IS NULL OR after_size >= 0),
        encoding TEXT NOT NULL CHECK (encoding IN ('utf8', 'utf8Bom', 'utf16LeBom', 'utf16BeBom')),
        mixed_eol INTEGER NOT NULL CHECK (mixed_eol IN (0, 1)),
        replaced_count INTEGER NOT NULL DEFAULT 0 CHECK (replaced_count >= 0),
        status TEXT NOT NULL CHECK (status IN (
            'pending', 'applied', 'skipped', 'failed', 'unknown',
            'restored', 'held', 'cleared', 'notStarted'
        )),
        skip_reason TEXT,
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        UNIQUE (operation_id, seq),
        CHECK ((after_sha256 IS NULL) = (after_size IS NULL)),
        CHECK (status NOT IN ('pending', 'applied', 'held') OR (before_blob IS NOT NULL AND root_volume IS NOT NULL))
    ) STRICT;
    CREATE INDEX replace_checkpoint_entry_op ON replace_checkpoint_entry(operation_id, seq);
    CREATE INDEX replace_checkpoint_entry_before_blob ON replace_checkpoint_entry(before_blob);
    CREATE INDEX replace_checkpoint_entry_ws_time ON replace_checkpoint_entry(workspace_id, requested_at, ended_at);

    CREATE TABLE replace_undo_attempt (
        id TEXT PRIMARY KEY,
        operation_id TEXT NOT NULL REFERENCES replace_operation(id),
        mode TEXT NOT NULL CHECK (mode IN ('holdAll', 'cleanOnly')),
        status TEXT NOT NULL CHECK (status IN (
            'pending', 'undone', 'partiallyUndone', 'held',
            'nothingRestored', 'failed', 'unknown'
        )),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        settled_at INTEGER,
        items_json TEXT NOT NULL DEFAULT '[]'
    ) STRICT;
    CREATE INDEX replace_undo_attempt_op ON replace_undo_attempt(operation_id, requested_at);
", "
    -- 票 159：系统 git clone 两段式耐久记录（Schema v57 → v58，票 19 Q10 & ADR 0001）。
    -- 欢迎屏克隆时尚无 workspace_id，独立建表；派生子进程前先提交意图（pending），
    -- 阶段推进更新为 cloning / published / registered / cancelled / failed / unknown，
    -- 崩溃重启时核对未收束记录标为 unknown 并如实披露暂存目录是否存在（绝不自动盲删）；
    -- 纳入项目彻底清除表清点（清除关联项目时仅清理关联行，绝不删除磁盘目录）。
    CREATE TABLE clone_operation (
        id TEXT PRIMARY KEY,
        source_url TEXT NOT NULL,
        parent_path TEXT NOT NULL,
        parent_volume BLOB NOT NULL CHECK (length(parent_volume) = 16),
        parent_object INTEGER NOT NULL,
        folder_name TEXT NOT NULL CHECK (length(folder_name) > 0),
        staging_path TEXT NOT NULL,
        staging_volume BLOB NOT NULL CHECK (length(staging_volume) = 16),
        staging_object INTEGER NOT NULL,
        target_path TEXT NOT NULL,
        target_volume BLOB CHECK (target_volume IS NULL OR length(target_volume) = 16),
        target_object INTEGER CHECK ((target_object IS NULL) = (target_volume IS NULL)),
        placement_mode TEXT NOT NULL CHECK (placement_mode IN ('newProject', 'addToProject')),
        project_id TEXT REFERENCES project(id),
        workspace_id TEXT REFERENCES workspace(id),
        status TEXT NOT NULL CHECK (status IN (
            'pending', 'cloning', 'published', 'registered',
            'cancelled', 'failed', 'unknown'
        )),
        staging_retained INTEGER NOT NULL DEFAULT 0 CHECK (staging_retained IN (0, 1)),
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        detail TEXT,
        CHECK (placement_mode <> 'addToProject' OR project_id IS NOT NULL),
        CHECK (status NOT IN ('pending', 'cloning') OR ended_at IS NULL),
        CHECK (status NOT IN ('registered', 'cancelled', 'failed', 'unknown') OR ended_at IS NOT NULL)
    ) STRICT;
    CREATE INDEX clone_operation_started ON clone_operation(started_at DESC);
    CREATE INDEX clone_operation_project ON clone_operation(project_id) WHERE project_id IS NOT NULL;
    CREATE INDEX clone_operation_workspace ON clone_operation(workspace_id) WHERE workspace_id IS NOT NULL;
", "
    -- 票 172：暂停派发代次屏障与 Workspace 写入归属释放／保留原因（Schema v58 → v59）。
    -- 保留历史 run_pause 行完整可读：旧行 lease_released_at / lease_hold_reason 为 NULL，dispatch_epoch 默认 1。
    ALTER TABLE run_pause ADD COLUMN lease_released_at INTEGER;
    ALTER TABLE run_pause ADD COLUMN lease_hold_reason TEXT;
    ALTER TABLE run_pause ADD COLUMN dispatch_epoch INTEGER NOT NULL DEFAULT 1;
", "
    -- 票 173：应用执行并发上限（1–4，默认 2）、持久化原子调度队列（run_queue）与同 Run 串行追加 Turn（run_followup）（Schema v59 → v60）。
    CREATE TABLE execution_settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        max_concurrent_runs INTEGER NOT NULL DEFAULT 2 CHECK (max_concurrent_runs BETWEEN 1 AND 4),
        updated_at INTEGER NOT NULL
    ) STRICT;
    INSERT INTO execution_settings (id, max_concurrent_runs, updated_at) VALUES (1, 2, 0);

    CREATE TABLE run_queue (
        id TEXT PRIMARY KEY,
        idempotency_key TEXT NOT NULL UNIQUE,
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        workspace_root TEXT NOT NULL,
        session_id TEXT REFERENCES session(id),
        task_id TEXT REFERENCES task(id),
        turn_id TEXT REFERENCES turn(id),
        position INTEGER NOT NULL CHECK (position > 0),
        state TEXT NOT NULL CHECK (state IN (
            'queued', 'claiming', 'starting', 'dispatched', 'cancelled', 'reconcile_needed'
        )),
        wait_reason TEXT,
        run_id TEXT REFERENCES run(id),
        needs_user_confirm INTEGER NOT NULL DEFAULT 0 CHECK (needs_user_confirm IN (0, 1)),
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        cancelled_at INTEGER,
        CHECK ((state = 'dispatched') = (run_id IS NOT NULL)),
        CHECK ((state = 'cancelled') = (cancelled_at IS NOT NULL)),
        CHECK (updated_at >= created_at)
    ) STRICT;
    CREATE UNIQUE INDEX run_queue_active_task
        ON run_queue(task_id)
        WHERE task_id IS NOT NULL AND state IN ('queued', 'claiming', 'starting');
    CREATE INDEX run_queue_state_pos ON run_queue(state, position, created_at);
    CREATE INDEX run_queue_run_id ON run_queue(run_id) WHERE run_id IS NOT NULL;
    CREATE INDEX run_queue_turn_id ON run_queue(turn_id) WHERE turn_id IS NOT NULL;

    CREATE TABLE run_followup (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        turn_id TEXT NOT NULL UNIQUE REFERENCES turn(id),
        seq_in_run INTEGER NOT NULL CHECK (seq_in_run > 0),
        state TEXT NOT NULL CHECK (state IN (
            'queued', 'accepted_waiting_boundary', 'adopted', 'unconsumed', 'cancelled', 'unsupported'
        )),
        adopted_at_event_seq INTEGER CHECK (adopted_at_event_seq IS NULL OR adopted_at_event_seq > 0),
        reason TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        UNIQUE (run_id, seq_in_run),
        CHECK ((state = 'adopted') = (adopted_at_event_seq IS NOT NULL)),
        CHECK (updated_at >= created_at)
    ) STRICT;
    CREATE INDEX run_followup_run_seq ON run_followup(run_id, seq_in_run);
", "
    -- 票 174：单作业专属监督器拓扑、background_job 1:N 历次实例历史、持久化独立作业授权与进程组挂起时间（Schema v60 → v61）。
    -- 非空旧库全部历史作业保守标为 read_only_verified = 0（可写），保留原实例与来源 Run 关联，无循环外键。
    ALTER TABLE terminal_instance ADD COLUMN suspended_at INTEGER;

    CREATE TABLE background_job_grant (
        id TEXT PRIMARY KEY,
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        execution_grant TEXT NOT NULL CHECK (json_valid(execution_grant)),
        access_sources TEXT NOT NULL CHECK (json_valid(access_sources)),
        write_scope_json TEXT NOT NULL CHECK (json_valid(write_scope_json)),
        read_only_verified INTEGER NOT NULL DEFAULT 0 CHECK (read_only_verified IN (0, 1)),
        grant_expires_at INTEGER,
        created_at INTEGER NOT NULL,
        revoked_at INTEGER,
        revoke_reason TEXT
    ) STRICT;
    CREATE INDEX background_job_grant_workspace ON background_job_grant(workspace_id);

    DROP VIEW IF EXISTS recovery_process_release_fact;
    DROP VIEW IF EXISTS recovery_process_release;
    DROP VIEW IF EXISTS recovery_process_current;
    DROP VIEW IF EXISTS recovery_process_source;

    CREATE TABLE background_job_v61 (
        id TEXT PRIMARY KEY,
        current_instance_id TEXT NOT NULL UNIQUE REFERENCES terminal_instance(id),
        source_run_id TEXT REFERENCES run(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        grant_id TEXT NOT NULL REFERENCES background_job_grant(id),
        command_json TEXT NOT NULL CHECK (json_valid(command_json)),
        cwd TEXT NOT NULL,
        execution_grant TEXT NOT NULL CHECK (json_valid(execution_grant)),
        access_sources TEXT NOT NULL CHECK (json_valid(access_sources)),
        write_scope_json TEXT NOT NULL CHECK (json_valid(write_scope_json)),
        read_only_verified INTEGER NOT NULL DEFAULT 0 CHECK (read_only_verified IN (0, 1)),
        grant_expires_at INTEGER,
        handed_over_at INTEGER NOT NULL
    ) STRICT;

    INSERT INTO background_job_grant (
        id, workspace_id, execution_grant, access_sources, write_scope_json,
        read_only_verified, grant_expires_at, created_at, revoked_at, revoke_reason
    )
    SELECT
        'grant-' || j.id,
        s.workspace_id,
        CASE WHEN json_valid(j.execution_grant) THEN j.execution_grant ELSE '{}' END,
        CASE WHEN json_valid(j.access_sources) THEN j.access_sources ELSE '[]' END,
        json_object(
            'workspaceId', s.workspace_id,
            'rootPath', w.root_path,
            'extraWritablePaths', json('[]'),
            'gitMetadataPaths', json('[]')
        ),
        0,
        NULL,
        j.handed_over_at,
        NULL,
        NULL
    FROM background_job j
    JOIN terminal_instance i ON i.id = j.instance_id
    JOIN terminal_session s ON s.id = i.session_id
    JOIN workspace w ON w.id = s.workspace_id;

    INSERT INTO background_job_v61 (
        id, current_instance_id, source_run_id, workspace_id, grant_id,
        command_json, cwd, execution_grant, access_sources, write_scope_json,
        read_only_verified, grant_expires_at, handed_over_at
    )
    SELECT
        j.id,
        j.instance_id,
        j.source_run_id,
        s.workspace_id,
        'grant-' || j.id,
        json_object(
            'kind', 'shell',
            'script', s.command,
            'pty', json(CASE WHEN s.pty <> 0 THEN 'true' ELSE 'false' END),
            'servicePort', s.service_port
        ),
        w.root_path,
        CASE WHEN json_valid(j.execution_grant) THEN j.execution_grant ELSE '{}' END,
        CASE WHEN json_valid(j.access_sources) THEN j.access_sources ELSE '[]' END,
        json_object(
            'workspaceId', s.workspace_id,
            'rootPath', w.root_path,
            'extraWritablePaths', json('[]'),
            'gitMetadataPaths', json('[]')
        ),
        0,
        NULL,
        j.handed_over_at
    FROM background_job j
    JOIN terminal_instance i ON i.id = j.instance_id
    JOIN terminal_session s ON s.id = i.session_id
    JOIN workspace w ON w.id = s.workspace_id;

    DROP TABLE background_job;
    ALTER TABLE background_job_v61 RENAME TO background_job;
    CREATE INDEX background_job_workspace ON background_job(workspace_id);
    CREATE INDEX background_job_source_run ON background_job(source_run_id) WHERE source_run_id IS NOT NULL;

    CREATE TABLE background_job_instance (
        job_id TEXT NOT NULL REFERENCES background_job(id),
        instance_id TEXT NOT NULL UNIQUE REFERENCES terminal_instance(id),
        seq INTEGER NOT NULL CHECK (seq > 0),
        attached_at INTEGER NOT NULL,
        PRIMARY KEY (job_id, seq)
    ) STRICT;
    CREATE INDEX background_job_instance_job ON background_job_instance(job_id);

    INSERT INTO background_job_instance (job_id, instance_id, seq, attached_at)
    SELECT id, current_instance_id, 1, handed_over_at FROM background_job;

    CREATE VIEW recovery_process_source AS
        SELECT 'toolCall' AS kind, c.id AS holder_id, c.run_id, NULL AS session_id,
               c.command, c.workspace_root, c.process_leader, c.process_started, c.collection,
               c.ended_at, c.handed_over_at, c.requested_at AS registered_at, r.ended_at AS run_ended_at,
               (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL) AS handed_over
        FROM tool_call c JOIN run r ON r.id = c.run_id
        UNION ALL
        SELECT 'instance', i.id, coalesce(j.source_run_id, i.run_id), i.session_id,
               s.command, w.root_path, i.process_leader, i.process_started, i.collection,
               i.ended_at, i.started_at, i.started_at, r.ended_at, 1
        FROM terminal_instance i JOIN terminal_session s ON s.id = i.session_id
        JOIN workspace w ON w.id = s.workspace_id
        LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
        LEFT JOIN background_job j ON j.id = bji.job_id
        JOIN run r ON r.id = coalesce(j.source_run_id, i.run_id);
    CREATE VIEW recovery_process_current AS
        SELECT *, json_object('run_id', run_id, 'session_id', session_id,
                   'command', command, 'workspace_root', workspace_root,
                   'process_leader', process_leader, 'process_started', process_started,
                   'collection', collection, 'ended_at', ended_at, 'handed_over_at', handed_over_at,
                   'registered_at', registered_at, 'run_ended_at', run_ended_at) AS binding,
               (run_ended_at IS NOT NULL AND ended_at IS NOT NULL AND handed_over
                 AND (process_leader IS NULL OR process_started IS NULL)
                 AND json_extract(collection, '$.state') = 'pending') AS eligible
        FROM recovery_process_source;
    CREATE VIEW recovery_process_release AS
        SELECT p.kind, p.holder_id FROM process_recovery p
        JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL AND c.eligible AND c.binding = p.binding;
    CREATE VIEW recovery_process_release_fact AS
        SELECT p.kind, p.holder_id,
               json_object('confirmedAt', p.confirmed_at, 'note', p.note, 'applies',
                 json(CASE WHEN c.eligible AND c.binding = p.binding THEN 'true' ELSE 'false' END)) AS fact
        FROM process_recovery p LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL;
", "
    -- 票 176：后台作业崩溃脱离存续状态、两段式 token 轮换摘要、监督器身份与开机标识（严禁在 core.db 存明文 token），
    -- 以及独立后台作业（source_run_id = NULL）与 PID 复用不可核实实例的逐实例人工释放视图扩展。
    ALTER TABLE background_job ADD COLUMN detach_stage TEXT NOT NULL DEFAULT 'none'
        CHECK (detach_stage IN ('none', 'staged', 'armed', 'quit_disarmed'));
    ALTER TABLE background_job ADD COLUMN detached_socket TEXT;
    ALTER TABLE background_job ADD COLUMN reattach_token_sha256 TEXT;
    ALTER TABLE background_job ADD COLUMN pending_token_sha256 TEXT;
    ALTER TABLE background_job ADD COLUMN token_generation INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE background_job ADD COLUMN pending_tx_id TEXT;
    ALTER TABLE background_job ADD COLUMN supervisor_pid INTEGER;
    ALTER TABLE background_job ADD COLUMN supervisor_started_micros INTEGER;
    ALTER TABLE background_job ADD COLUMN boot_id TEXT;
    ALTER TABLE background_job ADD COLUMN reattached_at INTEGER;
    ALTER TABLE terminal_instance ADD COLUMN recovery_unverified INTEGER NOT NULL DEFAULT 0
        CHECK (recovery_unverified IN (0, 1));

    DROP VIEW IF EXISTS recovery_process_release_fact;
    DROP VIEW IF EXISTS recovery_process_release;
    DROP VIEW IF EXISTS recovery_process_current;
    DROP VIEW IF EXISTS recovery_process_source;

    CREATE VIEW recovery_process_source AS
        SELECT 'toolCall' AS kind, c.id AS holder_id, c.run_id, NULL AS session_id, NULL AS job_id,
               c.command, c.workspace_root, c.process_leader, c.process_started, c.collection,
               c.ended_at, c.handed_over_at, c.requested_at AS registered_at, r.ended_at AS run_ended_at,
               (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL) AS handed_over,
               0 AS recovery_unverified
        FROM tool_call c JOIN run r ON r.id = c.run_id
        UNION ALL
        SELECT 'instance', i.id, coalesce(j.source_run_id, i.run_id), i.session_id, j.id,
               s.command, w.root_path, i.process_leader, i.process_started, i.collection,
               i.ended_at, i.started_at, i.started_at, r.ended_at, 1,
               i.recovery_unverified
        FROM terminal_instance i JOIN terminal_session s ON s.id = i.session_id
        JOIN workspace w ON w.id = s.workspace_id
        LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
        LEFT JOIN background_job j ON j.id = bji.job_id
        LEFT JOIN run r ON r.id = coalesce(j.source_run_id, i.run_id)
        WHERE j.id IS NOT NULL OR i.run_id IS NOT NULL;
    CREATE VIEW recovery_process_current AS
        SELECT *, json_object('run_id', run_id, 'session_id', session_id,
                   'command', command, 'workspace_root', workspace_root,
                   'process_leader', process_leader, 'process_started', process_started,
                   'collection', collection, 'ended_at', ended_at, 'handed_over_at', handed_over_at,
                   'registered_at', registered_at, 'run_ended_at', run_ended_at) AS binding,
               ((run_id IS NULL OR run_ended_at IS NOT NULL) AND ended_at IS NOT NULL AND handed_over
                 AND (process_leader IS NULL OR process_started IS NULL OR recovery_unverified <> 0)
                 AND json_extract(collection, '$.state') = 'pending') AS eligible
        FROM recovery_process_source;
    CREATE VIEW recovery_process_release AS
        SELECT p.kind, p.holder_id FROM process_recovery p
        JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL AND c.eligible AND c.binding = p.binding;
    CREATE VIEW recovery_process_release_fact AS
        SELECT p.kind, p.holder_id,
               json_object('confirmedAt', p.confirmed_at, 'note', p.note, 'applies',
                 json(CASE WHEN c.eligible AND c.binding = p.binding THEN 'true' ELSE 'false' END)) AS fact
        FROM process_recovery p LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
        WHERE p.confirmed_at IS NOT NULL;
"];

/// 本构建的核心库版本：迁移条数。
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// 运行中检测到核心库损坏并进入停写保护态时的统一拒绝提示（票 152、票 19 Q13）。
pub(crate) const STORE_CORRUPT_WRITE_HALT_MSG: &str =
    "核心库已检测到损坏并进入停写保护态，请重启并进入恢复页面";

/// 运行中核心库损坏停写闸门（票 152、票 19 Q13、D2）。
/// 单源持有停写状态与副作用钩子（中止维护作业、写 `corrupt:<pid>` 标记、记宿主日志、发 `EVENT_STORE_CORRUPTION`）。
/// 锁序约定：`state` 与 `hooks` 均为叶子锁，持锁期间绝不回调 `CoreStore`、`Lifecycle` 或外部闭包。
pub(crate) struct StoreCorruptionGate {
    area: Arc<AppDataArea>,
    state: Mutex<Option<CoreStoreCorruption>>,
    hooks: Mutex<CorruptionHooks>,
}

#[derive(Default)]
struct CorruptionHooks {
    maintenance: Option<tokio::task::AbortHandle>,
    notify: Option<crate::buffers::Notify>,
}

impl StoreCorruptionGate {
    pub(crate) fn new(area: Arc<AppDataArea>) -> Self {
        Self {
            area,
            state: Mutex::new(None),
            hooks: Mutex::new(CorruptionHooks::default()),
        }
    }

    pub(crate) fn attach_runtime(
        &self,
        maintenance: tokio::task::AbortHandle,
        notify: crate::buffers::Notify,
    ) {
        {
            let mut hooks = crate::shared::unpoisoned(&self.hooks);
            hooks.maintenance = Some(maintenance);
            hooks.notify = Some(notify);
        }
        // 若在挂载前已触发损坏停写，立即中止刚启动的维护作业并通知前端。
        if let Some(existing) = self.status() {
            let (maintenance, notify) = {
                let mut hooks = crate::shared::unpoisoned(&self.hooks);
                (hooks.maintenance.take(), hooks.notify.clone())
            };
            if let Some(handle) = maintenance {
                handle.abort();
            }
            if let Some(notify) = notify {
                notify(crate::run_manager::UiEvent::StoreCorruption(existing));
            }
        }
    }

    pub(crate) fn status(&self) -> Option<CoreStoreCorruption> {
        crate::shared::unpoisoned(&self.state).clone()
    }

    pub(crate) fn is_halted(&self) -> bool {
        crate::shared::unpoisoned(&self.state).is_some()
    }

    /// 首次触发时置位停写状态并执行全部停写副作用（幂等：重复触发保留首次记录，不刷屏日志或事件）。
    pub(crate) fn trip(
        &self,
        findings: Vec<String>,
        source: StoreCorruptionSource,
    ) -> CoreStoreCorruption {
        let findings = if findings.is_empty() {
            vec!["核心库完整性异常".into()]
        } else {
            findings
        };
        let corruption = {
            let mut guard = crate::shared::unpoisoned(&self.state);
            if let Some(existing) = guard.as_ref() {
                return existing.clone();
            }
            let created = CoreStoreCorruption {
                source,
                findings,
                detected_at: crate::shared::now_millis(),
            };
            *guard = Some(created.clone());
            created
        };
        let (maintenance, notify) = {
            let mut hooks = crate::shared::unpoisoned(&self.hooks);
            (hooks.maintenance.take(), hooks.notify.clone())
        };
        if let Some(handle) = maintenance {
            handle.abort();
        }
        if let Err(error) = self.area.mark_corrupt_exit() {
            eprintln!("[durio] {error}");
        }
        let record = serde_json::json!({
            "at": corruption.detected_at,
            "event": "store-corruption-halt",
            "source": corruption.source,
            "findings": corruption.findings,
        });
        if let Err(problem) = crate::host::append_host_log(&self.area, record) {
            eprintln!("[durio] {problem}");
        }
        if let Some(notify) = notify {
            notify(crate::run_manager::UiEvent::StoreCorruption(
                corruption.clone(),
            ));
        }
        corruption
    }

    /// 若 `err` 属于 `SQLITE_CORRUPT` 或 `SQLITE_NOTADB`，立即触发运行中损坏停写闸门并返回 `true`。
    pub(crate) fn observe_error(&self, err: &rusqlite::Error) -> bool {
        if CoreStore::is_corruption_error(err) {
            self.trip(vec![err.to_string()], StoreCorruptionSource::Runtime);
            true
        } else {
            false
        }
    }
}

/// 独立只读 `core.db` 连接的统一损坏观测封装（票 152）：
/// `CleanupSnapshot`、`TraceSnapshot`、`Host::search_history` 与 `Host::create_full_backup`
/// 共用同一套只读打开、`busy_timeout`、错误观测与 `Drop` 兜底检查，确保任一只读连接命中
/// `SQLITE_CORRUPT`／`SQLITE_NOTADB`（或快照 `quick_check` 异常）都立刻触发 `StoreCorruptionGate`。
pub(crate) struct ObservedReadOnlyConn {
    conn: Connection,
    corruption: Option<Arc<StoreCorruptionGate>>,
}

impl ObservedReadOnlyConn {
    pub(crate) fn open(
        path: &Path,
        corruption: Option<Arc<StoreCorruptionGate>>,
    ) -> rusqlite::Result<Self> {
        let gate = corruption.as_deref();
        let observe_open = |err: rusqlite::Error| {
            if let Some(gate) = gate {
                gate.observe_error(&err);
            }
            err
        };
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(observe_open)?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(observe_open)?;
        Ok(Self { conn, corruption })
    }

    pub(crate) fn observe<T>(&self, res: rusqlite::Result<T>) -> rusqlite::Result<T> {
        if let Err(ref err) = res
            && let Some(gate) = self.corruption.as_deref()
        {
            gate.observe_error(err);
        }
        res
    }

    pub(crate) fn report_findings(&self, findings: Vec<String>) {
        if let Some(gate) = self.corruption.as_deref() {
            gate.trip(findings, StoreCorruptionSource::Runtime);
        }
    }
}

impl std::ops::Deref for ObservedReadOnlyConn {
    type Target = Connection;

    fn deref(&self) -> &Self::Target {
        &self.conn
    }
}

impl Drop for ObservedReadOnlyConn {
    fn drop(&mut self) {
        if let Some(gate) = self.corruption.as_deref()
            && let Some(msg) = read_corruption_err(&self.conn)
        {
            gate.trip(vec![msg], StoreCorruptionSource::Runtime);
        }
    }
}

/// 读取 SQLite 连接上最近一次错误码；仅当主错误码为 `SQLITE_CORRUPT` 或 `SQLITE_NOTADB` 时返回错误描述。
pub(in crate::store) fn read_corruption_err(conn: &Connection) -> Option<String> {
    // SAFETY: `conn.handle()` 返回当前 `rusqlite::Connection` 持有的有效 `sqlite3*` 句柄；
    // `sqlite3_errcode` / `sqlite3_errmsg` 在持锁连接上只读查询最近一次错误并立即拷贝为 `String`。
    unsafe {
        let handle = conn.handle();
        let primary = rusqlite::ffi::sqlite3_errcode(handle) & 0xFF;
        if primary == rusqlite::ffi::SQLITE_CORRUPT || primary == rusqlite::ffi::SQLITE_NOTADB {
            let msg_ptr = rusqlite::ffi::sqlite3_errmsg(handle);
            let msg = if msg_ptr.is_null() {
                format!("SQLite corruption error code {primary}")
            } else {
                std::ffi::CStr::from_ptr(msg_ptr)
                    .to_string_lossy()
                    .into_owned()
            };
            Some(msg)
        } else {
            None
        }
    }
}

/// 在事务回滚或语句释放冲掉连接错误状态前，捕获当前连接上的 `(extended_code, os_errno)`（票 171）。
fn capture_conn_errno(conn: &Connection, slot: &Mutex<Option<(i32, i32)>>) -> Option<i32> {
    // SAFETY: `conn.handle()` 是有效 `sqlite3*` 句柄；只读读取最近扩展错误码与 OS errno。
    let extended = unsafe { rusqlite::ffi::sqlite3_extended_errcode(conn.handle()) };
    let errno = sqlite_system_errno(conn);
    if let Some(code) = errno {
        *crate::shared::unpoisoned(slot) = Some((extended, code));
    }
    errno
}

/// 包装 `rusqlite::Statement`：透传所有语句查询／执行方法，同时在语句释放时检查是否因
/// `SQLITE_CORRUPT` / `SQLITE_NOTADB` 或 `SQLITE_FULL` / `ENOSPC` 失败并自动触发对应门禁。
pub(in crate::store) struct CheckedStatement<'a> {
    stmt: Option<rusqlite::Statement<'a>>,
    conn: &'a Connection,
    corruption: &'a StoreCorruptionGate,
    storage_full: &'a StorageFullGate,
    last_sqlite_errno: &'a Mutex<Option<(i32, i32)>>,
}

impl<'a> std::ops::Deref for CheckedStatement<'a> {
    type Target = rusqlite::Statement<'a>;

    fn deref(&self) -> &Self::Target {
        self.stmt.as_ref().expect("语句尚未释放")
    }
}

impl std::ops::DerefMut for CheckedStatement<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.stmt.as_mut().expect("语句尚未释放")
    }
}

impl Drop for CheckedStatement<'_> {
    fn drop(&mut self) {
        let before = read_corruption_err(self.conn);
        let before_full = read_sqlite_disk_full(self.conn);
        let _ = capture_conn_errno(self.conn, self.last_sqlite_errno);
        drop(self.stmt.take());
        let corruption_msg = before.or_else(|| read_corruption_err(self.conn));
        if let Some(msg) = corruption_msg {
            let _ = self.conn.pragma_update(None, "query_only", true);
            self.corruption
                .trip(vec![msg], StoreCorruptionSource::Runtime);
        } else if let Some((source, msg)) = before_full.or_else(|| read_sqlite_disk_full(self.conn))
        {
            self.storage_full.record_disk_full(
                source,
                self.storage_full.app_data_root(),
                durio_protocol::app::StorageVolumeRole::AppData,
                format!("核心库语句执行失败：{msg}"),
            );
        }
    }
}

/// 包装 `rusqlite::Connection`：一旦 `StoreCorruptionGate` 置位即拒绝所有新写入（并启用 `PRAGMA query_only = ON`），
/// 同时在任意 SQLite 操作命中 `SQLITE_CORRUPT` / `SQLITE_NOTADB` 时立即触发损坏停写闸门，
/// 命中 `SQLITE_FULL` / `ENOSPC` 时立即触发 `StorageFullGate`（绝不误判为损坏）。
pub(in crate::store) struct CheckedConn {
    inner: Connection,
    corruption: Arc<StoreCorruptionGate>,
    storage_full: Arc<StorageFullGate>,
    last_sqlite_errno: Arc<Mutex<Option<(i32, i32)>>>,
}

impl CheckedConn {
    fn new(
        inner: Connection,
        corruption: Arc<StoreCorruptionGate>,
        storage_full: Arc<StorageFullGate>,
    ) -> Self {
        Self {
            inner,
            corruption,
            storage_full,
            last_sqlite_errno: Arc::new(Mutex::new(None)),
        }
    }

    fn clear_last_errno(&self) {
        *crate::shared::unpoisoned(&self.last_sqlite_errno) = None;
    }

    fn captured_or_live_errno(&self, err: &rusqlite::Error) -> Option<i32> {
        let target_ext = err.sqlite_error().map(|e| e.extended_code)?;
        if let Some((ext, code)) = *crate::shared::unpoisoned(&self.last_sqlite_errno)
            && ext == target_ext
        {
            return Some(code);
        }
        // SAFETY: `self.inner.handle()` 是有效 `sqlite3*` 句柄；只读核对最近扩展错误码与 OS errno。
        let live_ext = unsafe { rusqlite::ffi::sqlite3_extended_errcode(self.inner.handle()) };
        if live_ext == target_ext {
            return sqlite_system_errno(&self.inner);
        }
        None
    }

    fn halted_error() -> rusqlite::Error {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error {
                code: rusqlite::ErrorCode::ReadOnly,
                extended_code: rusqlite::ffi::SQLITE_READONLY,
            },
            Some(STORE_CORRUPT_WRITE_HALT_MSG.to_owned()),
        )
    }

    fn enter_read_only_halt(&self) {
        let _ = self.inner.pragma_update(None, "query_only", true);
    }

    fn ensure_writable(&self) -> rusqlite::Result<()> {
        if self.corruption.is_halted() {
            self.enter_read_only_halt();
            return Err(Self::halted_error());
        }
        Ok(())
    }

    fn observe_error(&self, err: &rusqlite::Error) {
        let os_errno = capture_conn_errno(&self.inner, &self.last_sqlite_errno);
        if self
            .storage_full
            .observe_sqlite_error_with_os(os_errno, err, "核心库操作失败")
            == StorageErrorKind::Corruption
        {
            self.enter_read_only_halt();
            self.corruption
                .trip(vec![err.to_string()], StoreCorruptionSource::Runtime);
        }
    }

    fn observe<T>(&self, res: rusqlite::Result<T>) -> rusqlite::Result<T> {
        match &res {
            Ok(_) => self.clear_last_errno(),
            Err(err) => self.observe_error(err),
        }
        res
    }

    pub(in crate::store) fn execute<P: rusqlite::Params>(
        &self,
        sql: &str,
        params: P,
    ) -> rusqlite::Result<usize> {
        self.ensure_writable()?;
        let res = self.inner.execute(sql, params);
        self.observe(res)
    }

    #[cfg(test)]
    pub(in crate::store) fn execute_batch(&self, sql: &str) -> rusqlite::Result<()> {
        self.ensure_writable()?;
        let res = self.inner.execute_batch(sql);
        self.observe(res)
    }

    pub(in crate::store) fn query_row<T, P, F>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> rusqlite::Result<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    {
        let res = self.inner.query_row(sql, params, f);
        self.observe(res)
    }

    pub(in crate::store) fn prepare(&self, sql: &str) -> rusqlite::Result<CheckedStatement<'_>> {
        let res = self.inner.prepare(sql);
        let stmt = self.observe(res)?;
        Ok(CheckedStatement {
            stmt: Some(stmt),
            conn: &self.inner,
            corruption: &self.corruption,
            storage_full: &self.storage_full,
            last_sqlite_errno: &self.last_sqlite_errno,
        })
    }

    pub(in crate::store) fn transaction(&mut self) -> rusqlite::Result<CheckedTransaction<'_>> {
        self.ensure_writable()?;
        let corruption = self.corruption.clone();
        let storage_full = self.storage_full.clone();
        let last_sqlite_errno = self.last_sqlite_errno.clone();
        // `CheckedConn::transaction` 持有 `&mut self`，静态保证无嵌套事务；使用
        // `unchecked_transaction(&self.inner)` 以便在 BEGIN 失败路径上立刻读取同一连接上的 `sqlite3_system_errno`。
        match self.inner.unchecked_transaction() {
            Ok(tx) => {
                self.clear_last_errno();
                Ok(CheckedTransaction {
                    tx: Some(tx),
                    corruption,
                    storage_full,
                    last_sqlite_errno,
                    committed: false,
                })
            }
            Err(err) => {
                let os_errno = capture_conn_errno(&self.inner, &last_sqlite_errno);
                if storage_full.observe_sqlite_error_with_os(os_errno, &err, "核心库开启事务失败")
                    == StorageErrorKind::Corruption
                {
                    self.enter_read_only_halt();
                    corruption.trip(vec![err.to_string()], StoreCorruptionSource::Runtime);
                }
                Err(err)
            }
        }
    }
}

impl std::ops::Deref for CheckedConn {
    type Target = Connection;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// 包装 `rusqlite::Transaction`：保持对 `&rusqlite::Transaction` 与 `&Connection` 的透明解引用，
/// 同时在语句失败、提交失败或事务回滚时按统一分类器分别触发 `StoreCorruptionGate` 或 `StorageFullGate`。
pub(in crate::store) struct CheckedTransaction<'a> {
    tx: Option<rusqlite::Transaction<'a>>,
    corruption: Arc<StoreCorruptionGate>,
    storage_full: Arc<StorageFullGate>,
    last_sqlite_errno: Arc<Mutex<Option<(i32, i32)>>>,
    committed: bool,
}

impl<'a> CheckedTransaction<'a> {
    fn inner(&self) -> &rusqlite::Transaction<'a> {
        self.tx.as_ref().expect("事务尚未结束")
    }

    fn observe<T>(&self, res: rusqlite::Result<T>) -> rusqlite::Result<T> {
        match &res {
            Ok(_) => *crate::shared::unpoisoned(&self.last_sqlite_errno) = None,
            Err(err) => {
                let os_errno = capture_conn_errno(self.inner(), &self.last_sqlite_errno);
                if self.storage_full.observe_sqlite_error_with_os(
                    os_errno,
                    err,
                    "核心库事务操作失败",
                ) == StorageErrorKind::Corruption
                {
                    let _ = self.inner().pragma_update(None, "query_only", true);
                    self.corruption
                        .trip(vec![err.to_string()], StoreCorruptionSource::Runtime);
                }
            }
        }
        res
    }

    pub(in crate::store) fn execute<P: rusqlite::Params>(
        &self,
        sql: &str,
        params: P,
    ) -> rusqlite::Result<usize> {
        let res = self.inner().execute(sql, params);
        self.observe(res)
    }

    pub(in crate::store) fn query_row<T, P, F>(
        &self,
        sql: &str,
        params: P,
        f: F,
    ) -> rusqlite::Result<T>
    where
        P: rusqlite::Params,
        F: FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    {
        let res = self.inner().query_row(sql, params, f);
        self.observe(res)
    }

    pub(in crate::store) fn prepare(&self, sql: &str) -> rusqlite::Result<CheckedStatement<'_>> {
        let res = self.inner().prepare(sql);
        let stmt = self.observe(res)?;
        Ok(CheckedStatement {
            stmt: Some(stmt),
            conn: self.inner(),
            corruption: &self.corruption,
            storage_full: &self.storage_full,
            last_sqlite_errno: &self.last_sqlite_errno,
        })
    }

    pub(in crate::store) fn commit(mut self) -> rusqlite::Result<()> {
        self.committed = true;
        let mut tx = self.tx.take().expect("事务尚未结束");
        let res = tx.execute_batch("COMMIT");
        match &res {
            Ok(()) => {
                *crate::shared::unpoisoned(&self.last_sqlite_errno) = None;
                tx.set_drop_behavior(rusqlite::DropBehavior::Ignore);
            }
            Err(err) => {
                let os_errno = capture_conn_errno(&tx, &self.last_sqlite_errno);
                if self.storage_full.observe_sqlite_error_with_os(
                    os_errno,
                    err,
                    "核心库提交事务失败",
                ) == StorageErrorKind::Corruption
                {
                    let _ = tx.pragma_update(None, "query_only", true);
                    self.corruption
                        .trip(vec![err.to_string()], StoreCorruptionSource::Runtime);
                }
            }
        }
        drop(tx);
        res
    }
}

impl<'a> std::ops::Deref for CheckedTransaction<'a> {
    type Target = rusqlite::Transaction<'a>;

    fn deref(&self) -> &Self::Target {
        self.inner()
    }
}

impl Drop for CheckedTransaction<'_> {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let Some(tx) = self.tx.take() else {
            return;
        };
        // 在 rusqlite::Transaction 回滚重置错误码之前读取底层连接最近一次 SQLite 错误码与 OS errno。
        let _ = capture_conn_errno(&tx, &self.last_sqlite_errno);
        let corruption_msg = read_corruption_err(&tx);
        let disk_full = read_sqlite_disk_full(&tx);
        if corruption_msg.is_some() {
            let _ = tx.pragma_update(None, "query_only", true);
        }
        drop(tx);
        if let Some(msg) = corruption_msg {
            self.corruption
                .trip(vec![msg], StoreCorruptionSource::Runtime);
        } else if let Some((source, msg)) = disk_full {
            self.storage_full.record_disk_full(
                source,
                self.storage_full.app_data_root(),
                durio_protocol::app::StorageVolumeRole::AppData,
                format!("核心库事务回滚：{msg}"),
            );
        }
    }
}

/// [`CoreStore::lock`] 返回的持锁守卫：释放锁时检查底层 SQLite 连接是否命中
/// `SQLITE_CORRUPT` / `SQLITE_NOTADB`，并在释放互斥锁后无锁触发停写保护（票 152）。
pub struct CoreStoreGuard<'a> {
    guard: Option<MutexGuard<'a, CoreStore>>,
}

impl std::ops::Deref for CoreStoreGuard<'_> {
    type Target = CoreStore;

    fn deref(&self) -> &Self::Target {
        self.guard.as_ref().expect("核心库锁守卫尚未释放")
    }
}

impl std::ops::DerefMut for CoreStoreGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard.as_mut().expect("核心库锁守卫尚未释放")
    }
}

impl Drop for CoreStoreGuard<'_> {
    fn drop(&mut self) {
        let Some(guard) = self.guard.take() else {
            return;
        };
        let tripped = if !guard.is_corrupt_halted() {
            read_corruption_err(&guard.conn.inner).map(|msg| {
                guard.enter_read_only_halt();
                (guard.corruption.clone(), msg)
            })
        } else {
            None
        };
        let disk_full = if tripped.is_none() {
            read_sqlite_disk_full(&guard.conn.inner)
                .map(|(source, msg)| (guard.storage_full.clone(), source, msg))
        } else {
            None
        };
        drop(guard);
        if let Some((corruption, msg)) = tripped {
            corruption.trip(vec![msg], StoreCorruptionSource::Runtime);
        } else if let Some((storage_full, source, msg)) = disk_full {
            storage_full.record_disk_full(
                source,
                storage_full.app_data_root(),
                durio_protocol::app::StorageVolumeRole::AppData,
                format!("核心库操作失败：{msg}"),
            );
        }
    }
}

pub struct CoreStore {
    conn: CheckedConn,
    corruption: Arc<StoreCorruptionGate>,
    storage_full: Arc<StorageFullGate>,
    quarantine: Arc<RevocationQuarantine>,
    /// 核心库连接存在期间，本进程一直持有应用数据区独占权（票 19 Q1）。
    _area: Arc<AppDataArea>,
}

impl CoreStore {
    /// 判断一次 SQLite 错误是否属于核心库结构损坏（`SQLITE_CORRUPT` 或 `SQLITE_NOTADB`）（票 152／171）。
    pub fn is_corruption_error(err: &rusqlite::Error) -> bool {
        classify_sqlite_error(err) == StorageErrorKind::Corruption
    }

    /// 打开核心库：新数据区建库；旧版本先保存迁移前快照再前向迁移；较新版本拒绝（票 19 Q11／Q13）。
    /// 成功时附带的结果总是 [`StoreStartup::Ready`]；失败时核心库保持打开前的内容，启动应被阻止。
    #[cfg(test)]
    pub fn open(area: Arc<AppDataArea>) -> Result<(Self, StoreStartup), StoreStartup> {
        Self::open_reporting(area, &|_| {})
    }

    /// 同 [`Self::open`]，需要迁移时先后回报保存快照与每一条迁移（票 117）。
    pub fn open_reporting(
        area: Arc<AppDataArea>,
        progress: &dyn Fn(MigrationProgress),
    ) -> Result<(Self, StoreStartup), StoreStartup> {
        Self::open_with(area, MIGRATIONS, progress)
    }

    #[cfg(test)]
    fn open_migrating(
        area: Arc<AppDataArea>,
        migrations: &[&str],
    ) -> Result<(Self, StoreStartup), StoreStartup> {
        Self::open_with(area, migrations, &|_| {})
    }

    fn open_with(
        area: Arc<AppDataArea>,
        migrations: &[&str],
        progress: &dyn Fn(MigrationProgress),
    ) -> Result<(Self, StoreStartup), StoreStartup> {
        let (conn, ready) = startup::open(&area, migrations, progress)?;
        let corruption = Arc::new(StoreCorruptionGate::new(area.clone()));
        let storage_full = Arc::new(StorageFullGate::new(area.clone()));
        let quarantine = Arc::new(RevocationQuarantine::load(area.clone()));
        Ok((
            Self {
                conn: CheckedConn::new(conn, corruption.clone(), storage_full.clone()),
                corruption,
                storage_full,
                quarantine,
                _area: area,
            },
            ready,
        ))
    }

    /// 核心库所属的应用数据区（票 145：Run 编排据此按 Workspace 分配 `providers.noindex/`）。
    pub fn area(&self) -> &Arc<AppDataArea> {
        &self._area
    }

    pub(crate) fn corruption(&self) -> Arc<StoreCorruptionGate> {
        self.corruption.clone()
    }

    pub(crate) fn storage_full(&self) -> Arc<StorageFullGate> {
        self.storage_full.clone()
    }

    /// 结合本连接失败前捕获（或当前活动）的 `sqlite3_system_errno` 观测核心库 SQLite 错误（票 171）：
    /// 确保 `SQLITE_IOERR_WRITE + ENOSPC` 在事务回滚后仍准确分类为 `DiskFull` 并触发 `StorageFullGate`。
    pub(crate) fn observe_sqlite_error(
        &self,
        err: &rusqlite::Error,
        context: &str,
    ) -> StorageErrorKind {
        let os_errno = self.conn.captured_or_live_errno(err);
        self.storage_full
            .observe_sqlite_error_with_os(os_errno, err, context)
    }

    #[cfg(test)]
    pub(crate) fn set_last_sqlite_errno_for_test(&self, extended_code: i32, os_errno: i32) {
        *crate::shared::unpoisoned(&self.conn.last_sqlite_errno) = Some((extended_code, os_errno));
    }

    pub(crate) fn quarantine(&self) -> Arc<RevocationQuarantine> {
        self.quarantine.clone()
    }

    pub(crate) fn is_corrupt_halted(&self) -> bool {
        self.corruption.is_halted()
    }

    pub(crate) fn enter_read_only_halt(&self) {
        self.conn.enter_read_only_halt();
    }

    /// 打开一份受 `StoreCorruptionGate` 统一观测的只读 WAL 读事务快照（供 `CleanupSnapshot` 与 `TraceSnapshot` 共用）。
    pub(in crate::store) fn open_read_only_snapshot(
        &self,
    ) -> rusqlite::Result<ObservedReadOnlyConn> {
        let path = self.conn.path().ok_or(rusqlite::Error::InvalidQuery)?;
        let conn = ObservedReadOnlyConn::open(Path::new(path), Some(self.corruption.clone()))
            .inspect_err(|_| {
                if self.corruption.is_halted() {
                    self.enter_read_only_halt();
                }
            })?;
        let started = conn.observe(conn.execute_batch("BEGIN")).and_then(|()| {
            // 轻量读取固定 WAL 读事务快照，不扫描 run 表。
            conn.observe(
                conn.query_row("SELECT id FROM run LIMIT 1", [], |r| r.get::<_, String>(0))
                    .optional(),
            )
        });
        if let Err(err) = started {
            if self.corruption.is_halted() {
                self.enter_read_only_halt();
            }
            return Err(err);
        }
        Ok(conn)
    }

    /// 关闭底层 `core.db` 文件句柄（替换为内存连接），供核心库移旁替换前释放文件描述符（票 151）。
    pub(crate) fn close_for_replacement(&mut self) -> rusqlite::Result<()> {
        self.conn = CheckedConn::new(
            Connection::open_in_memory()?,
            self.corruption.clone(),
            self.storage_full.clone(),
        );
        Ok(())
    }

    /// 工作台当前打开的 Workspace 及其登记时的目录身份（旧记录为 None）；还没有打开过时为 None。
    /// 兼容读取辅助：权威状态收敛至 `current_project`＋`project.active_workspace_id`（票 142），避免双写漂移。
    pub fn current_workspace(
        &self,
    ) -> rusqlite::Result<Option<(Workspace, Option<DirectoryIdentity>)>> {
        self.conn
            .query_row(
                "SELECT w.id, w.project_id, w.root_path, w.registered_at, w.root_volume, w.root_object
                 FROM current_project cp
                 JOIN project p ON p.id = cp.project_id
                 JOIN workspace w ON w.id = p.active_workspace_id
                 WHERE cp.id = 1 AND w.removed_at IS NULL",
                [],
                |row| Ok((workspace_row(row)?, recorded_identity(row, 4)?)),
            )
            .optional()
    }

    /// 某个 Workspace 登记的根目录与目录身份；没有这个 Workspace 时为 None。
    pub fn workspace_root(
        &self,
        workspace_id: &str,
    ) -> rusqlite::Result<Option<(String, Option<DirectoryIdentity>)>> {
        self.conn
            .query_row(
                "SELECT root_path, root_volume, root_object FROM workspace WHERE id = ?1",
                [workspace_id],
                |row| Ok((row.get(0)?, recorded_identity(row, 1)?)),
            )
            .optional()
    }

    /// 测试用：经与「打开文件夹」相同的核对登记目录并设为当前 Workspace（禁区按本机用户的主目录与本数据区）。
    #[cfg(test)]
    pub fn register_workspace(&mut self, input: &str) -> Result<Workspace, String> {
        let root = self.check_test_workspace(input)?;
        self.open_workspace(&root)
            .map(|opened| opened.workspace)
            .map_err(|e| e.to_string())
    }

    /// 测试用：在停于票 142 之前（v10–v51，含 `current_workspace` 与目录身份列）的旧核心库夹具中登记目录。
    #[cfg(test)]
    pub(in crate::store) fn register_legacy_workspace_for_test(
        &mut self,
        input: &str,
    ) -> Result<Workspace, String> {
        let root = self.check_test_workspace(input)?;
        let now = crate::shared::now_millis();
        let workspace = Workspace {
            id: uuid::Uuid::now_v7().to_string(),
            project_id: uuid::Uuid::now_v7().to_string(),
            root_path: root.path().to_owned(),
            registered_at: now,
        };
        let (volume, object) = identity_columns(root.identity());
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO project (id, created_at) VALUES (?1, ?2)",
            rusqlite::params![workspace.project_id, now],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at, root_volume, root_object)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                workspace.id,
                workspace.project_id,
                workspace.root_path,
                now,
                volume,
                object,
            ],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO current_workspace (id, workspace_id, opened_at) VALUES (1, ?1, ?2)
             ON CONFLICT (id) DO UPDATE SET workspace_id = excluded.workspace_id, opened_at = excluded.opened_at",
            rusqlite::params![workspace.id, now],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(workspace)
    }

    #[cfg(test)]
    fn check_test_workspace(&self, input: &str) -> Result<crate::workspace::WorkspaceRoot, String> {
        use durio_platform::Platform;
        let home = durio_platform::current()
            .user_home()
            .map_err(|e| e.to_string())?;
        let protected = crate::workspace::ProtectedDirs::new(&home, self._area.root());
        crate::workspace::check(std::path::Path::new(input), &protected)
            .map_err(|refused| format!("{refused:?}"))
    }

    /// 测试用的持久化故障注入接缝：在核心库上执行给定 SQL（例如让某类写入失败的触发器）。
    #[cfg(test)]
    pub fn inject_failure_for_test(&self, sql: &str) {
        self.conn.execute_batch(sql).unwrap();
    }

    /// 旧库升级夹具从当前空价格库构造旧版本时，先撤去票 75 的身份列并恢复原价格表。
    /// 只允许没有价格/汇率的测试夹具，不能把真实绑定价格降成旧名称规则。
    #[cfg(test)]
    pub(in crate::store) fn revert_service_price_identity_for_test(&self) {
        self.revert_user_process_recovery_for_test();
        assert_eq!(self.row_count_for_test("price_rule"), 0);
        assert_eq!(self.row_count_for_test("exchange_rate"), 0);
        self.inject_failure_for_test(
            "ALTER TABLE run DROP COLUMN model_service_id; DROP TABLE price_rule; DROP TABLE exchange_rate;",
        );
        let old = MIGRATIONS
            .iter()
            .find(|sql| sql.contains("-- 票 75：用户维护的参考价格规则与汇率"))
            .unwrap();
        self.inject_failure_for_test(old);
    }

    /// 旧库夹具往回拆表与列之前，先撤去票 130 的列与表、票 127 的批次列、票 129 的清理时刻与票 126 的引用列索引。
    #[cfg(test)]
    pub(in crate::store) fn revert_blob_reference_indexes_for_test(&self) {
        self.revert_trace_erasure_for_test();
        self.inject_failure_for_test("ALTER TABLE run DROP COLUMN content_cleared_at;");
        self.inject_failure_for_test(
            "ALTER TABLE change_batch DROP COLUMN pinned_at;
             ALTER TABLE change_batch DROP COLUMN checkpoint_cleared_at;",
        );
        self.inject_failure_for_test(
            "DROP INDEX attempt_request_blob; DROP INDEX attempt_response_blob;
             DROP INDEX checkpoint_entry_content_blob; DROP INDEX git_panel_operation_result_blob;
             DROP INDEX tool_call_output_blob; DROP INDEX tool_step_output_blob; DROP INDEX turn_prompt_blob;
             DROP INDEX turn_context_snapshot_blob; DROP INDEX verification_check_inputs_blob;
             DROP INDEX verification_confirmation_inputs_blob;",
        );
    }

    /// 撤去票 176 的脱离存续列、`terminal_instance.recovery_unverified` 与 v62 视图，恢复 v61 结构（只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_detached_jobs_v62_for_test(&self) {
        self.inject_failure_for_test(
            "PRAGMA defer_foreign_keys = ON;
             DROP VIEW IF EXISTS recovery_process_release_fact;
             DROP VIEW IF EXISTS recovery_process_release;
             DROP VIEW IF EXISTS recovery_process_current;
             DROP VIEW IF EXISTS recovery_process_source;
             CREATE TABLE background_job_v61_rev (
                 id TEXT PRIMARY KEY,
                 current_instance_id TEXT NOT NULL UNIQUE REFERENCES terminal_instance(id),
                 source_run_id TEXT REFERENCES run(id),
                 workspace_id TEXT NOT NULL REFERENCES workspace(id),
                 grant_id TEXT NOT NULL REFERENCES background_job_grant(id),
                 command_json TEXT NOT NULL CHECK (json_valid(command_json)),
                 cwd TEXT NOT NULL,
                 execution_grant TEXT NOT NULL CHECK (json_valid(execution_grant)),
                 access_sources TEXT NOT NULL CHECK (json_valid(access_sources)),
                 write_scope_json TEXT NOT NULL CHECK (json_valid(write_scope_json)),
                 read_only_verified INTEGER NOT NULL DEFAULT 0 CHECK (read_only_verified IN (0, 1)),
                 grant_expires_at INTEGER,
                 handed_over_at INTEGER NOT NULL
             ) STRICT;
             INSERT INTO background_job_v61_rev (
                 id, current_instance_id, source_run_id, workspace_id, grant_id,
                 command_json, cwd, execution_grant, access_sources, write_scope_json,
                 read_only_verified, grant_expires_at, handed_over_at
             )
             SELECT id, current_instance_id, source_run_id, workspace_id, grant_id,
                    command_json, cwd, execution_grant, access_sources, write_scope_json,
                    read_only_verified, grant_expires_at, handed_over_at
             FROM background_job;
             DROP TABLE background_job;
             ALTER TABLE background_job_v61_rev RENAME TO background_job;
             CREATE INDEX background_job_workspace ON background_job(workspace_id);
             CREATE INDEX background_job_source_run ON background_job(source_run_id) WHERE source_run_id IS NOT NULL;
             CREATE TABLE terminal_instance_v61_rev (
                 id TEXT PRIMARY KEY,
                 session_id TEXT NOT NULL REFERENCES terminal_session(id),
                 seq INTEGER NOT NULL CHECK (seq > 0),
                 execution_grant TEXT NOT NULL,
                 access_sources TEXT NOT NULL,
                 started_at INTEGER NOT NULL,
                 process_leader INTEGER,
                 process_started INTEGER,
                 stop_requested_at INTEGER,
                 stop_reason TEXT,
                 ended_at INTEGER,
                 end_state TEXT CHECK (end_state IS NULL OR end_state IN ('exited', 'startFailed', 'lost')),
                 exit_code INTEGER,
                 signal INTEGER,
                 detail TEXT,
                 collection TEXT,
                 service_address TEXT,
                 service_ready_at INTEGER,
                 run_id TEXT REFERENCES run(id),
                 suspended_at INTEGER,
                 UNIQUE (session_id, seq)
             ) STRICT;
             INSERT INTO terminal_instance_v61_rev (
                 id, session_id, seq, execution_grant, access_sources, started_at,
                 process_leader, process_started, stop_requested_at, stop_reason,
                 ended_at, end_state, exit_code, signal, detail, collection,
                 service_address, service_ready_at, run_id, suspended_at
             )
             SELECT id, session_id, seq, execution_grant, access_sources, started_at,
                    process_leader, process_started, stop_requested_at, stop_reason,
                    ended_at, end_state, exit_code, signal, detail, collection,
                    service_address, service_ready_at, run_id, suspended_at
             FROM terminal_instance;
             DROP TABLE terminal_instance;
             ALTER TABLE terminal_instance_v61_rev RENAME TO terminal_instance;
             CREATE VIEW recovery_process_source AS
                 SELECT 'toolCall' AS kind, c.id AS holder_id, c.run_id, NULL AS session_id,
                        c.command, c.workspace_root, c.process_leader, c.process_started, c.collection,
                        c.ended_at, c.handed_over_at, c.requested_at AS registered_at, r.ended_at AS run_ended_at,
                        (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL) AS handed_over
                 FROM tool_call c JOIN run r ON r.id = c.run_id
                 UNION ALL
                 SELECT 'instance', i.id, coalesce(j.source_run_id, i.run_id), i.session_id,
                        s.command, w.root_path, i.process_leader, i.process_started, i.collection,
                        i.ended_at, i.started_at, i.started_at, r.ended_at, 1
                 FROM terminal_instance i JOIN terminal_session s ON s.id = i.session_id
                 JOIN workspace w ON w.id = s.workspace_id
                 LEFT JOIN background_job_instance bji ON bji.instance_id = i.id
                 LEFT JOIN background_job j ON j.id = bji.job_id
                 JOIN run r ON r.id = coalesce(j.source_run_id, i.run_id);
             CREATE VIEW recovery_process_current AS
                 SELECT *, json_object('run_id', run_id, 'session_id', session_id,
                            'command', command, 'workspace_root', workspace_root,
                            'process_leader', process_leader, 'process_started', process_started,
                            'collection', collection, 'ended_at', ended_at, 'handed_over_at', handed_over_at,
                            'registered_at', registered_at, 'run_ended_at', run_ended_at) AS binding,
                        (run_ended_at IS NOT NULL AND ended_at IS NOT NULL AND handed_over
                          AND (process_leader IS NULL OR process_started IS NULL)
                          AND json_extract(collection, '$.state') = 'pending') AS eligible
                 FROM recovery_process_source;
             CREATE VIEW recovery_process_release AS
                 SELECT p.kind, p.holder_id FROM process_recovery p
                 JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
                 WHERE p.confirmed_at IS NOT NULL AND c.eligible AND c.binding = p.binding;
             CREATE VIEW recovery_process_release_fact AS
                 SELECT p.kind, p.holder_id,
                        json_object('confirmedAt', p.confirmed_at, 'note', p.note, 'applies',
                          json(CASE WHEN c.eligible AND c.binding = p.binding THEN 'true' ELSE 'false' END)) AS fact
                 FROM process_recovery p LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
                 WHERE p.confirmed_at IS NOT NULL;",
        );
    }

    /// 撤去票 174 的 1:N 后台作业授权与实例映射表及 `terminal_instance.suspended_at` 列，恢复 v60 `background_job` 结构与 4 张视图（只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_managed_jobs_v61_for_test(&self) {
        self.revert_detached_jobs_v62_for_test();
        assert_eq!(self.row_count_for_test("background_job_instance"), 0);
        assert_eq!(self.row_count_for_test("background_job"), 0);
        assert_eq!(self.row_count_for_test("background_job_grant"), 0);
        self.inject_failure_for_test(
            "DROP VIEW IF EXISTS recovery_process_release_fact;
             DROP VIEW IF EXISTS recovery_process_release;
             DROP VIEW IF EXISTS recovery_process_current;
             DROP VIEW IF EXISTS recovery_process_source;
             DROP TABLE IF EXISTS background_job_instance;
             DROP TABLE IF EXISTS background_job;
             DROP TABLE IF EXISTS background_job_grant;
             CREATE TABLE background_job (
                 id TEXT PRIMARY KEY,
                 instance_id TEXT NOT NULL UNIQUE REFERENCES terminal_instance(id),
                 source_run_id TEXT NOT NULL REFERENCES run(id),
                 execution_grant TEXT NOT NULL,
                 access_sources TEXT NOT NULL,
                 handed_over_at INTEGER NOT NULL
             ) STRICT;
             ALTER TABLE terminal_instance DROP COLUMN suspended_at;
             CREATE VIEW recovery_process_source AS
                 SELECT 'toolCall' AS kind, c.id AS holder_id, c.run_id, NULL AS session_id,
                        c.command, c.workspace_root, c.process_leader, c.process_started, c.collection,
                        c.ended_at, c.handed_over_at, c.requested_at AS registered_at, r.ended_at AS run_ended_at,
                        (c.handed_over_at IS NOT NULL OR c.process_leader IS NOT NULL) AS handed_over
                 FROM tool_call c JOIN run r ON r.id = c.run_id
                 UNION ALL
                 SELECT 'instance', i.id, coalesce(j.source_run_id, i.run_id), i.session_id,
                        s.command, w.root_path, i.process_leader, i.process_started, i.collection,
                        i.ended_at, i.started_at, i.started_at, r.ended_at, 1
                 FROM terminal_instance i JOIN terminal_session s ON s.id = i.session_id
                 JOIN workspace w ON w.id = s.workspace_id
                 LEFT JOIN background_job j ON j.instance_id = i.id
                 JOIN run r ON r.id = coalesce(j.source_run_id, i.run_id);
             CREATE VIEW recovery_process_current AS
                 SELECT *, json_object('run_id', run_id, 'session_id', session_id,
                            'command', command, 'workspace_root', workspace_root,
                            'process_leader', process_leader, 'process_started', process_started,
                            'collection', collection, 'ended_at', ended_at, 'handed_over_at', handed_over_at,
                            'registered_at', registered_at, 'run_ended_at', run_ended_at) AS binding,
                        (run_ended_at IS NOT NULL AND ended_at IS NOT NULL AND handed_over
                          AND (process_leader IS NULL OR process_started IS NULL)
                          AND json_extract(collection, '$.state') = 'pending') AS eligible
                 FROM recovery_process_source;
             CREATE VIEW recovery_process_release AS
                 SELECT p.kind, p.holder_id FROM process_recovery p
                 JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
                 WHERE p.confirmed_at IS NOT NULL AND c.eligible AND c.binding = p.binding;
             CREATE VIEW recovery_process_release_fact AS
                 SELECT p.kind, p.holder_id,
                        json_object('confirmedAt', p.confirmed_at, 'note', p.note, 'applies',
                          json(CASE WHEN c.eligible AND c.binding = p.binding THEN 'true' ELSE 'false' END)) AS fact
                 FROM process_recovery p LEFT JOIN recovery_process_current c ON c.kind = p.kind AND c.holder_id = p.holder_id
                 WHERE p.confirmed_at IS NOT NULL;",
        );
    }

    /// 撤去票 173 的并发设置、原子调度队列表与在途追加表（连同其后票 174 的作业结构；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_queue_and_followup_for_test(&self) {
        self.revert_managed_jobs_v61_for_test();
        assert_eq!(self.row_count_for_test("run_followup"), 0);
        assert_eq!(self.row_count_for_test("run_queue"), 0);
        self.inject_failure_for_test(
            "DROP TABLE IF EXISTS run_followup;
             DROP TABLE IF EXISTS run_queue;
             DROP TABLE IF EXISTS execution_settings;",
        );
    }

    /// 撤去票 172 的 `run_pause` 派发代次与写入归属列（连同其后票 173 的队列与追加表；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_pause_boundary_columns_for_test(&self) {
        self.revert_queue_and_followup_for_test();
        self.inject_failure_for_test(
            "ALTER TABLE run_pause DROP COLUMN dispatch_epoch;
             ALTER TABLE run_pause DROP COLUMN lease_hold_reason;
             ALTER TABLE run_pause DROP COLUMN lease_released_at;",
        );
    }

    /// 撤去票 159 的仓库克隆两段式耐久表（连同其后票 172 的 `run_pause` 扩展列；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_clone_operations_for_test(&self) {
        self.revert_pause_boundary_columns_for_test();
        assert_eq!(self.row_count_for_test("clone_operation"), 0);
        self.inject_failure_for_test("DROP TABLE IF EXISTS clone_operation;");
    }

    /// 撤去票 157 的全局替换与撤销检查点表（连同其后票 159 的克隆耐久表；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_replace_checkpoints_for_test(&self) {
        self.revert_clone_operations_for_test();
        assert_eq!(self.row_count_for_test("replace_undo_attempt"), 0);
        assert_eq!(self.row_count_for_test("replace_checkpoint_entry"), 0);
        assert_eq!(self.row_count_for_test("replace_operation"), 0);
        self.inject_failure_for_test(
            "DROP TABLE IF EXISTS replace_undo_attempt;
             DROP TABLE IF EXISTS replace_checkpoint_entry;
             DROP TABLE IF EXISTS replace_operation;",
        );
    }

    /// 撤去票 155 的全局指令表、Workspace 说明文件覆盖表与 `turn_context` 扩展（连同其后票 157 的替换检查点表；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_global_instructions_for_test(&self) {
        self.revert_replace_checkpoints_for_test();
        assert_eq!(self.row_count_for_test("global_instructions"), 0);
        assert_eq!(self.row_count_for_test("workspace_instruction_override"), 0);
        self.inject_failure_for_test(
            "DROP TABLE IF EXISTS workspace_instruction_override;
             DROP TABLE IF EXISTS global_instructions;
             CREATE TABLE turn_context_55 (
                 turn_id TEXT NOT NULL REFERENCES turn(id),
                 ordinal INTEGER NOT NULL CHECK (ordinal > 0),
                 role TEXT NOT NULL CHECK (role IN ('instructionFile', 'projectManifest', 'projectFacts', 'attachment')),
                 path TEXT,
                 start_line INTEGER,
                 end_line INTEGER,
                 sha256 TEXT,
                 size INTEGER,
                 state TEXT NOT NULL CHECK (state IN ('sent', 'read', 'notLoaded', 'absent', 'missing')),
                 snapshot_blob TEXT REFERENCES blob(id),
                 truncated INTEGER,
                 detail TEXT,
                 workspace_id TEXT REFERENCES workspace(id),
                 PRIMARY KEY (turn_id, ordinal),
                 CHECK ((state = 'sent') = (snapshot_blob IS NOT NULL)),
                 CHECK ((state = 'sent') = (truncated IS NOT NULL)),
                 CHECK ((state IN ('notLoaded', 'missing')) = (detail IS NOT NULL)),
                 CHECK ((sha256 IS NULL) = (size IS NULL)),
                 CHECK ((start_line IS NULL) = (end_line IS NULL))
             ) STRICT;
             INSERT INTO turn_context_55 (
                 rowid, turn_id, ordinal, role, path, start_line, end_line, sha256, size,
                 state, snapshot_blob, truncated, detail, workspace_id
             )
             SELECT rowid, turn_id, ordinal, role, path, start_line, end_line, sha256, size,
                    state, snapshot_blob, truncated, detail, workspace_id
             FROM turn_context
             ORDER BY rowid;
             DROP TABLE turn_context;
             ALTER TABLE turn_context_55 RENAME TO turn_context;
             CREATE INDEX turn_context_snapshot_blob ON turn_context(snapshot_blob);",
        );
    }

    /// 撤去票 153 的核心库 FTS5 索引表与同步触发器（连同其后票 155 的表与列；只用于旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_fts_for_test(&self) {
        self.revert_global_instructions_for_test();
        self.inject_failure_for_test(
            "DROP TRIGGER IF EXISTS fts_document_ai;
             DROP TRIGGER IF EXISTS fts_document_ad;
             DROP TRIGGER IF EXISTS fts_document_au;
             DROP TABLE IF EXISTS fts_index;
             DROP TABLE IF EXISTS fts_document;",
        );
    }

    /// 撤去票 148 的 Turn 上下文来源 Workspace 列（连同其后票 153 的 FTS5 表；只用于尚未记录跨 Workspace 上下文的旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_turn_context_workspace_for_test(&self) {
        self.revert_fts_for_test();
        self.inject_failure_for_test(
            "UPDATE turn_context SET workspace_id = NULL;
             ALTER TABLE turn_context DROP COLUMN workspace_id;",
        );
    }

    /// 撤去票 145 的重新定位连续性列（连同其后票 148 的 turn_context 列；只用于尚未发生重新定位的旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_workspace_relocation_for_test(&self) {
        self.revert_turn_context_workspace_for_test();
        self.inject_failure_for_test(
            "ALTER TABLE change_batch DROP COLUMN relocation_identity_broken;
             ALTER TABLE workspace DROP COLUMN identity_changed_at;
             ALTER TABLE workspace DROP COLUMN relocated_at;",
        );
    }

    /// 撤去票 142 的多项目迁移（连同其后票 145 的重新定位列）：恢复 `current_workspace` 表，移除 `current_project`、`project_tab_layout`、
    /// `run_project`、`file_save.workspace_id`、`history_gap.project_id` 与 `project`／`workspace` 新列，
    /// 并将 `workspace_root_object` 还原为非部分唯一索引（只用于单目录／无软移除的旧库升级测试夹具）。
    #[cfg(test)]
    pub(crate) fn revert_multi_project_for_test(&self) {
        self.revert_workspace_relocation_for_test();
        assert_eq!(self.row_count_for_test("project_tab_layout"), 0);
        self.inject_failure_for_test(
            "CREATE TABLE current_workspace (
                 id INTEGER PRIMARY KEY CHECK (id = 1),
                 workspace_id TEXT NOT NULL REFERENCES workspace(id),
                 opened_at INTEGER NOT NULL
             ) STRICT;
             INSERT INTO current_workspace (id, workspace_id, opened_at)
             SELECT 1, p.active_workspace_id, cp.opened_at
             FROM current_project cp
             JOIN project p ON p.id = cp.project_id
             WHERE cp.id = 1 AND p.active_workspace_id IS NOT NULL;
             DROP TABLE current_project;
             DROP TABLE project_tab_layout;
             DROP INDEX run_project;
             UPDATE history_gap SET project_id = NULL;
             ALTER TABLE history_gap DROP COLUMN project_id;
             UPDATE file_save SET workspace_id = NULL;
             ALTER TABLE file_save DROP COLUMN workspace_id;
             DROP INDEX workspace_root_object;
             CREATE UNIQUE INDEX workspace_root_object ON workspace (root_path, root_volume, root_object);
             ALTER TABLE workspace DROP COLUMN removed_at;
             ALTER TABLE workspace DROP COLUMN instructions_disabled;
             UPDATE project SET active_workspace_id = NULL;
             ALTER TABLE project DROP COLUMN active_workspace_id;
             ALTER TABLE project DROP COLUMN last_opened_at;
             ALTER TABLE project DROP COLUMN archived_at;
             ALTER TABLE project DROP COLUMN pinned_at;
             ALTER TABLE project DROP COLUMN name;",
        );
    }

    /// 撤去票 130 的迁移（连同其后评审修复 D-1 与票 142 的迁移）：历史缺口表、门控决定的清除标记，规则与计划回到原结构（只用于
    /// 没有清除过的库）。
    #[cfg(test)]
    pub(crate) fn revert_trace_erasure_for_test(&self) {
        self.revert_multi_project_for_test();
        assert_eq!(self.row_count_for_test("history_gap"), 0);
        // 评审修复 D-1 的列排在票 130 之后。
        self.inject_failure_for_test("ALTER TABLE checkpoint_restore DROP COLUMN settled_at;");
        self.inject_failure_for_test(
            "DROP TABLE history_gap;
             ALTER TABLE buffer_decision DROP COLUMN turn_erased_at;
             PRAGMA defer_foreign_keys = ON;
             CREATE TABLE workspace_rule_old AS SELECT id, workspace_id, path, action, purpose, approval_id,
                 saved_at, removed_at, disabled FROM workspace_rule;
             DROP TABLE workspace_rule;
             CREATE TABLE workspace_rule (
                 id INTEGER PRIMARY KEY,
                 workspace_id TEXT NOT NULL REFERENCES workspace(id),
                 path TEXT NOT NULL,
                 action TEXT NOT NULL CHECK (action IN ('read', 'write', 'listen')),
                 purpose TEXT NOT NULL,
                 approval_id TEXT NOT NULL REFERENCES approval(id),
                 saved_at INTEGER NOT NULL,
                 removed_at INTEGER,
                 disabled TEXT CHECK (disabled IN ('snapshotRestore'))
             ) STRICT;
             INSERT INTO workspace_rule SELECT * FROM workspace_rule_old;
             DROP TABLE workspace_rule_old;
             CREATE TABLE verification_plan_old AS SELECT rowid AS old_rowid, id, task_id, version, origin, turn_id,
                 item_key, reason, items, created_at FROM verification_plan;
             DROP TABLE verification_plan;
             CREATE TABLE verification_plan (
                 id TEXT PRIMARY KEY,
                 task_id TEXT NOT NULL REFERENCES task(id),
                 version INTEGER NOT NULL CHECK (version > 0),
                 origin TEXT NOT NULL CHECK (origin IN ('discovered', 'adjusted')),
                 turn_id TEXT REFERENCES turn(id),
                 item_key TEXT,
                 reason TEXT,
                 items TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 UNIQUE (task_id, version),
                 CHECK ((origin = 'discovered') = (turn_id IS NOT NULL)),
                 CHECK ((origin = 'adjusted') = (item_key IS NOT NULL)),
                 CHECK ((item_key IS NULL) = (reason IS NULL))
             ) STRICT;
             INSERT INTO verification_plan (rowid, id, task_id, version, origin, turn_id, item_key, reason, items,
                 created_at) SELECT * FROM verification_plan_old ORDER BY old_rowid;
             DROP TABLE verification_plan_old;",
        );
    }

    /// 旧 schema 夹具撤掉后追加的用户确认表/视图；只能用于尚未生成任何恢复/用户裁定的合成库。
    #[cfg(test)]
    pub(in crate::store) fn revert_user_process_recovery_for_test(&self) {
        assert_eq!(self.row_count_for_test("quit_completion"), 0);
        self.revert_blob_reference_indexes_for_test();
        self.inject_failure_for_test(
            "DROP TRIGGER run_turn_seq; DROP INDEX run_task_turn; DROP INDEX run_workspace;
             ALTER TABLE run DROP COLUMN turn_seq;
             ALTER TABLE workspace_rule DROP COLUMN disabled;
             DROP TABLE git_panel_operation;
             ALTER TABLE tool_call DROP COLUMN git_effects;
             ALTER TABLE code_checkpoint DROP COLUMN git_capture;
             ALTER TABLE attempt DROP COLUMN price_book_revision;
             ALTER TABLE exchange_rate DROP COLUMN price_book_revision;
             ALTER TABLE price_rule DROP COLUMN price_book_revision;
             DROP TABLE price_book_clock;
             ALTER TABLE attempt DROP COLUMN credential_version;",
        );
        self.inject_failure_for_test(
            "DROP TABLE quit_completion; ALTER TABLE checkpoint_entry DROP COLUMN object_identity;",
        );
        let exists: bool = self.conn.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'process_recovery')", [], |row| row.get(0)).unwrap();
        if exists {
            assert_eq!(self.row_count_for_test("process_recovery"), 0);
        }
        self.inject_failure_for_test("DROP VIEW IF EXISTS recovery_process_release_fact; DROP VIEW IF EXISTS recovery_process_release; DROP VIEW IF EXISTS recovery_process_current; DROP VIEW IF EXISTS recovery_process_source; DROP TABLE IF EXISTS process_recovery;");
    }

    /// 测试用：核心库里仍有哪些表的哪一列存着 `value`（逐表逐列精确比较）。
    #[cfg(test)]
    pub fn rows_holding_for_test(&self, value: &str) -> Vec<(String, String)> {
        let tables: Vec<String> = self
            .conn
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let mut found = vec![];
        for table in tables {
            let columns: Vec<String> = self
                .conn
                .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
                .unwrap()
                .query_map([], |r| r.get(0))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap();
            for column in columns {
                let held: bool = self
                    .conn
                    .query_row(
                        &format!(
                            "SELECT EXISTS (SELECT 1 FROM \"{table}\" WHERE \"{column}\" = ?1)"
                        ),
                        [value],
                        |r| r.get(0),
                    )
                    .unwrap();
                if held {
                    found.push((table.clone(), column));
                }
            }
        }
        found
    }

    /// 测试用：一张表的全部行（JSON，按 rowid）。
    #[cfg(test)]
    pub fn table_dump_for_test(&self, table: &str) -> String {
        let pairs = self
            .conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|c| {
                let c = c.unwrap();
                format!(
                    "'{c}', CASE typeof(\"{c}\") WHEN 'blob' THEN hex(\"{c}\") ELSE \"{c}\" END"
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        self.conn
            .query_row(
                &format!(
                    "SELECT coalesce(json_group_array(json(r)), '[]') FROM
                     (SELECT json_object({pairs}) AS r FROM \"{table}\" ORDER BY rowid)"
                ),
                [],
                |r| r.get(0),
            )
            .unwrap_or_else(|e| panic!("{table}: {e}"))
    }

    /// 测试用：某张表现有的行数。
    #[cfg(test)]
    pub fn row_count_for_test(&self, table: &str) -> i64 {
        self.conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    }

    /// 测试用：当前核心库 `PRAGMA user_version`。
    #[cfg(test)]
    pub fn schema_version_for_test(&self) -> u32 {
        self.conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    /// 测试用：`PRAGMA foreign_key_check` 返回的全部外键违例描述（空向量表示零违例）。
    #[cfg(test)]
    pub fn foreign_key_violations_for_test(&self) -> Vec<String> {
        let mut stmt = self.conn.prepare("PRAGMA foreign_key_check").unwrap();
        stmt.query_map([], |r| {
            let table: String = r.get(0)?;
            let rowid: Option<i64> = r.get(1)?;
            let parent: String = r.get(2)?;
            let fkid: i64 = r.get(3)?;
            Ok(format!("{table}(rowid={rowid:?}) -> {parent}#{fkid}"))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// 取得多处共享的核心库连接；持锁者曾 panic 时不再使用（可能停在写到一半的状态）。
    ///
    /// 返回的 [`CoreStoreGuard`] 在加锁时若已处于损坏停写态会立即激活 `PRAGMA query_only = ON`，
    /// 并在释放锁后检查是否命中 `SQLITE_CORRUPT` / `SQLITE_NOTADB`（覆盖直接接收 `&Connection` 的只读／写入辅助函数），
    /// 从而在零持锁状态下安全触发运行中损坏停写闸门（票 152）。
    pub fn lock(shared: &Mutex<Self>) -> Result<CoreStoreGuard<'_>, String> {
        let guard = shared
            .lock()
            .map_err(|_| "核心库连接不可用（锁已损坏）".to_owned())?;
        if guard.is_corrupt_halted() {
            guard.enter_read_only_halt();
        }
        Ok(CoreStoreGuard { guard: Some(guard) })
    }

    /// 全部已登记 Workspace，最近登记的在前。
    pub fn workspaces(&self) -> rusqlite::Result<Vec<Workspace>> {
        self.conn
            .prepare("SELECT id, project_id, root_path, registered_at FROM workspace ORDER BY rowid DESC")?
            .query_map([], workspace_row)?
            .collect()
    }

    /// 全部未软移除的已登记 Workspace（含已归档项目下的目录；供子 Workspace 边界保护使用，票 158）。
    pub fn active_workspaces(&self) -> rusqlite::Result<Vec<Workspace>> {
        self.conn
            .prepare(
                "SELECT id, project_id, root_path, registered_at
                 FROM workspace
                 WHERE removed_at IS NULL
                 ORDER BY rowid DESC",
            )?
            .query_map([], workspace_row)?
            .collect()
    }
}

fn workspace_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Workspace> {
    Ok(Workspace {
        id: row.get(0)?,
        project_id: row.get(1)?,
        root_path: row.get(2)?,
        registered_at: row.get(3)?,
    })
}

fn checkpoint_root(
    row: &rusqlite::Row<'_>,
    path: usize,
    identity: usize,
) -> rusqlite::Result<RegisteredRoot> {
    Ok(RegisteredRoot {
        path: row.get(path)?,
        identity: recorded_identity(row, identity)?,
    })
}

/// 目录身份在核心库中的两列。对象编号按位存进 SQLite 的有符号整数，读回时原样还原。
fn identity_columns(identity: DirectoryIdentity) -> ([u8; 16], i64) {
    (identity.volume, identity.object as i64)
}

/// 从第 `first` 列起读登记时的目录身份；旧记录两列都为 NULL。
fn recorded_identity(
    row: &rusqlite::Row<'_>,
    first: usize,
) -> rusqlite::Result<Option<DirectoryIdentity>> {
    let volume: Option<[u8; 16]> = row.get(first)?;
    let object: Option<i64> = row.get(first + 1)?;
    Ok(volume
        .zip(object)
        .map(|(volume, object)| DirectoryIdentity {
            volume,
            object: object as u64,
        }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// 取得数据区独占权并打开核心库。每个测试只取一次独占权；跨进程重启见 data_area 测试。
    fn open(dir: &Path) -> CoreStore {
        CoreStore::open(Arc::new(AppDataArea::acquire(dir).unwrap()))
            .unwrap()
            .0
    }

    fn path(p: &Path) -> &str {
        p.to_str().unwrap()
    }

    #[test]
    fn registered_workspace_reads_back_after_reopening_the_core_store() {
        let data = tempfile::tempdir().unwrap();
        let project_dir = tempfile::tempdir().unwrap();

        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());

        let registered = CoreStore::open(area.clone())
            .unwrap()
            .0
            .register_workspace(path(project_dir.path()))
            .unwrap(); // 第一个连接在此关闭
        let reopened = CoreStore::open(area).unwrap().0.workspaces().unwrap();

        assert_eq!(reopened, vec![registered.clone()]);
        assert_eq!(
            Path::new(&registered.root_path),
            project_dir.path().canonicalize().unwrap()
        );
        assert_ne!(registered.id, registered.project_id);
    }

    #[test]
    fn registering_the_same_directory_again_returns_the_original_workspace() {
        let data = tempfile::tempdir().unwrap();
        let project_dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(project_dir.path().join("sub")).unwrap();
        let mut store = open(data.path());

        let first = store.register_workspace(path(project_dir.path())).unwrap();
        let again = store
            .register_workspace(path(&project_dir.path().join("sub/..")))
            .unwrap();

        assert_eq!(again, first);
        assert_eq!(store.workspaces().unwrap(), vec![first]);
    }

    #[test]
    fn different_directories_get_their_own_project() {
        let data = tempfile::tempdir().unwrap();
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut store = open(data.path());

        let first = store.register_workspace(path(a.path())).unwrap();
        let second = store.register_workspace(path(b.path())).unwrap();

        assert_ne!(first.project_id, second.project_id);
        let listed: Vec<String> = store
            .workspaces()
            .unwrap()
            .into_iter()
            .map(|w| w.id)
            .collect();
        assert_eq!(listed, vec![second.id, first.id]);
    }

    #[test]
    fn core_store_uses_wal_with_full_sync() {
        let data = tempfile::tempdir().unwrap();
        let store = open(data.path());

        let mode: String = store
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        let sync: i64 = store
            .conn
            .query_row("PRAGMA synchronous", [], |r| r.get(0))
            .unwrap();
        assert_eq!((mode.as_str(), sync), ("wal", 2));
    }

    #[test]
    fn a_workspace_cannot_reference_a_missing_project() {
        let data = tempfile::tempdir().unwrap();
        let store = open(data.path());

        let orphan = store.conn.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'missing', '/x', 0)",
            [],
        );

        assert!(orphan.is_err());
    }

    #[test]
    fn the_current_project_is_a_single_row_naming_a_registered_project() {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let mut store = open(data.path());
        let registered = store.register_workspace(path(project.path())).unwrap();

        let dangling = store.conn.execute(
            "UPDATE current_project SET project_id = 'missing' WHERE id = 1",
            [],
        );
        let second = store.conn.execute(
            "INSERT INTO current_project (id, project_id, opened_at) VALUES (2, ?1, 0)",
            [&registered.project_id],
        );

        assert!(dangling.is_err(), "it names a registered project");
        assert!(second.is_err(), "there is at most one current project");
        assert_eq!(
            store
                .current_workspace()
                .unwrap()
                .map(|(current, _)| current),
            Some(registered)
        );
    }

    #[test]
    fn upgrading_a_version_7_core_store_keeps_its_workspaces_and_makes_none_current() {
        let data = tempfile::tempdir().unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..7] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 7).unwrap();
            conn.execute_batch(
                "INSERT INTO project VALUES ('p1', 1), ('p2', 2);
                 INSERT INTO workspace VALUES ('w1', 'p1', '/ws1', 1), ('w2', 'p2', '/ws2', 2);",
            )
            .unwrap();
        }

        // 两个登记的目录都已不存在，也都没有 Run；经宿主「打开文件夹」所在的 Workbench 查询。
        let home = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        let workbench = crate::workspace::Workbench::new(
            store.clone(),
            crate::workspace::ProtectedDirs::new(home.path(), area.root()),
        );
        let rows = || {
            let store = store.lock().unwrap();
            ["project", "workspace", "current_project", "run"].map(|t| store.row_count_for_test(t))
        };
        let before = rows();

        let listed = workbench.registrations().unwrap();

        let registered = |id: &str, project: &str, root: &str, at| Workspace {
            id: id.into(),
            project_id: project.into(),
            root_path: root.into(),
            registered_at: at,
        };
        assert_eq!(
            listed,
            vec![
                registered("w2", "p2", "/ws2", 2),
                registered("w1", "p1", "/ws1", 1)
            ],
            "the earlier registrations stay listed, most recent first"
        );
        assert_eq!(
            workbench.current().unwrap(),
            None,
            "the old store never recorded which folder was open, and listing does not pick one"
        );
        assert_eq!(rows(), before, "listing changes nothing");
        assert_eq!(before, [2, 2, 0, 0]);
    }

    #[test]
    fn upgrading_a_ticket_43_core_store_keeps_its_registered_workspace() {
        let data = tempfile::tempdir().unwrap();
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        {
            // 票 43 交付的核心库：只执行过第 1 条迁移，已登记一个 Workspace。
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute("INSERT INTO project (id, created_at) VALUES ('p', 1)", [])
                .unwrap();
            conn.execute(
                "INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'p', ?1, 1)",
                [root.to_str().unwrap()],
            )
            .unwrap();
        }

        let store = open(data.path());

        let version: usize = store
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len());
        assert!(MIGRATIONS.len() > 1);
        let kept = store.workspaces().unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].id.as_str(), kept[0].root_path.as_str()),
            ("w", root.to_str().unwrap())
        );
    }

    /// 票 54 之前的核心库没有工具链登记的事实：升级后既有记录不变，登记为空，不按此刻的 PATH 补造。
    #[test]
    fn upgrading_a_store_from_before_the_toolchain_keeps_its_records_and_registers_nothing() {
        let data = tempfile::tempdir().unwrap();
        // 第 11 条迁移是票 54 的工具链登记；其后还有票 53 的 Change Batch。
        let before = 10;
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..before] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", before).unwrap();
            conn.execute("INSERT INTO project VALUES ('p', 1)", [])
                .unwrap();
            conn.execute(
                "INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w', 'p', '/ws', 1)",
                [],
            )
            .unwrap();
        }

        let store = open(data.path());

        assert_eq!(store.toolchain().unwrap(), vec![]);
        let kept = store.workspaces().unwrap();
        assert_eq!(
            (kept.len(), kept[0].id.as_str(), kept[0].root_path.as_str()),
            (1, "w", "/ws")
        );
        assert_eq!(store.row_count_for_test("toolchain_resource"), 0);
    }

    /// 版本 8 的记录没有目录身份：升级后不按此刻路径上的目录补造，也就不能确认那里仍是原目录。
    #[tokio::test]
    async fn a_workspace_recorded_without_its_directory_identity_is_not_taken_as_the_folder_now_there()
     {
        use durio_protocol::app::{DirectoryProblem, DirectoryState, OpenWorkspace};
        let data = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let base = base.path().canonicalize().unwrap();
        let (home, project) = (base.join("home"), base.join("project"));
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(&project).unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..8] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 8).unwrap();
            conn.execute("INSERT INTO project VALUES ('p', 1)", [])
                .unwrap();
            conn.execute(
                "INSERT INTO workspace VALUES ('w', 'p', ?1, 1)",
                [project.to_str().unwrap()],
            )
            .unwrap();
            conn.execute("INSERT INTO current_workspace VALUES (1, 'w', 2)", [])
                .unwrap();
        }
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        let workbench = crate::workspace::Workbench::new(
            store.clone(),
            crate::workspace::ProtectedDirs::new(&home, area.root()),
        );

        let current = workbench.current().unwrap().unwrap();
        assert_eq!(
            current.workspace.id, "w",
            "the earlier record stays current"
        );
        assert_eq!(
            current.directory,
            DirectoryState::Unavailable {
                problem: DirectoryProblem::Unverified
            }
        );

        let chosen = project.clone();
        let reopened = workbench.open(async move { Ok(Some(chosen)) }).await;
        let OpenWorkspace::Opened { view, reused, .. } = reopened else {
            panic!("expected the folder to open: {reopened:?}");
        };
        assert!(!reused, "an unrecorded identity is never matched");
        assert_ne!(view.workspace.id, "w");
        assert_eq!(store.lock().unwrap().row_count_for_test("workspace"), 2);
    }

    /// 版本 9 记下的是对象编号与创建时间，没有卷：哪怕与此刻路径上的目录一致，也无法确认是同一个卷上的
    /// 同一个目录。升级只加列：原有两列、登记顺序、引用与当前项都保留，不补造卷。
    #[tokio::test]
    async fn upgrading_a_version_9_core_store_keeps_its_records_and_confirms_none_of_them() {
        use durio_protocol::app::{DirectoryProblem, DirectoryState, OpenWorkspace};
        use std::os::macos::fs::MetadataExt;
        let data = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let base = base.path().canonicalize().unwrap();
        let (home, project) = (base.join("home"), base.join("project"));
        std::fs::create_dir(&home).unwrap();
        std::fs::create_dir(&project).unwrap();
        let seen = std::fs::metadata(&project).unwrap();
        let v9 = (
            seen.st_ino() as i64,
            seen.st_birthtime() * 1_000_000_000 + seen.st_birthtime_nsec(),
        );
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..9] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 9).unwrap();
            conn.execute_batch(
                "INSERT INTO project VALUES ('p1', 1);
                 INSERT INTO project VALUES ('p2', 2);
                 INSERT INTO session VALUES ('s', 'p1', 3);",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO workspace VALUES ('w1', 'p1', ?1, 1, ?2, ?3)",
                rusqlite::params![project.to_str().unwrap(), v9.0, v9.1],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO workspace VALUES ('w2', 'p2', '/gone', 2, NULL, NULL)",
                [],
            )
            .unwrap();
            conn.execute_batch(
                "INSERT INTO task VALUES ('t', 'p1', 'w1', 's', 4);
                 INSERT INTO current_workspace VALUES (1, 'w1', 5);",
            )
            .unwrap();
        }
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        let workbench = crate::workspace::Workbench::new(
            store.clone(),
            crate::workspace::ProtectedDirs::new(&home, area.root()),
        );

        let ids = |list: Vec<Workspace>| list.into_iter().map(|w| w.id).collect::<Vec<_>>();
        assert_eq!(ids(workbench.registrations().unwrap()), ["w2", "w1"]);
        let current = workbench.current().unwrap().unwrap();
        assert_eq!(
            current.workspace.id, "w1",
            "the current record stays current"
        );
        assert_eq!(
            current.directory,
            DirectoryState::Unavailable {
                problem: DirectoryProblem::Unverified
            }
        );
        let chosen = project.clone();
        let reopened = workbench.open(async move { Ok(Some(chosen)) }).await;
        let OpenWorkspace::Opened { view, reused, .. } = reopened else {
            panic!("expected the folder to open: {reopened:?}");
        };
        assert!(!reused, "a record without its volume is never matched");
        assert_ne!(view.workspace.id, "w1");

        let store = store.lock().unwrap();
        let kept: (i64, i64, Option<Vec<u8>>, Option<i64>) = store
            .conn
            .query_row(
                "SELECT root_inode, root_born_ns, root_volume, root_object FROM workspace WHERE id = 'w1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            kept,
            (v9.0, v9.1, None, None),
            "what version 9 saw is kept, nothing is made up"
        );
        let task: String = store
            .conn
            .query_row("SELECT workspace_id FROM task WHERE id = 't'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(task, "w1");
        let version: usize = store
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, MIGRATIONS.len());
    }

    #[test]
    fn upgrading_a_version_2_core_store_keeps_its_runs_and_attempts() {
        let data = tempfile::tempdir().unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            conn.execute_batch(MIGRATIONS[0]).unwrap();
            conn.execute_batch(MIGRATIONS[1]).unwrap();
            conn.pragma_update(None, "user_version", 2).unwrap();
            conn.execute_batch(
                "INSERT INTO project VALUES ('p', 1);
                 INSERT INTO workspace VALUES ('w', 'p', '/ws', 1);
                 INSERT INTO session VALUES ('s', 'p', 1);
                 INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
                 INSERT INTO turn VALUES ('u', 's', 'hi', 1);
                 INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
                 INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                   agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                   upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
                   VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
                   'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'completed', 'reply', 1, 2);
                 INSERT INTO blob VALUES ('b', 2, 'application/json', 1);
                 INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1);
                 INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob,
                   recorded_at, usage_raw, usage_source, input_tokens, output_tokens, total_tokens)
                   VALUES ('at', 'q', 1, 'POST', '/responses', 'completed', 'b', 1, '{}', 'response.completed', 5, 3, 8);",
            )
            .unwrap();
        }

        let store = open(data.path());

        let detail = store.run_detail("r").unwrap().unwrap();
        assert_eq!(detail.run.output.as_deref(), Some("reply"));
        let usage = detail.model_requests[0].attempts[0]
            .usage
            .final_report
            .clone()
            .unwrap();
        assert_eq!(
            (usage.input_tokens, usage.output_tokens, usage.total_tokens),
            (Some(5), Some(3), Some(8))
        );
        let orphan_tokens = store.conn.execute(
            "UPDATE attempt SET usage_raw = NULL, usage_source = NULL WHERE id = 'at'",
            [],
        );
        assert!(
            orphan_tokens.is_err(),
            "token counts cannot outlive the reported usage"
        );
    }

    #[test]
    fn upgrading_a_version_3_core_store_keeps_final_usage_and_adds_an_empty_snapshot() {
        let data = tempfile::tempdir().unwrap();
        {
            let conn = Connection::open(data.path().join("core.db")).unwrap();
            for sql in &MIGRATIONS[..3] {
                conn.execute_batch(sql).unwrap();
            }
            conn.pragma_update(None, "user_version", 3).unwrap();
            conn.execute_batch(
                "INSERT INTO project VALUES ('p', 1);
                 INSERT INTO workspace VALUES ('w', 'p', '/ws', 1);
                 INSERT INTO session VALUES ('s', 'p', 1);
                 INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
                 INSERT INTO turn VALUES ('u', 's', 'hi', 1);
                 INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
                 INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                   agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                   upstream_base_url, relay_endpoint, status, failure_stage, status_detail, output, accepted_at, ended_at)
                   VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
                   'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'failed', 'model', 'cut', 'part', 1, 2);
                 INSERT INTO blob VALUES ('b', 2, 'application/json', 1);
                 INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1);
                 INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob,
                   recorded_at, usage_raw, usage_source, input_tokens, output_tokens, total_tokens)
                   VALUES ('at', 'q', 1, 'POST', '/responses', 'upstreamFailed', 'b', 1, '{}', 'response.failed', 5, 0, 5);",
            )
            .unwrap();
        }

        let store = open(data.path());

        let attempt = store.run_detail("r").unwrap().unwrap().model_requests[0].attempts[0].clone();
        assert_eq!(
            attempt.state,
            durio_protocol::app::AttemptState::UpstreamFailed
        );
        let kept = attempt.usage.final_report.unwrap();
        assert_eq!(
            (kept.source.as_str(), kept.input_tokens, kept.output_tokens),
            ("response.failed", Some(5), Some(0))
        );
        assert_eq!(attempt.usage.snapshot, None);
        let orphan_snapshot = store.conn.execute(
            "UPDATE attempt SET snapshot_output_tokens = 1 WHERE id = 'at'",
            [],
        );
        assert!(
            orphan_snapshot.is_err(),
            "snapshot counts cannot exist without the reported snapshot"
        );
    }

    /// 票 44 的 v4 核心库：一个已结束的 Run 与它的模型调用。
    fn version_4_store(data: &Path) {
        let conn = Connection::open(data.join("core.db")).unwrap();
        for sql in &MIGRATIONS[..4] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 4).unwrap();
        conn.execute_batch(
            "INSERT INTO project VALUES ('p', 1);
             INSERT INTO workspace VALUES ('w', 'p', '/ws', 1);
             INSERT INTO session VALUES ('s', 'p', 1);
             INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
             INSERT INTO turn VALUES ('u', 's', 'hi', 1);
             INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
               agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
               upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
               VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
               'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'completed', 'reply', 1, 2);
             INSERT INTO blob VALUES ('b', 2, 'application/json', 1);
             INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1);
             INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob, recorded_at)
               VALUES ('at', 'q', 1, 'POST', '/responses', 'completed', 'b', 1);",
        )
        .unwrap();
    }

    #[test]
    fn upgrading_a_version_4_core_store_keeps_its_runs_and_they_have_no_tool_calls() {
        let data = tempfile::tempdir().unwrap();
        version_4_store(data.path());

        let detail = open(data.path()).run_detail("r").unwrap().unwrap();

        assert_eq!(detail.run.output.as_deref(), Some("reply"));
        assert_eq!(detail.model_requests[0].attempts[0].id, "at");
        assert_eq!(
            detail.model_requests[0].source_tool_call_ids,
            Vec::<String>::new()
        );
        assert_eq!(detail.tool_calls, vec![]);
    }

    #[test]
    fn git_effects_migrate_without_backfill_and_all_states_survive_reopening() {
        use durio_protocol::git_effects::{GitEffect, ToolGitEffects};
        let data = tempfile::tempdir().unwrap();
        version_4_store(data.path());
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("ADD COLUMN git_effects"))
            .unwrap();
        {
            let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
            let old = CoreStore::open_migrating(area, &MIGRATIONS[..before])
                .unwrap()
                .0;
            old.conn.execute_batch("INSERT INTO tool_call_proposal VALUES ('r', 'old', 'q');
                INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root, executor, proposed_by, state, detail, requested_at, ended_at)
                VALUES ('old', 'r', 1, 'old', 'old', 'bash', 'true', '/ws', 'executionSupervisor', 'q', 'notStarted', 'old refusal', 1, 2);").unwrap();
        }
        let reopen = || {
            CoreStore::open(Arc::new(AppDataArea::reacquire(data.path()).unwrap()))
                .unwrap()
                .0
        };
        let expected = vec![
            None,
            Some(ToolGitEffects::Changed {
                effects: vec![GitEffect::NewCommit {
                    sha: "a".repeat(40),
                }],
                attribution_uncertain: false,
                started_at: 3,
                ended_at: 4,
            }),
            Some(ToolGitEffects::Unchanged {
                started_at: 5,
                ended_at: 6,
            }),
            Some(ToolGitEffects::NotCollected {
                detail: "派发前 HEAD 损坏".into(),
            }),
        ];
        {
            let mut store = reopen();
            assert_eq!(
                store.run_detail("r").unwrap().unwrap().tool_calls[0].git_effects,
                None
            );
            for (index, effect) in expected.iter().enumerate().skip(1) {
                let call = format!("new-{index}");
                store
                    .conn
                    .execute(
                        "INSERT INTO tool_call_proposal VALUES ('r', ?1, 'q')",
                        [&call],
                    )
                    .unwrap();
                let id = store
                    .register_tool_call(&NewToolCall {
                        run_id: "r",
                        provider_call_id: &call,
                        model_call_id: &call,
                        tool: "bash",
                        command: "true",
                        workspace_root: "/ws",
                        executor: "executionSupervisor",
                        proposed_by: "q",
                    })
                    .unwrap();
                store
                    .finish_tool_call(
                        &id,
                        &ToolCallEnd {
                            git_effects: effect.as_ref(),
                            state: &ToolEnd::Unknown {
                                detail: "synthetic outcome".into(),
                            },
                            output: None,
                            stop_requested: false,
                            host_stop: None,
                            process: None,
                        },
                    )
                    .unwrap();
            }
        }
        let reopened = reopen().run_detail("r").unwrap().unwrap();
        assert_eq!(
            reopened
                .tool_calls
                .iter()
                .map(|tool| tool.git_effects.clone())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(reopened.run.output.as_deref(), Some("reply"));
        assert_eq!(
            reopened.model_requests.len(),
            1,
            "effects do not invent ModelRequest/Trace links"
        );
        assert!(
            reopened
                .tool_calls
                .iter()
                .all(|tool| tool.proposed_by == "q")
        );
    }

    #[test]
    fn a_tool_call_needs_a_recorded_proposal_runs_once_per_call_id_and_ends_once() {
        let data = tempfile::tempdir().unwrap();
        version_4_store(data.path());
        let mut store = open(data.path());
        let new = |provider_call_id| NewToolCall {
            run_id: "r",
            provider_call_id,
            model_call_id: "call_1",
            tool: "bash",
            command: "true",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: "q",
        };

        assert!(
            matches!(
                store.register_tool_call(&new("call_1|fc")),
                Err(RegisterError::Store(_))
            ),
            "a call no recorded response proposed cannot be registered"
        );
        store
            .conn
            .execute(
                "INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q')",
                [],
            )
            .unwrap();
        let id = store.register_tool_call(&new("call_1|fc")).unwrap();
        assert!(matches!(
            store.register_tool_call(&new("call_1|fc")),
            Err(RegisterError::Duplicate)
        ));

        let state = ToolEnd::Unknown {
            detail: "lost".into(),
        };
        let signal_without_exit = store
            .conn
            .execute("UPDATE tool_call SET signal = 9 WHERE id = ?1", [&id]);
        assert!(
            signal_without_exit.is_err(),
            "only an exited command carries a signal"
        );
        let end = ToolCallEnd {
            git_effects: None,
            state: &state,
            output: None,
            stop_requested: false,
            host_stop: None,
            process: None,
        };
        store.finish_tool_call(&id, &end).unwrap();
        assert!(
            store.finish_tool_call(&id, &end).is_err(),
            "an ended call ends once"
        );
        let no_output = store.conn.execute(
            "UPDATE tool_call SET state = 'exited', exit_code = 0 WHERE id = ?1",
            [&id],
        );
        assert!(
            no_output.is_err(),
            "an exited command must reference its full output"
        );
    }

    #[test]
    fn a_command_killed_by_a_signal_reads_back_with_its_signal_and_full_output_size() {
        let data = tempfile::tempdir().unwrap();
        version_4_store(data.path());
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let mut store = CoreStore::open(area.clone()).unwrap().0;
        let blobs = crate::blob_store::BlobStore::new(area);
        store
            .conn
            .execute(
                "INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q')",
                [],
            )
            .unwrap();
        let id = store
            .register_tool_call(&NewToolCall {
                run_id: "r",
                provider_call_id: "call_1|fc",
                model_call_id: "call_1",
                tool: "bash",
                command: "sleep 30",
                workspace_root: "/ws",
                executor: "executionSupervisor",
                proposed_by: "q",
            })
            .unwrap();
        let output = blobs
            .put(b"partial\n", "text/plain; charset=utf-8")
            .unwrap();

        let killed = ToolEnd::Exited {
            exit_code: 137,
            signal: Some(9),
        };
        store
            .finish_tool_call(
                &id,
                &ToolCallEnd {
                    git_effects: None,
                    state: &killed,
                    output: Some(&output),
                    stop_requested: false,
                    host_stop: None,
                    process: None,
                },
            )
            .unwrap();

        let tool = store.run_detail("r").unwrap().unwrap().tool_calls.remove(0);
        assert_eq!(
            tool.state,
            durio_protocol::app::ToolCallState::Exited {
                exit_code: 137,
                signal: Some(9)
            }
        );
        assert_eq!(tool.output_bytes, Some(8));
    }

    /// 票 45 第 6 条迁移后的核心库：一个旧语义下记为 cancelled 的 ToolCall（退出事实未保存）
    /// 与一个正常结束的 ToolCall。
    fn version_6_store_with_tool_calls(data: &Path) {
        let conn = Connection::open(data.join("core.db")).unwrap();
        version_4_store(data);
        for sql in &MIGRATIONS[4..6] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", 6).unwrap();
        conn.execute_batch(
            "INSERT INTO blob VALUES ('out', 8, 'text/plain; charset=utf-8', 3);
             INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q'), ('r', 'call_2', 'q');
             INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
               workspace_root, executor, supervisor_pid, proposed_by, state, output_blob, requested_at, ended_at)
               VALUES ('tc1', 'r', 1, 'call_1|fc', 'call_1', 'bash', 'sleep 30', '/ws',
               'executionSupervisor', 7, 'q', 'cancelled', 'out', 3, 4);
             INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
               workspace_root, executor, supervisor_pid, proposed_by, state, exit_code, signal, output_blob,
               requested_at, ended_at)
               VALUES ('tc2', 'r', 2, 'call_2|fc', 'call_2', 'bash', 'kill -9 $$', '/ws',
               'executionSupervisor', 7, 'q', 'exited', 137, 9, 'out', 5, 6);",
        )
        .unwrap();
    }

    /// 票 55 之前记下的 ToolCall 没有执行授权的事实：升级后为空，不按此刻的授权补造。
    #[test]
    fn tool_calls_from_before_execution_grants_read_back_without_one() {
        let data = tempfile::tempdir().unwrap();
        version_6_store_with_tool_calls(data.path());

        let tools = open(data.path())
            .run_detail("r")
            .unwrap()
            .unwrap()
            .tool_calls;

        assert_eq!(tools.len(), 2);
        assert!(tools.iter().all(|tool| tool.grant.is_none()), "{tools:?}");
        assert!(tools.iter().all(|tool| tool.supervisor_pid == Some(7)));
    }

    #[test]
    fn upgrading_keeps_old_cancelled_tool_calls_without_making_up_their_exit() {
        let data = tempfile::tempdir().unwrap();
        version_6_store_with_tool_calls(data.path());

        let tools = open(data.path())
            .run_detail("r")
            .unwrap()
            .unwrap()
            .tool_calls;

        let [cancelled, exited] = &tools[..] else {
            panic!("both tool calls are kept: {tools:?}");
        };
        let durio_protocol::app::ToolCallState::Unknown { detail } = &cancelled.state else {
            panic!("the old record never kept the exit: {:?}", cancelled.state);
        };
        assert!(detail.contains("未保存"), "{detail}");
        assert_eq!(cancelled.output_bytes, Some(8), "its saved output is kept");
        assert_eq!(
            exited.state,
            durio_protocol::app::ToolCallState::Exited {
                exit_code: 137,
                signal: Some(9)
            }
        );
    }

    #[test]
    fn only_an_existing_absolute_directory_can_be_registered() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file.txt");
        std::fs::write(&file, "x").unwrap();
        let mut store = open(dir.path());

        for bad in [
            "relative/path",
            "",
            path(&dir.path().join("missing")),
            path(&file),
        ] {
            assert!(
                store.register_workspace(bad).is_err(),
                "{bad:?} should be rejected"
            );
        }
        assert_eq!(store.workspaces().unwrap(), vec![]);
    }
}
