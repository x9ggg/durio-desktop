//! 票 149 接缝 ① 测试：
//! - 全表清点守护（确保 `sqlite_schema` 内每张核心表均有明确归属，零遗漏）；
//! - Q6 活跃执行拦截（未结束／暂停 Run、运行中终端／后台作业、在途 Git 面板操作、未确认收束进程、恢复中批次）
//!   对 `remove_workspace` 与 `preview_project_erasure`／`erase_project` 逐项拒绝且零变更；
//! - Workspace 软移除（保留历史并标 `workspace_removed = true`、删除草稿与标签、切至下一个可用未移除 Workspace
//!   或 `NULL`、卸载该根 `FileWatch` 而不误伤共享 `.git` 的 sibling linked worktree、符号链接安全清理派生目录、
//!   绝不动磁盘文件、重新添加同路径不撞 `UNIQUE`）；
//! - 双 Project＋共享 Blob＋全表实体夹具：`storage_usage`、`preview_project_erasure`（只读零 WAL 增长）、
//!   `erase_project`（`rows_holding_for_test == 0`、独占 Blob 回收、共享 Blob／他项目／全局配置／磁盘文件 100% 完好、
//!   应用内副本仅删勾选项）、账本落盘失败回滚，以及 `snapshot_restore`＋`ledger::replay()` 绝不复活证明。

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_protocol::app::{
    AcceptScope, BufferDraft, ConflictChoice, CopyChoice, CopyOutcome, DirectoryState,
    EraseProjectOutcome, EraseProjectRefusal, ExecutionBlockerKind, FileVersion, FileWatchEvent,
    InAppCopyKind, LineEnding, ProjectTab, ProviderBinding, RemoveWorkspace,
    RemoveWorkspaceRefusal, RunStatus, SaveProjectTabs, TextEncoding, WatchState, WorkspaceView,
};
use durio_protocol::git_panel::{GitPanelAction, GitPanelRecord};
use durio_protocol::supervisor::{ExecutionGrant, ProcessCollection};

use super::ProjectErasure;
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::file_watch::FileWatch;
use crate::ledger::{Entry, Ledger};
use crate::run_manager::UiEvent;
use crate::store::{
    AttemptEnd, CommandReceipt, CoreStore, NewInstance, NewJob, NewRun, NewSession, NewToolCall,
    SCHEMA_VERSION, TerminalEnd, ToolCallEnd, ToolEnd,
};
use crate::test_support::git::GitFixture;
use crate::test_support::snapshot_saved_at;
use crate::workspace::{ProtectedDirs, Workbench};

/// 全局表清单（项目彻底清除必须 100% 保留的表；`blob` 经 `release_blob` 按实时引用回收，
/// `current_project` 仅在指向被清除项目时切换或清空）。
const GLOBAL_TABLES: &[&str] = &[
    "blob",
    "current_project",
    "exchange_rate",
    "execution_settings",
    "global_instructions",
    "model_service",
    "model_service_change",
    "model_settings",
    "price_book_clock",
    "price_rule",
    "quit_completion",
    "toolchain_resource",
    "toolchain_tool",
];

/// 项目与 Workspace 归属表清单（`erase_project` 必须叶到根删除目标项目的全部行）。
const PROJECT_TABLES: &[&str] = &[
    "agent_instance",
    "approval",
    "attempt",
    "background_job",
    "background_job_grant",
    "background_job_instance",
    "buffer_decision",
    "buffer_draft",
    "change_acceptance",
    "change_batch",
    "change_batch_result",
    "checkpoint_entry",
    "checkpoint_exclusion",
    "checkpoint_gap",
    "checkpoint_restore",
    "clone_operation",
    "code_checkpoint",
    "command_receipt",
    "file_operation",
    "file_save",
    "fts_document",
    "git_panel_operation",
    "history_gap",
    "model_request",
    "process_recovery",
    "project",
    "project_tab_layout",
    "repair_grant",
    "replace_checkpoint_entry",
    "replace_operation",
    "replace_undo_attempt",
    "restore_item",
    "run",
    "run_control",
    "run_event",
    "run_event_gap",
    "run_followup",
    "run_pause",
    "run_queue",
    "session",
    "task",
    "terminal_instance",
    "terminal_session",
    "tool_call",
    "tool_call_proposal",
    "tool_step",
    "turn",
    "turn_context",
    "verification_check",
    "verification_confirmation",
    "verification_gap_acceptance",
    "verification_plan",
    "workspace",
    "workspace_instruction_override",
    "workspace_rule",
    "workspace_rule_set",
];

fn sample_binding(run_id: &str) -> ProviderBinding {
    ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: "synthetic-service".into(),
        model_id: "synthetic-model".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "http://127.0.0.1:1/v1".into(),
        relay_endpoint: format!("http://127.0.0.1:2/runs/{run_id}/v1"),
        credential_source: None,
        model_source: None,
        parameters: None,
    }
}

fn empty_grant(root: &str) -> ExecutionGrant {
    ExecutionGrant {
        read_write: vec![root.to_owned()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

fn make_draft(workspace_id: &str, root: &Path, name: &str, text: &str) -> BufferDraft {
    let target = root.join(name).display().to_string();
    BufferDraft {
        workspace_id: workspace_id.to_owned(),
        path: target.clone(),
        target,
        base: FileVersion {
            sha256: "a".repeat(64),
            size: 4,
        },
        encoding: TextEncoding::Utf8,
        eol: LineEnding::Lf,
        text: text.to_owned(),
    }
}

fn create_derived_dirs(area: &AppDataArea, workspace_id: &str) -> Vec<PathBuf> {
    let pi = area.provider_dir("pi-sdk", workspace_id).unwrap();
    std::fs::write(pi.join("state.json"), b"{\"provider\":\"pi-sdk\"}").unwrap();
    let other = area.provider_dir("other-adapter", workspace_id).unwrap();
    std::fs::write(other.join("cache.bin"), b"0123456789").unwrap();
    let idx = area.index_dir().join(workspace_id);
    std::fs::create_dir_all(&idx).unwrap();
    std::fs::write(idx.join("index.bin"), b"indexed-data").unwrap();
    let copies = area.copies_dir().join(workspace_id);
    std::fs::create_dir_all(&copies).unwrap();
    std::fs::write(copies.join("copy.txt"), b"temp-copy").unwrap();
    vec![pi, other, idx, copies]
}

type Fixture = (
    tempfile::TempDir,
    Arc<AppDataArea>,
    Arc<Mutex<CoreStore>>,
    Arc<BlobStore>,
    Arc<FileWatch>,
    ProjectErasure,
);

fn open_fixture() -> Fixture {
    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let files = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let service = ProjectErasure::new(store.clone(), blobs.clone(), area.clone(), files.clone());
    (data, area, store, blobs, files, service)
}

fn workbench_for(area: &Arc<AppDataArea>, store: &Arc<Mutex<CoreStore>>) -> Workbench {
    let home = area.root().join("synthetic-home");
    std::fs::create_dir_all(&home).unwrap();
    Workbench::new(store.clone(), ProtectedDirs::new(&home, area.root()))
}

/// FTS5 虚表及其 SQLite 自动维护的 4 张影子表（由 `fts_document` 触发器同事务维护，票 153）。
const FTS_VIRTUAL_AND_SHADOW_TABLES: &[&str] = &[
    "fts_index",
    "fts_index_config",
    "fts_index_data",
    "fts_index_docsize",
    "fts_index_idx",
];

/// 核实当前核心库（迁移 v55）里的每一张表都在 `GLOBAL_TABLES`、`PROJECT_TABLES` 或 `FTS_VIRTUAL_AND_SHADOW_TABLES` 中明确登记，无漏表。
#[test]
fn all_core_tables_accounted_for_in_project_erasure() {
    let (_data, area, _store, _blobs, _files, _svc) = open_fixture();
    let conn = rusqlite::Connection::open(area.core_db()).unwrap();
    let actual: BTreeSet<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    let known: BTreeSet<String> = GLOBAL_TABLES
        .iter()
        .chain(PROJECT_TABLES.iter())
        .chain(FTS_VIRTUAL_AND_SHADOW_TABLES.iter())
        .map(|s| (*s).to_owned())
        .collect();
    let missing: Vec<_> = actual.difference(&known).collect();
    let extra: Vec<_> = known.difference(&actual).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "schema table mismatch: missing={missing:?}, extra={extra:?}"
    );
}

/// Q6 活跃执行拦截：未结束 Run、已暂停 Run、运行中终端、运行中后台作业、未确认收束进程（ToolCall 与 Terminal）、
/// 在途 Git 面板操作与进行中的检查点恢复均逐项拒绝 `remove_workspace` 与 `erase_project` 且零变更；
/// 已固定或待审阅批次不误拦；执行收束或进程解除后立刻放行。
#[test]
fn active_execution_blockers_refuse_workspace_removal_and_project_erasure_without_mutation() {
    let (_data, area, store, blobs, _files, svc) = open_fixture();
    let ws_dir = tempfile::tempdir().unwrap();
    let ws_root = ws_dir.path().canonicalize().unwrap();
    let ws = store
        .lock()
        .unwrap()
        .register_workspace(ws_root.to_str().unwrap())
        .unwrap();
    let draft = make_draft(&ws.id, &ws_root, "unsaved.txt", "keep-me");
    store.lock().unwrap().put_draft(&draft).unwrap();
    let derived = create_derived_dirs(&area, &ws.id);

    let assert_refused = |expected: ExecutionBlockerKind, label: &str| {
        let preview = svc.preview_project_erasure(&ws.project_id).unwrap();
        assert!(
            preview.blockers.iter().any(|b| b.kind == expected),
            "{label}: preview blockers={:?}",
            preview.blockers
        );
        let rm = svc.remove_workspace(&ws.id).unwrap();
        match rm {
            RemoveWorkspace::Refused {
                reason: RemoveWorkspaceRefusal::ActiveExecutions { blockers },
            } => assert!(
                blockers.iter().any(|b| b.kind == expected),
                "{label}: remove blockers={blockers:?}"
            ),
            other => panic!("{label}: expected remove refused, got {other:?}"),
        }
        let er = svc
            .erase_project(&ws.project_id, &CopyChoice::default())
            .unwrap();
        match er {
            EraseProjectOutcome::Refused {
                reason: EraseProjectRefusal::ActiveExecutions { blockers },
            } => assert!(
                blockers.iter().any(|b| b.kind == expected),
                "{label}: erase blockers={blockers:?}"
            ),
            other => panic!("{label}: expected erase refused, got {other:?}"),
        }
        // 拒绝不得产生任何副作用：未软移除、草稿仍在、派生目录仍在、账本未写入。
        assert!(
            store
                .lock()
                .unwrap()
                .registered_workspace(&ws.id)
                .unwrap()
                .is_some(),
            "{label}: workspace must remain active"
        );
        assert_eq!(
            store.lock().unwrap().drafts(&ws.id).unwrap().len(),
            1,
            "{label}: draft must stay"
        );
        assert!(
            derived.iter().all(|p| p.exists()),
            "{label}: derived dirs must stay"
        );
        assert!(
            Ledger::new(&area).entries().unwrap().is_empty(),
            "{label}: ledger must remain untouched on refusal"
        );
    };

    // 1. 进行中的 Run
    store
        .lock()
        .unwrap()
        .accept_run(NewRun {
            run_id: "run-active",
            workspace_id: &ws.id,
            input: "build app",
            binding: &sample_binding("run-active"),
        })
        .unwrap();
    assert_refused(ExecutionBlockerKind::Run, "running run");

    // 2. 已暂停的 Run
    {
        let mut s = store.lock().unwrap();
        s.mark_run_running("run-active").unwrap();
        let receipt = CommandReceipt {
            scope: "pauseRun",
            key: "pause-1",
            content_sha256: "abc",
        };
        let pause_id = s.begin_pause("run-active", &receipt).unwrap();
        s.mark_paused(&pause_id).unwrap();
    }
    assert_refused(ExecutionBlockerKind::PausedRun, "paused run");
    {
        let mut s = store.lock().unwrap();
        s.finish_run("run-active", &RunStatus::Completed, Some("done"))
            .unwrap();
        s.inject_failure_for_test(
            "UPDATE run_pause SET ended_at = 2, end_kind = 'runEnded' WHERE run_id = 'run-active';",
        );
    }

    // 3. 运行中终端 + 运行中后台作业
    let grant = empty_grant(&ws.root_path);
    {
        let mut s = store.lock().unwrap();
        s.begin_terminal(
            &NewSession {
                id: "ts-1",
                workspace_id: &ws.id,
                command: "npm run dev",
                pty: false,
                service_port: Some(5173),
            },
            &NewInstance {
                id: "ti-1",
                session_id: "ts-1",
                grant: &grant,
                access: &[],
                run_id: Some("run-active"),
            },
        )
        .unwrap();
    }
    assert_refused(ExecutionBlockerKind::Terminal, "running terminal");
    {
        let mut s = store.lock().unwrap();
        s.hand_over_instance(&NewJob {
            id: "job-1",
            grant_id: "grant-job-1",
            instance_id: "ti-1",
            source_run_id: Some("run-active"),
            workspace_id: &ws.id,
            command_json: r#"{"kind":"shell","script":"sleep 60"}"#,
            cwd: ws.root_path.as_str(),
            grant: &grant,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    }
    assert_refused(
        ExecutionBlockerKind::BackgroundJob,
        "running background job",
    );

    // 4. 已结束但进程组收束未确认的后台作业 -> UnsettledProcess
    {
        let mut s = store.lock().unwrap();
        s.end_terminal_instance(
            "ti-1",
            &TerminalEnd::Exited(None),
            Some(&ProcessCollection::Pending {
                running: vec![],
                detail: "still checking".into(),
            }),
        )
        .unwrap();
    }
    assert_refused(
        ExecutionBlockerKind::UnsettledProcess,
        "unsettled terminal/job process",
    );
    {
        let mut s = store.lock().unwrap();
        s.settle_terminal_collection("ti-1", &ProcessCollection::Collected { forced: false })
            .unwrap();
    }

    // 5. 已结束 Run 下收束未确认的 ToolCall -> UnsettledProcess
    {
        let req = blobs.put(b"req", "application/json").unwrap();
        let resp = blobs.put(b"resp", "application/json").unwrap();
        let out = blobs.put(b"out", "text/plain").unwrap();
        let mut s = store.lock().unwrap();
        let attempt = s
            .begin_attempt("run-active", "POST", "/responses", &req, &[])
            .unwrap();
        s.finish_attempt(
            &attempt.attempt_id,
            &AttemptEnd {
                state: durio_protocol::app::AttemptState::Completed,
                http_status: Some(200),
                usage: &Default::default(),
                error: None,
                response: Some(&resp),
                proposed_calls: &["call-1".into()],
            },
        )
        .unwrap();
        let call_id = s
            .register_tool_call(&NewToolCall {
                run_id: "run-active",
                provider_call_id: "prov-1",
                model_call_id: "call-1",
                tool: "bash",
                command: "sleep 60",
                workspace_root: &ws.root_path,
                executor: "executionSupervisor",
                proposed_by: &attempt.model_request_id,
            })
            .unwrap();
        s.finish_tool_call(
            &call_id,
            &ToolCallEnd {
                git_effects: None,
                state: &ToolEnd::Exited {
                    exit_code: 0,
                    signal: None,
                },
                output: Some(&out),
                stop_requested: false,
                host_stop: None,
                process: Some((
                    Some(999),
                    &ProcessCollection::Pending {
                        running: vec![999],
                        detail: "unsettled child".into(),
                    },
                )),
            },
        )
        .unwrap();
    }
    assert_refused(
        ExecutionBlockerKind::UnsettledProcess,
        "unsettled tool call",
    );
    store.lock().unwrap().inject_failure_for_test(
        "UPDATE tool_call SET collection = '{\"state\":\"collected\",\"forced\":false}';",
    );

    // 6. 在途 Git 面板操作 -> GitOperation
    {
        let mut s = store.lock().unwrap();
        s.begin_git_panel(
            &GitPanelRecord {
                id: "git-op-1".into(),
                workspace_id: ws.id.clone(),
                action: GitPanelAction::Commit {
                    message: "wip".into(),
                },
                before: None,
                started_at: 100,
                result: None,
            },
            Some(&grant),
            &[],
        )
        .unwrap();
    }
    assert_refused(
        ExecutionBlockerKind::GitOperation,
        "in-flight git panel operation",
    );
    {
        let git_res = blobs.put(b"{}", "application/json").unwrap();
        store
            .lock()
            .unwrap()
            .finish_git_panel("git-op-1", &git_res, 101)
            .unwrap();
    }

    // 7. 进行中的检查点恢复 -> RestoringBatch；且固定批次本身不阻塞移除或清除
    {
        let mut s = store.lock().unwrap();
        let batch_id = s.begin_change_batch("run-active").unwrap();
        let ck_id = s
            .record_baseline(
                &batch_id,
                &ws.root_path,
                &crate::baseline::Capture::default(),
            )
            .unwrap();
        s.release_change_batches("run-active").unwrap();
        s.set_batch_pinned(&batch_id, true, 200).unwrap();
        s.begin_restore(
            &batch_id,
            (AcceptScope::Batch, ConflictChoice::HoldBatch),
            &ck_id,
            &[],
        )
        .unwrap();
    }
    assert_refused(ExecutionBlockerKind::RestoringBatch, "restoring batch");
    store
        .lock()
        .unwrap()
        .inject_failure_for_test("UPDATE checkpoint_restore SET ended_at = 250;");

    // 全部活跃执行收束后（即便批次仍处于 pinned 状态），预演无阻塞且移除立即成功。
    let preview = svc.preview_project_erasure(&ws.project_id).unwrap();
    assert!(preview.blockers.is_empty(), "{:?}", preview.blockers);
    let removed = svc.remove_workspace(&ws.id).unwrap();
    assert!(
        matches!(removed, RemoveWorkspace::Removed { .. }),
        "{removed:?}"
    );
}

/// Workspace 软移除全链路：
/// - 软移除保留历史记录并带 `workspace_removed = true`，清空草稿与标签；
/// - 活动 Workspace 优先切至下一个磁盘可用未移除项（跳过 Unavailable），移除最后一个后置 `NULL`；
/// - 卸载该根 `FileWatch` 而不误伤共享 `.git` 的 sibling linked worktree；
/// - 符号链接安全删除 `providers.noindex/*/<ws>/`、`index.noindex/<ws>/`、`copies/<ws>/`，绝不动外部符号链接目标与磁盘文件；
/// - 移除后再次添加同一目录不撞 `UNIQUE` 并分配新 `workspace.id`。
#[tokio::test]
async fn remove_workspace_soft_removes_cleans_derived_preserves_linked_worktree_watch_and_allows_readd()
 {
    let git = GitFixture::new();
    git.write("app.txt", "main worktree file\n");
    git.commit();
    let linked = git.area.path().join("linked-wt");
    git.git(&[
        "worktree",
        "add",
        "-b",
        "feature-wt",
        linked.to_str().unwrap(),
    ]);
    let main_root = git.root.canonicalize().unwrap();
    let linked_root = linked.canonicalize().unwrap();
    let missing_holder = tempfile::tempdir().unwrap();
    let missing_root = missing_holder.path().canonicalize().unwrap();

    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let watched_events = Arc::new(Mutex::new(Vec::<FileWatchEvent>::new()));
    let sink = watched_events.clone();
    let files = Arc::new(FileWatch::new(Arc::new(move |ev| {
        if let UiEvent::FileWatch(watch_ev) = ev {
            sink.lock().unwrap().push(watch_ev);
        }
    })));
    let svc = ProjectErasure::new(store.clone(), blobs.clone(), area.clone(), files.clone());
    let workbench = workbench_for(&area, &store);

    // 同一项目登记 3 个工作目录：ws1（main worktree，当前活动）、ws_unavail（将被删目录模拟不可用）、ws2（linked worktree）。
    let ws1 = store
        .lock()
        .unwrap()
        .register_workspace(main_root.to_str().unwrap())
        .unwrap();
    let project_id = ws1.project_id.clone();
    let ws_unavail = match workbench
        .add_workspace(&project_id, async { Ok(Some(missing_root.clone())) })
        .await
    {
        durio_protocol::app::AddWorkspace::Added { view, .. } => view.workspace,
        other => panic!("add unavailable ws: {other:?}"),
    };
    let ws2 = match workbench
        .add_workspace(&project_id, async { Ok(Some(linked_root.clone())) })
        .await
    {
        durio_protocol::app::AddWorkspace::Added { view, .. } => view.workspace,
        other => panic!("add linked wt: {other:?}"),
    };
    // 移走 ws_unavail 使其变为 Unavailable，验证移除 ws1 时 active_workspace_id 跳过不可用项切到 ws2。
    drop(missing_holder);

    // 为 ws1 建立历史 Run、草稿、标签布局、派生目录，以及符号链接陷阱（指向外部目录）。
    {
        let mut s = store.lock().unwrap();
        s.accept_run(NewRun {
            run_id: "hist-run-ws1",
            workspace_id: &ws1.id,
            input: "historical work",
            binding: &sample_binding("hist-run-ws1"),
        })
        .unwrap();
        s.finish_run("hist-run-ws1", &RunStatus::Completed, Some("done"))
            .unwrap();
        s.put_draft(&make_draft(&ws1.id, &main_root, "app.txt", "unsaved-1"))
            .unwrap();
        s.put_draft(&make_draft(&ws2.id, &linked_root, "app.txt", "unsaved-2"))
            .unwrap();
        s.save_project_tabs(&SaveProjectTabs {
            project_id: project_id.clone(),
            tabs: vec![
                ProjectTab {
                    key: main_root.join("app.txt").display().to_string(),
                    path: main_root.join("app.txt").display().to_string(),
                    workspace_id: Some(ws1.id.clone()),
                },
                ProjectTab {
                    key: linked_root.join("app.txt").display().to_string(),
                    path: linked_root.join("app.txt").display().to_string(),
                    workspace_id: Some(ws2.id.clone()),
                },
            ],
            active_key: Some(main_root.join("app.txt").display().to_string()),
        })
        .unwrap();
    }
    let ws1_derived = create_derived_dirs(&area, &ws1.id);
    let ws2_derived = create_derived_dirs(&area, &ws2.id);
    let gateway_home = area
        .prepare_gateway_home(&durio_platform::current())
        .unwrap();

    // 符号链接陷阱：providers.noindex/evil/<ws1> 指向外部目录，绝不可顺着删除外部内容。
    let outside = tempfile::tempdir().unwrap();
    let outside_keep = outside.path().join("must-stay.txt");
    std::fs::write(&outside_keep, "never touch").unwrap();
    let evil_adapter = area.providers_dir().join("evil-adapter");
    std::fs::create_dir_all(&evil_adapter).unwrap();
    let evil_link = evil_adapter.join(&ws1.id);
    std::os::unix::fs::symlink(outside.path(), &evil_link).unwrap();

    // 同时监听共享 .git 的主仓 ws1 与 linked worktree ws2。
    let watch_states = files.follow_project(&[
        WorkspaceView {
            workspace: ws1.clone(),
            directory: DirectoryState::Available { empty: false },
        },
        WorkspaceView {
            workspace: ws2.clone(),
            directory: DirectoryState::Available { empty: false },
        },
    ]);
    assert!(
        watch_states
            .iter()
            .all(|s| matches!(s.state, WatchState::Watching { .. })),
        "{watch_states:?}"
    );
    watched_events.lock().unwrap().clear();

    // 执行移除 ws1。
    let outcome = svc.remove_workspace(&ws1.id).unwrap();
    let RemoveWorkspace::Removed {
        project,
        deleted_drafts,
        cleaned_dirs,
        ..
    } = outcome
    else {
        panic!("expected Removed, got {outcome:?}");
    };
    assert_eq!(deleted_drafts, 1);
    assert!(cleaned_dirs.len() >= 4, "{cleaned_dirs:?}");
    assert_eq!(
        project.project.active_workspace_id.as_deref(),
        Some(ws2.id.as_str()),
        "active_workspace_id must skip unavailable ws and switch to available ws2"
    );

    // 历史 Run 仍在且标记 workspace_removed = true；草稿仅删 ws1，ws2 完好；标签仅保留 ws2。
    {
        let s = store.lock().unwrap();
        let page = s.run_page_for_project(&project_id, None, None).unwrap();
        assert_eq!(page.runs.len(), 1);
        assert_eq!(page.runs[0].id, "hist-run-ws1");
        assert!(page.runs[0].workspace_removed);
        assert!(s.drafts(&ws1.id).unwrap().is_empty());
        assert_eq!(s.drafts(&ws2.id).unwrap().len(), 1);
        let tabs = s.project_tabs(&project_id).unwrap().unwrap();
        assert_eq!(tabs.tabs.len(), 1);
        assert_eq!(tabs.tabs[0].workspace_id.as_deref(), Some(ws2.id.as_str()));
        assert_eq!(
            tabs.active_key.as_deref(),
            Some(linked_root.join("app.txt").to_str().unwrap())
        );
    }

    // 派生目录清理精确、符号链接外部目标完好、磁盘上的 ws1 文件完好。
    assert!(ws1_derived.iter().all(|p| !p.exists()), "{ws1_derived:?}");
    assert!(
        evil_link.symlink_metadata().is_err(),
        "symlink itself removed"
    );
    assert_eq!(
        std::fs::read_to_string(&outside_keep).unwrap(),
        "never touch",
        "symlink target must never be deleted"
    );
    assert!(ws2_derived.iter().all(|p| p.exists()), "ws2 derived kept");
    assert!(gateway_home.exists(), "gateway-home kept");
    assert_eq!(
        std::fs::read_to_string(main_root.join("app.txt")).unwrap(),
        "main worktree file\n",
        "user workspace disk files must never be touched"
    );

    // 验证 sibling linked worktree (ws2) 监听仍存活且共享 .git 变更仍能送达 ws2，而 ws1 不再收到事件。
    watched_events.lock().unwrap().clear();
    std::fs::write(main_root.join("after-remove.txt"), "ws1-change").unwrap();
    std::fs::write(linked_root.join("after-remove.txt"), "ws2-change").unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let seen_ws2 = watched_events
            .lock()
            .unwrap()
            .iter()
            .any(|ev| matches!(ev, FileWatchEvent::Changed { workspace_id, .. } if workspace_id == &ws2.id));
        if seen_ws2 || tokio::time::Instant::now() >= deadline {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let captured = watched_events.lock().unwrap().clone();
    assert!(
        captured
            .iter()
            .any(|ev| matches!(ev, FileWatchEvent::Changed { workspace_id, .. } if workspace_id == &ws2.id)),
        "sibling linked worktree watcher must survive: {captured:?}"
    );
    assert!(
        !captured
            .iter()
            .any(|ev| matches!(ev, FileWatchEvent::Changed { workspace_id, .. } if workspace_id == &ws1.id)),
        "removed workspace must no longer emit file watch events: {captured:?}"
    );

    // 重复移除返回 AlreadyRemoved。
    assert!(matches!(
        svc.remove_workspace(&ws1.id).unwrap(),
        RemoveWorkspace::Refused {
            reason: RemoveWorkspaceRefusal::AlreadyRemoved { .. }
        }
    ));

    // 重新添加同一目录（main_root）绝不撞 UNIQUE，并分配新 workspace.id。
    let readded = workbench
        .add_workspace(&project_id, async { Ok(Some(main_root.clone())) })
        .await;
    let durio_protocol::app::AddWorkspace::Added { view: new_ws, .. } = readded else {
        panic!(
            "re-adding soft-removed directory must succeed without UNIQUE collision: {readded:?}"
        );
    };
    assert_ne!(new_ws.workspace.id, ws1.id);

    // 逐一移除所有剩余 Workspace 后，active_workspace_id 变为 NULL。
    for id in [new_ws.workspace.id, ws2.id, ws_unavail.id] {
        let rm = svc.remove_workspace(&id).unwrap();
        assert!(matches!(rm, RemoveWorkspace::Removed { .. }), "{rm:?}");
    }
    let final_proj = workbench.current_project().unwrap().unwrap();
    assert!(final_proj.workspaces.is_empty());
    assert_eq!(final_proj.project.active_workspace_id, None);
    assert_eq!(workbench.current().unwrap(), None);
}

/// 接缝 ① 核心证明（双 Project＋共享 Blob＋全表实体夹具）：
/// 1. 填充 Project A（含 1 个活动 Workspace + 1 个已软移除 Workspace）的 44+ 张核心表全部记录；
/// 2. 建立独占 Blob 与被 Project B 共享的 Blob、全局配置（工具链／模型服务／价格簿／退出证明）；
/// 3. 核验 `storage_usage` 与只读 `preview_project_erasure`（零 WAL 增长、共享附件提示、应用内副本筛选）；
/// 4. 保存清除前迁移前快照，执行 `erase_project`（仅勾选 `.db.partial`，保留快照与 `replaced/`）；
/// 5. 核验目标 `project_id` 与全部 `workspace_id`（含已软移除）经 `rows_holding_for_test` 残余为 0，
///    独占 Blob 已释放，共享 Blob、Project B、全局配置与磁盘文件 100% 完好；
/// 6. 对保留的清除前快照执行 `snapshot_restore::restore` 并重开走 `replay_ledger_after_restore`，
///    证明已彻底清除的 Project A 绝不复活（`rows_holding_for_test == 0`），再次重放幂等返回 0。
#[tokio::test]
async fn full_entity_project_erasure_zero_residuals_preserves_shared_blob_other_project_and_never_resurrects()
 {
    let data = tempfile::tempdir().unwrap();
    let dir_a1 = tempfile::tempdir().unwrap();
    let dir_a2 = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let root_a1 = dir_a1.path().canonicalize().unwrap();
    let root_a2 = dir_a2.path().canonicalize().unwrap();
    let root_b = dir_b.path().canonicalize().unwrap();
    std::fs::write(root_a1.join("readme.md"), "project-a-disk-1").unwrap();
    std::fs::write(root_a2.join("notes.md"), "project-a-disk-2").unwrap();
    std::fs::write(root_b.join("main.rs"), "project-b-disk").unwrap();

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let files = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let svc = ProjectErasure::new(store.clone(), blobs.clone(), area.clone(), files.clone());
    let workbench = workbench_for(&area, &store);

    // 建 Project B 与 Project A（A 含 ws_a1 活动 + ws_a2 将软移除；A 为 current_project）。
    let ws_b = store
        .lock()
        .unwrap()
        .register_workspace(root_b.to_str().unwrap())
        .unwrap();
    let project_b = ws_b.project_id.clone();

    let ws_a1 = store
        .lock()
        .unwrap()
        .register_workspace(root_a1.to_str().unwrap())
        .unwrap();
    let project_a = ws_a1.project_id.clone();
    let ws_a2 = match workbench
        .add_workspace(&project_a, async { Ok(Some(root_a2.clone())) })
        .await
    {
        durio_protocol::app::AddWorkspace::Added { view, .. } => view.workspace,
        other => panic!("add ws_a2: {other:?}"),
    };

    // 写入独占 Blob（1 份已过 24h 宽限期的旧独占 Blob + 1 份 24h 宽限期内的新鲜独占 Blob）与共享 Blob。
    let exclusive_bytes = b"exclusive-blob-for-project-a-only-0123456789";
    let fresh_exclusive_bytes = b"fresh-exclusive-blob-within-24h-grace-window";
    let shared_bytes = b"shared-blob-referenced-by-both-a-and-b-abcdef";
    let other_bytes = b"exclusive-blob-for-project-b-only";
    let exclusive_blob = blobs.put(exclusive_bytes, "text/plain").unwrap();
    let fresh_exclusive_blob = blobs.put(fresh_exclusive_bytes, "text/plain").unwrap();
    let shared_blob = blobs.put(shared_bytes, "text/plain").unwrap();
    let other_blob = blobs.put(other_bytes, "text/plain").unwrap();
    // 将旧独占 Blob 盘上 mtime 回拨至 48 小时前（越过 GRACE_MS），fresh_exclusive_blob 保持此刻 mtime（受宽限期保护）。
    std::fs::File::open(blobs.path_for_test(exclusive_blob.id()))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400))
        .unwrap();

    // 写入全局配置表（工具链、模型服务、价格规则、汇率、退出完成证明）—— 清除后必须逐字节不变。
    let global_tables_to_check = [
        "global_instructions",
        "toolchain_tool",
        "toolchain_resource",
        "model_service",
        "model_settings",
        "model_service_change",
        "price_rule",
        "exchange_rate",
        "price_book_clock",
        "quit_completion",
    ];
    {
        let s = store.lock().unwrap();
        let vol = "00112233445566778899AABBCCDDEEFF";
        s.inject_failure_for_test(&format!(
            "INSERT INTO global_instructions (id, content, enabled, updated_at)
             VALUES (1, '请始终用简洁中文答复，绝不编造未验证结果', 1, 1000);
             INSERT INTO toolchain_tool (kind, command_path, real_path, source, file_volume, file_object, file_size, file_modified_ns, registered_at)
             VALUES ('node', '/opt/node', '/opt/node', 'homebrew', X'{vol}', 1, 100, 10, 1000);
             INSERT INTO toolchain_resource (kind, position, path, dir_volume, dir_object)
             VALUES ('node', 0, '/opt', X'{vol}', 2);
             INSERT INTO model_service (id, created_at) VALUES (1, 1000);
             INSERT INTO model_settings (label, base_url, model_id, credential_name, saved_at, service_id)
             VALUES ('Default', 'https://api.example.invalid/v1', 'm1', 'cred-1', 1000, 1);
             INSERT INTO model_service_change (service_id, action, changed_at) VALUES (1, 'enable', 1001);
             INSERT INTO price_rule (service_id, model_service, model_id, protocol, version, currency, input_per_mtok, cached_input_per_mtok, output_per_mtok, effective_at, note, saved_at, price_book_revision)
             VALUES (1, 'Default', 'm1', 'openai-responses', 1, 'USD', '1', '0.5', '2', 1000, 'n', 1000, 1);
             INSERT INTO exchange_rate (from_currency, to_currency, version, rate, effective_at, note, saved_at, price_book_revision)
             VALUES ('USD', 'CNY', 1, '7.2', 1000, 'n', 1000, 2);
             UPDATE price_book_clock SET revision = 2 WHERE singleton = 1;
             INSERT INTO quit_completion (singleton, quit_id) VALUES (1, 'quit-1');"
        ));
    }
    let global_snapshot_before: Vec<String> = {
        let s = store.lock().unwrap();
        global_tables_to_check
            .iter()
            .map(|t| s.table_dump_for_test(t))
            .collect()
    };

    // 填充 Project A 的全部 44+ 张表（包括已软移除的 ws_a2 的历史记录！）。
    {
        let s = store.lock().unwrap();
        let ex_id = exclusive_blob.id();
        let fr_id = fresh_exclusive_blob.id();
        let sh_id = shared_blob.id();
        let ob_id = other_blob.id();
        let ex_len = exclusive_bytes.len();
        let fr_len = fresh_exclusive_bytes.len();
        let sh_len = shared_bytes.len();
        let ob_len = other_bytes.len();
        let fresh_created_at = crate::shared::now_millis();
        s.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) VALUES
               ('{ex_id}', {ex_len}, 'text/plain', 500),
               ('{fr_id}', {fr_len}, 'text/plain', {fresh_created_at}),
               ('{sh_id}', {sh_len}, 'text/plain', 500),
               ('{ob_id}', {ob_len}, 'text/plain', 500);

             -- Project A 领域链（ws_a1 与 ws_a2；时间戳均 >= 10_000 ms，晚于 older_snap 的 1_000 ms）
             INSERT INTO session (id, project_id, created_at) VALUES ('sess-a', '{project_a}', 10000);
             INSERT INTO task (id, project_id, workspace_id, session_id, created_at)
               VALUES ('task-a', '{project_a}', '{ws_a1}', 'sess-a', 10000);
             INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob)
               VALUES ('turn-a', 'sess-a', 'hello a', 10000, '{ex_id}');
             INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, detail, snapshot_blob, truncated, workspace_id)
               VALUES
                 ('turn-a', 1, 'attachment', 'shared.txt', '{sh_id}', {sh_len}, 'sent', NULL, '{sh_id}', 0, '{ws_a1}'),
                 ('turn-a', 2, 'instructionFile', 'AGENTS.md', NULL, NULL, 'notLoaded', 'disabled', NULL, NULL, '{ws_a2}');
             INSERT INTO agent_instance (id, task_id, agent_provider, created_at)
               VALUES ('agent-a', 'task-a', 'pi-sdk', 10000);
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at, model_service_id)
               VALUES ('run-a', 'task-a', 'turn-a', 'agent-a', '{project_a}', '{ws_a1}', '{root_a1}',
                 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'Default', 'm1', 'openai-responses',
                 'http://127.0.0.1/v1', 'http://127.0.0.1/runs/run-a/v1', 'completed', 'ok', 10000, 10100, 1);
             INSERT INTO command_receipt (scope, idempotency_key, content_sha256, operation_id, accepted_at)
               VALUES ('startRun', 'key-a-start', 'sha-a', 'run-a', 10000),
                      ('pauseRun', 'key-a-pause', 'sha-p', 'pause-a', 10010);
             INSERT INTO model_request (id, run_id, seq, purpose, created_at)
               VALUES ('req-a', 'run-a', 1, 'agent', 10001);
             INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob, response_blob, recorded_at, ended_at)
               VALUES ('att-a', 'req-a', 1, 'POST', '/responses', 'completed', '{ex_id}', '{ex_id}', 10001, 10002);
             INSERT INTO tool_call_proposal (run_id, model_call_id, model_request_id)
               VALUES ('run-a', 'mc-a', 'req-a');
             INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
                 executor, proposed_by, state, exit_code, output_blob, requested_at, ended_at, collection)
               VALUES ('call-a', 'run-a', 1, 'pc-a', 'mc-a', 'bash', 'echo a', '{root_a1}',
                 'executionSupervisor', 'req-a', 'exited', 0, '{ex_id}', 10002, 10003, '{{\"state\":\"collected\",\"forced\":false}}');
             INSERT INTO tool_step (tool_call_id, step, op, target, state, exit_code, output_blob, requested_at, ended_at)
               VALUES ('call-a', 0, 'read', 'readme.md', 'exited', 0, '{ex_id}', 10002, 10003);
             INSERT INTO approval (id, run_id, tool_call_id, resources, purpose, rule_version, requested_at, expires_at, state, saved_as_rule, ended_at)
               VALUES ('appr-a', 'run-a', 'call-a', '[]', 'read', 0, 10002, 20000, 'approved', 1, 10003);
             INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{ws_a1}', 1);
             INSERT INTO workspace_instruction_override (workspace_id, rel_path, enabled, updated_at)
               VALUES ('{ws_a1}', 'AGENTS.md', 0, 10003), ('{ws_a2}', 'CLAUDE.md', 0, 10003);
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
               VALUES ('{ws_a1}', '/tmp/ext', 'read', 'read', 'appr-a', 10003);
             INSERT INTO run_event (run_id, seq, kind, digest, received_at) VALUES ('run-a', 1, 'started', 'd', 10000);
             INSERT INTO run_event_gap (run_id, from_seq, to_seq, detail, recorded_at) VALUES ('run-a', 2, 2, 'gap', 10001);
             INSERT INTO run_pause (id, run_id, requested_at, paused_at, ended_at, end_kind)
               VALUES ('pause-a', 'run-a', 10010, 10011, 10020, 'resumed');
             INSERT INTO run_control (run_id, kind, pause_id, requested_at, outcome)
               VALUES ('run-a', 'pause', 'pause-a', 10010, '{{}}');
             INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at)
               VALUES ('ck-base-a', '{ws_a1}', '{root_a1}', 10004),
                      ('ck-res-a', '{ws_a1}', '{root_a1}', 10005),
                      ('ck-removed-a2', '{ws_a2}', '{root_a2}', 10006);
             INSERT INTO checkpoint_entry (checkpoint_id, path, kind, mode, modified_ns, content_blob, byte_len)
               VALUES ('ck-base-a', 'readme.md', 'file', 420, 1, '{ex_id}', {ex_len}),
                      ('ck-res-a', 'shared.txt', 'file', 420, 2, '{sh_id}', {sh_len}),
                      ('ck-removed-a2', 'notes.md', 'file', 420, 3, '{fr_id}', {fr_len});
             INSERT INTO checkpoint_exclusion (checkpoint_id, path, rule) VALUES ('ck-base-a', '.git', 'gitMetadata');
             INSERT INTO checkpoint_gap (checkpoint_id, path, reason) VALUES ('ck-base-a', 'unreadable', 'perm');
             INSERT INTO change_batch (id, run_id, seq, workspace_id, state, baseline_id, opened_at, ended_at)
               VALUES ('batch-a', 'run-a', 1, '{ws_a1}', 'released', 'ck-base-a', 10004, 10005);
             INSERT INTO change_batch_result (batch_id, checkpoint_id) VALUES ('batch-a', 'ck-res-a');
             INSERT INTO change_acceptance (batch_id, path, version, scope, accepted_at)
               VALUES ('batch-a', 'readme.md', '{{}}', 'batch', 10006);
             INSERT INTO checkpoint_restore (id, batch_id, scope, on_conflict, basis_checkpoint, requested_at, ended_at)
               VALUES ('rest-a', 'batch-a', 'batch', 'holdBatch', 'ck-res-a', 10007, 10008);
             INSERT INTO restore_item (restore_id, seq, path, change, target, before, outcome, ended_at)
               VALUES ('rest-a', 0, 'readme.md', 'modified', '{{}}', '{{}}', '{{}}', 10008);
             INSERT INTO terminal_session (id, workspace_id, command, pty, created_at)
               VALUES ('ts-a', '{ws_a1}', 'echo hi', 0, 10009);
             INSERT INTO terminal_instance (id, session_id, seq, execution_grant, access_sources, started_at, ended_at, end_state, exit_code, collection, run_id)
               VALUES ('ti-a', 'ts-a', 1, '{{}}', '[]', 10009, 10010, 'exited', 0, '{{\"state\":\"collected\",\"forced\":false}}', 'run-a');
             INSERT INTO background_job_grant (id, workspace_id, execution_grant, access_sources, write_scope_json, read_only_verified, grant_expires_at, created_at)
               VALUES ('grant-job-a', '{ws_a1}', '{{}}', '[]', '{{}}', 0, NULL, 10009);
             INSERT INTO background_job (id, current_instance_id, source_run_id, workspace_id, grant_id, command_json, cwd, execution_grant, access_sources, write_scope_json, read_only_verified, grant_expires_at, handed_over_at)
               VALUES ('job-a', 'ti-a', 'run-a', '{ws_a1}', 'grant-job-a', '{{}}', '{root_a1}', '{{}}', '[]', '{{}}', 0, NULL, 10009);
             INSERT INTO background_job_instance (job_id, instance_id, seq, attached_at)
               VALUES ('job-a', 'ti-a', 1, 10009);
             INSERT INTO process_recovery (id, kind, holder_id, binding, recorded_at)
               VALUES ('pr-a-call', 'toolCall', 'call-a', '{{}}', 10010),
                      ('pr-a-inst', 'instance', 'ti-a', '{{}}', 10010);
             INSERT INTO verification_plan (id, task_id, version, origin, turn_id, items, created_at)
               VALUES ('vp-a', 'task-a', 1, 'discovered', 'turn-a', '[]', 10005);
             INSERT INTO verification_check (tool_call_id, plan_id, item_key, necessity, cwd, environment, inputs_blob, inputs, unsaved, started_at, ended_at, result)
               VALUES ('call-a', 'vp-a', 'test', 'required', '{root_a1}', '{{}}', '{ex_id}', '{{}}', '[]', 10002, 10003, '{{}}');
             INSERT INTO verification_confirmation (id, task_id, plan_id, item, note, inputs_blob, confirmed_at)
               VALUES ('vc-a', 'task-a', 'vp-a', '{{}}', 'ok', '{ex_id}', 10006);
             INSERT INTO verification_gap_acceptance (id, task_id, plan_id, reason, conclusion, gaps, accepted_at)
               VALUES ('vga-a', 'task-a', 'vp-a', 'r', 'failed', '[]', 10007);
             INSERT INTO repair_grant (id, task_id, reason, rounds, minutes, model_requests, granted_at)
               VALUES ('rg-a', 'task-a', 'more', 1, 5, 2, 10008);
             INSERT INTO buffer_draft (workspace_id, target, path, base_sha256, base_size, encoding, eol, content, content_sha256, saved_at)
               VALUES ('{ws_a1}', '{root_a1}/readme.md', '{root_a1}/readme.md', 'a', 1, 'utf8', 'lf', 'x', 'b', 10011);
             INSERT INTO buffer_decision (id, workspace_id, occasion, run_id, files, choice, asked_at, decided_at, turn_id)
               VALUES ('dec-a', '{ws_a1}', 'sendTask', 'run-a', '[]', 'save', 10000, 10000, 'turn-a');
             INSERT INTO file_save (kind, path, base_sha256, decision_id, requested_at, outcome, ended_at, workspace_id)
               VALUES ('save', '{root_a1}/readme.md', 'a', 'dec-a', 10000, 'saved', 10001, '{ws_a1}'),
                      ('save', '{root_a1}/legacy.md', 'a', 'dec-a', 10000, 'saved', 10001, NULL);
             INSERT INTO file_operation (workspace_id, operation, requested_at, outcome, ended_at)
               VALUES ('{ws_a1}', '{{}}', 10012, '{{}}', 10013);
             INSERT INTO git_panel_operation (id, workspace_id, action, before_head, started_at, execution_grant, access_sources, ended_at, result_blob)
               VALUES ('git-a', '{ws_a1}', '{{}}', '{{}}', 10014, '{{}}', '[]', 10015, '{ex_id}');
             INSERT INTO clone_operation (
                 id, source_url, parent_path, parent_volume, parent_object, folder_name,
                 staging_path, staging_volume, staging_object, target_path, target_volume, target_object,
                 placement_mode, project_id, workspace_id, status, staging_retained, started_at, ended_at
             ) VALUES (
                 'clone-a', 'https://example.invalid/org/a.git', '/tmp', X'00112233445566778899AABBCCDDEEFF', 10, 'a',
                 '/tmp/.durio-clone-a.partial', X'00112233445566778899AABBCCDDEEFF', 11, '{root_a1}',
                 X'00112233445566778899AABBCCDDEEFF', 12,
                 'newProject', '{project_a}', '{ws_a1}', 'registered', 0, 10014, 10015
             );
             INSERT INTO history_gap (workspace_id, project_id, task_ids, from_at, to_at, erased_at)
               VALUES ('{ws_a1}', '{project_a}', '[\"task-a\"]', 10000, 10015, 10016);
             INSERT INTO project_tab_layout (project_id, tabs_json, active_key, updated_at)
               VALUES ('{project_a}', '[]', NULL, 10017);

             -- Project B：引用同一个 shared_blob，并拥有自己的记录与回执
             INSERT INTO session (id, project_id, created_at) VALUES ('sess-b', '{project_b}', 1000);
             INSERT INTO task (id, project_id, workspace_id, session_id, created_at)
               VALUES ('task-b', '{project_b}', '{ws_b}', 'sess-b', 1000);
             INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob)
               VALUES ('turn-b', 'sess-b', 'hello b', 1000, '{ob_id}');
             INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, snapshot_blob, truncated, workspace_id)
               VALUES ('turn-b', 1, 'attachment', 'shared.txt', '{sh_id}', {sh_len}, 'sent', '{sh_id}', 0, '{ws_b}');
             INSERT INTO agent_instance (id, task_id, agent_provider, created_at)
               VALUES ('agent-b', 'task-b', 'pi-sdk', 1000);
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
               VALUES ('run-b', 'task-b', 'turn-b', 'agent-b', '{project_b}', '{ws_b}', '{root_b}',
                 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'Default', 'm1', 'openai-responses',
                 'http://127.0.0.1/v1', 'http://127.0.0.1/runs/run-b/v1', 'completed', 'ok-b', 1000, 1100);
             INSERT INTO command_receipt (scope, idempotency_key, content_sha256, operation_id, accepted_at)
               VALUES ('startRun', 'key-b-start', 'sha-b', 'run-b', 1000);
             INSERT INTO project_tab_layout (project_id, tabs_json, active_key, updated_at)
               VALUES ('{project_b}', '[]', NULL, 1018);
             INSERT INTO workspace_instruction_override (workspace_id, rel_path, enabled, updated_at)
               VALUES ('{ws_b}', 'AGENTS.md', 0, 1019);",
            ws_a1 = ws_a1.id,
            ws_a2 = ws_a2.id,
            ws_b = ws_b.id,
            root_a1 = root_a1.display(),
            root_a2 = root_a2.display(),
            root_b = root_b.display(),
        ));
    }

    // 将 ws_a2 软移除，但在其派生目录里故意留下一个旧目录，核实 erase_project 连同已软移除 WS 的数据与目录一并清零。
    let rm_a2 = svc.remove_workspace(&ws_a2.id).unwrap();
    assert!(
        matches!(rm_a2, RemoveWorkspace::Removed { .. }),
        "{rm_a2:?}"
    );
    let derived_a1 = create_derived_dirs(&area, &ws_a1.id);
    let derived_a2 = create_derived_dirs(&area, &ws_a2.id);
    let derived_b = create_derived_dirs(&area, &ws_b.id);

    // 制作 1 份真实迁移前快照（VACUUM INTO，晚于 Project A 最早记录）、1 份更早的快照、1 份 .db.partial 与 1 个 replaced 目录。
    let backups_dir = area.backups_dir();
    std::fs::create_dir_all(&backups_dir).unwrap();
    let older_snap = snapshot_saved_at(&backups_dir, SCHEMA_VERSION, 1); // 1970 年，早于 Project A
    let now_sec = (crate::shared::now_millis() / 1000) as u64 + 10;
    let pre_erasure_snap_name = {
        let ts = uuid::Timestamp::from_unix(uuid::NoContext, now_sec, 0);
        format!("core-v{SCHEMA_VERSION}-{}.db", uuid::Uuid::new_v7(ts))
    };
    let pre_erasure_snap_path = backups_dir.join(&pre_erasure_snap_name);
    store.lock().unwrap().inject_failure_for_test(&format!(
        "VACUUM INTO '{}';",
        pre_erasure_snap_path.display()
    ));
    let failed_name = snapshot_saved_at(&backups_dir, SCHEMA_VERSION, now_sec + 1);
    let failed_path = backups_dir.join(format!("{failed_name}.partial"));
    std::fs::rename(backups_dir.join(&failed_name), &failed_path).unwrap();
    let replaced_new = area
        .root()
        .join("replaced")
        .join(format!("core-{}", (now_sec + 2) * 1000));
    std::fs::create_dir_all(&replaced_new).unwrap();
    std::fs::write(replaced_new.join("core.db"), b"replaced-copy").unwrap();

    // 核验 storage_usage(project_a)
    let usage = svc.storage_usage(&project_a).unwrap();
    assert_eq!(usage.project.project_id, project_a);
    assert_eq!(usage.project.row_counts.workspaces, 2);
    assert_eq!(usage.project.row_counts.runs, 1);
    assert!(
        usage.project.row_counts.total_rows >= 35,
        "{:?}",
        usage.project.row_counts
    );
    assert!(usage.project.core_db_estimated_bytes > 0);
    assert_eq!(usage.project.exclusive_blob_count, 2);
    assert_eq!(
        usage.project.exclusive_blob_bytes,
        (exclusive_bytes.len() + fresh_exclusive_bytes.len()) as u64
    );
    assert_eq!(usage.project.shared_blob_count, 1);
    assert_eq!(usage.project.shared_blob_bytes, shared_bytes.len() as u64);
    assert!(usage.project.providers_bytes > 0);
    assert!(usage.project.index_bytes > 0);
    assert!(usage.project.copies_bytes > 0);
    assert!(usage.global.core_db_bytes > 0);
    assert!(
        usage.global.blobs_bytes
            >= (exclusive_bytes.len() + shared_bytes.len() + other_bytes.len()) as u64
    );
    assert!(usage.global.backups_bytes > 0 && usage.global.backups_count == 3);
    assert!(usage.global.replaced_bytes > 0 && usage.global.replaced_count == 1);

    // 核验 preview_project_erasure 只读零 WAL 增长
    let wal_path = area.root().join("core.db-wal");
    store
        .lock()
        .unwrap()
        .inject_failure_for_test("PRAGMA wal_checkpoint(TRUNCATE);");
    let wal_before = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    let preview = svc.preview_project_erasure(&project_a).unwrap();
    let wal_after = std::fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_after, wal_before, "preview must not mutate WAL");
    assert!(preview.blockers.is_empty());
    assert_eq!(preview.active_workspace_count, 1);
    assert_eq!(preview.removed_workspace_count, 1);
    assert_eq!(preview.exclusive_blob_count, 2);
    assert_eq!(preview.shared_blob_count, 1);
    assert_eq!(preview.shared_blob_paths, vec!["shared.txt"]);
    assert!(preview.warnings.is_empty());
    let copy_kinds: Vec<InAppCopyKind> = preview.copies.iter().map(|c| c.kind).collect();
    assert_eq!(
        copy_kinds,
        vec![
            InAppCopyKind::Snapshot,
            InAppCopyKind::FailedSnapshot,
            InAppCopyKind::Replaced
        ],
        "older snapshot must be omitted; 3 newer copies listed"
    );

    // 执行 erase_project：只勾选删除 `.db.partial`，保留真实快照（供非复活测试）与 replaced 目录。
    let shown: Vec<String> = preview.copies.iter().map(|c| c.path.clone()).collect();
    let choice = CopyChoice {
        shown,
        delete: vec![failed_path.display().to_string()],
    };
    let erased = svc.erase_project(&project_a, &choice).unwrap();
    let EraseProjectOutcome::Erased {
        current_project,
        deleted_workspaces,
        released_blob_count,
        shared_blobs_kept_count,
        copies,
        cleanup_warnings,
        ..
    } = erased
    else {
        panic!("expected Erased, got {erased:?}");
    };
    assert_eq!(deleted_workspaces, 2);
    assert_eq!(
        released_blob_count, 1,
        "only aged exclusive blob (> GRACE_MS) is immediately collected"
    );
    assert_eq!(shared_blobs_kept_count, 1);
    assert!(
        cleanup_warnings
            .iter()
            .any(|w| w.contains("1 份 24 小时内写入的独占对象")),
        "fresh exclusive blob deferred by GRACE_MS must be honestly disclosed: {cleanup_warnings:?}"
    );
    assert_eq!(
        current_project.as_ref().map(|p| p.project.id.as_str()),
        Some(project_b.as_str()),
        "current_project must switch cleanly to Project B"
    );
    assert_eq!(
        copies
            .iter()
            .map(|c| (c.kind, c.outcome.clone()))
            .collect::<Vec<_>>(),
        vec![
            (InAppCopyKind::Snapshot, Some(CopyOutcome::Kept)),
            (InAppCopyKind::FailedSnapshot, Some(CopyOutcome::Deleted)),
            (InAppCopyKind::Replaced, Some(CopyOutcome::Kept)),
        ]
    );
    assert!(!failed_path.exists());
    assert!(pre_erasure_snap_path.exists() && replaced_new.exists());
    assert!(backups_dir.join(&older_snap).exists());

    // 核实残余行数为 0：目标 project_id、两个 workspace_id、以及 A 的所有实体 ID。
    {
        let s = store.lock().unwrap();
        for id in [
            project_a.as_str(),
            ws_a1.id.as_str(),
            ws_a2.id.as_str(),
            "run-a",
            "task-a",
            "sess-a",
            "batch-a",
            "ck-base-a",
            "ck-removed-a2",
            "call-a",
            "pause-a",
            "git-a",
        ] {
            assert_eq!(
                s.rows_holding_for_test(id),
                vec![],
                "residual core.db rows found for {id}"
            );
        }
        // 全局配置表 100% 完好。
        let global_after: Vec<String> = global_tables_to_check
            .iter()
            .map(|t| s.table_dump_for_test(t))
            .collect();
        assert_eq!(global_after, global_snapshot_before);
        // Project B 记录 100% 完好。
        assert!(s.run_detail("run-b").unwrap().is_some());
        assert!(!s.rows_holding_for_test(&project_b).is_empty());
        assert!(!s.rows_holding_for_test(&ws_b.id).is_empty());
    }

    // 过期独占 Blob 已删；24h 宽限期内的新鲜独占 Blob、共享 Blob 与 Project B 的 Blob 均完好保留。
    assert!(blobs.get(exclusive_blob.id()).is_err());
    assert_eq!(
        blobs.get_verified(fresh_exclusive_blob.id()).unwrap(),
        fresh_exclusive_bytes
    );
    assert_eq!(blobs.get_verified(shared_blob.id()).unwrap(), shared_bytes);
    assert_eq!(blobs.get_verified(other_blob.id()).unwrap(), other_bytes);

    // 派生目录清理精确（A1 + A2 全删，B 完好），磁盘文件 100% 完好。
    assert!(derived_a1.iter().all(|p| !p.exists()));
    assert!(derived_a2.iter().all(|p| !p.exists()));
    assert!(derived_b.iter().all(|p| p.exists()));
    assert_eq!(
        std::fs::read_to_string(root_a1.join("readme.md")).unwrap(),
        "project-a-disk-1"
    );
    assert_eq!(
        std::fs::read_to_string(root_a2.join("notes.md")).unwrap(),
        "project-a-disk-2"
    );
    assert_eq!(
        std::fs::read_to_string(root_b.join("main.rs")).unwrap(),
        "project-b-disk"
    );

    // 账本包含 ProjectErasure 条目。
    let ledger_entries = Ledger::new(&area).entries().unwrap();
    assert!(
        ledger_entries.iter().any(
            |e| matches!(e, Entry::ProjectErasure { project_id, .. } if project_id == &project_a)
        ),
        "{ledger_entries:?}"
    );

    // 非复活证明：关闭核心库 -> 用清除前的快照执行 snapshot_restore::restore -> 重新打开并走启动账本重放。
    drop(workbench);
    drop(svc);
    drop(store);
    crate::snapshot_restore::restore(&area, &pre_erasure_snap_name, SCHEMA_VERSION).unwrap();
    let (mut restored_store, _) = CoreStore::open(area.clone()).unwrap();
    // 刚恢复但尚未重放前，快照里确实有 Project A。
    assert!(
        !restored_store.rows_holding_for_test(&project_a).is_empty(),
        "sanity check: pre-erasure snapshot indeed contained Project A"
    );
    let replayed =
        crate::snapshot_restore::replay_ledger_after_restore(&area, &mut restored_store, &blobs)
            .unwrap();
    assert_eq!(
        replayed,
        Some(1),
        "ProjectErasure ledger entry replayed once"
    );
    crate::snapshot_restore::disable_rules_after_restore(&area, &mut restored_store).unwrap();

    // 重放后 Project A 与全部子 Workspace 残余行数为 0（绝不复活！），Project B 与共享 Blob 完好。
    for id in [project_a.as_str(), ws_a1.id.as_str(), ws_a2.id.as_str()] {
        assert_eq!(
            restored_store.rows_holding_for_test(id),
            vec![],
            "erased project must never resurrect after snapshot restore + ledger replay ({id})"
        );
    }
    assert!(restored_store.run_detail("run-b").unwrap().is_some());
    assert_eq!(blobs.get_verified(shared_blob.id()).unwrap(), shared_bytes);
    let global_after_restore: Vec<String> = global_tables_to_check
        .iter()
        .map(|t| restored_store.table_dump_for_test(t))
        .collect();
    assert_eq!(global_after_restore, global_snapshot_before);

    // 幂等性验证：再次执行 ledger::replay 返回 0 且无副作用。
    assert_eq!(
        crate::ledger::replay(&Ledger::new(&area), &mut restored_store, &blobs).unwrap(),
        0
    );
}

/// 两段耐久语义验证：若提交前写 `ledger/erasures.jsonl` 失败，SQLite 事务回滚，项目数据零丢失。
#[test]
fn ledger_write_failure_aborts_project_erasure_without_modifying_core_store() {
    let (_data, area, store, _blobs, _files, svc) = open_fixture();
    let ws_dir = tempfile::tempdir().unwrap();
    let ws = store
        .lock()
        .unwrap()
        .register_workspace(ws_dir.path().canonicalize().unwrap().to_str().unwrap())
        .unwrap();
    // 在 `<app_data_dir>/ledger` 放置普通文件导致 `create_dir_all(ledger)` 失败。
    std::fs::write(area.root().join("ledger"), b"blocking-file").unwrap();

    let err = svc
        .erase_project(&ws.project_id, &CopyChoice::default())
        .unwrap_err();
    assert!(err.contains("账本"), "{err}");
    assert!(
        !store
            .lock()
            .unwrap()
            .rows_holding_for_test(&ws.project_id)
            .is_empty(),
        "core.db must roll back completely when ledger append fails"
    );
    let existing: HashSet<String> = store
        .lock()
        .unwrap()
        .list_projects(true)
        .unwrap()
        .into_iter()
        .map(|p| p.project.id)
        .collect();
    assert!(existing.contains(&ws.project_id));
}

/// 回归验证：账本中 `ProjectErasure`（该项目引用 `empty_blob`）排在 `ContentCleanup` 之前时，
/// `ledger::replay()` 绝不提前误删 `empty_blob` 磁盘文件，后续 `ContentCleanup` 仍可正常完成且 `empty_blob` 完好可读。
#[test]
fn ledger_replay_project_erasure_before_content_cleanup_preserves_empty_blob() {
    let (_data, area, store, blobs, _files, _svc) = open_fixture();
    let dir_a = tempfile::tempdir().unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let root_a = dir_a.path().canonicalize().unwrap();
    let root_b = dir_b.path().canonicalize().unwrap();

    let empty = crate::trace_cleanup::empty_blob(&blobs).unwrap();
    let prompt_b = blobs.put(b"prompt-b-secret", "text/plain").unwrap();
    let req_b = blobs.put(b"req-b-secret", "application/json").unwrap();
    let resp_b = blobs.put(b"resp-b-secret", "application/json").unwrap();

    let (project_a, ws_a, ws_b) = {
        let mut s = store.lock().unwrap();
        let ws_a = s.register_workspace(root_a.to_str().unwrap()).unwrap();
        let ws_b = s.register_workspace(root_b.to_str().unwrap()).unwrap();
        let pa = ws_a.project_id.clone();

        // Project A 通过检查点条目引用 empty_blob（且此刻没有任何其他项目引用 empty_blob）。
        s.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at)
               VALUES ('{empty_id}', 0, 'application/octet-stream', 500);
             INSERT INTO code_checkpoint (id, workspace_id, root_path, captured_at)
               VALUES ('ck-empty-a', '{ws_a_id}', '{root_a}', 10000);
             INSERT INTO checkpoint_entry (checkpoint_id, path, kind, mode, modified_ns, content_blob, byte_len)
               VALUES ('ck-empty-a', 'empty.txt', 'file', 420, 1, '{empty_id}', 0);",
            empty_id = empty.id(),
            ws_a_id = ws_a.id,
            root_a = root_a.display(),
        ));

        // Project B 有一条待内容清理的已结束 Run。
        s.accept_run(NewRun {
            run_id: "run-b-clean",
            workspace_id: &ws_b.id,
            input: "secret prompt",
            binding: &sample_binding("run-b-clean"),
        })
        .unwrap();
        let att = s
            .begin_attempt("run-b-clean", "POST", "/responses", &req_b, &[])
            .unwrap();
        s.finish_attempt(
            &att.attempt_id,
            &AttemptEnd {
                state: durio_protocol::app::AttemptState::Completed,
                http_status: Some(200),
                usage: &Default::default(),
                error: None,
                response: Some(&resp_b),
                proposed_calls: &[],
            },
        )
        .unwrap();
        s.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at)
               VALUES ('{pb}', {pb_len}, 'text/plain', 500);
             UPDATE turn SET prompt_blob = '{pb}' WHERE id = (SELECT turn_id FROM run WHERE id = 'run-b-clean');",
            pb = prompt_b.id(),
            pb_len = b"prompt-b-secret".len(),
        ));
        s.finish_run("run-b-clean", &RunStatus::Completed, Some("secret output"))
            .unwrap();
        (pa, ws_a, ws_b)
    };

    // 先写 ProjectErasure，再写 ContentCleanup，然后统一重放。
    let ledger = Ledger::new(&area);
    ledger
        .append(&crate::ledger::Entry::ProjectErasure {
            at: 20000,
            project_id: project_a.clone(),
        })
        .unwrap();
    ledger
        .append(&crate::ledger::Entry::ContentCleanup {
            at: 20001,
            run_ids: vec!["run-b-clean".into()],
        })
        .unwrap();

    let mut s = store.lock().unwrap();
    let replayed = crate::ledger::replay(&ledger, &mut s, &blobs).unwrap();
    assert_eq!(replayed, 2, "both ProjectErasure and ContentCleanup replay");
    assert_eq!(s.rows_holding_for_test(&project_a), vec![]);
    assert_eq!(s.rows_holding_for_test(&ws_a.id), vec![]);
    let detail_b = s.run_detail("run-b-clean").unwrap().unwrap();
    assert!(
        detail_b.run.content_cleared_at.is_some(),
        "ContentCleanup must succeed after ProjectErasure"
    );
    assert!(!s.rows_holding_for_test(&ws_b.id).is_empty());
    // 关键断言：empty_blob 磁盘文件未被 ProjectErasure 误删，依然完好可读。
    assert_eq!(blobs.get_verified(empty.id()).unwrap(), b"");
}

/// 预演与存储占用对不可读派生目录如实返回告警且不重复上报同一路径。
#[test]
fn preview_and_storage_usage_surface_deduplicated_warnings_for_unreadable_dirs() {
    use std::os::unix::fs::PermissionsExt;

    struct RestoreMode(PathBuf);
    impl Drop for RestoreMode {
        fn drop(&mut self) {
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
        }
    }

    let (_data, area, store, _blobs, _files, svc) = open_fixture();
    let ws_dir = tempfile::tempdir().unwrap();
    let ws = store
        .lock()
        .unwrap()
        .register_workspace(ws_dir.path().canonicalize().unwrap().to_str().unwrap())
        .unwrap();
    let locked = area
        .provider_dir("pi-sdk", &ws.id)
        .unwrap()
        .join("unreadable-sub");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::write(locked.join("secret.bin"), b"data").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _guard = RestoreMode(locked.clone());

    let locked_str = locked.display().to_string();
    let preview = svc.preview_project_erasure(&ws.project_id).unwrap();
    assert!(
        preview.warnings.iter().any(|w| w.contains(&locked_str)),
        "preview must surface unreadable derived dir warnings: {:?}",
        preview.warnings
    );
    let preview_unique: HashSet<&String> = preview.warnings.iter().collect();
    assert_eq!(
        preview_unique.len(),
        preview.warnings.len(),
        "preview warnings must be deduplicated: {:?}",
        preview.warnings
    );

    let usage = svc.storage_usage(&ws.project_id).unwrap();
    assert!(
        usage.warnings.iter().any(|w| w.contains(&locked_str)),
        "storage_usage must surface unreadable dir warnings: {:?}",
        usage.warnings
    );
    let usage_unique: HashSet<&String> = usage.warnings.iter().collect();
    assert_eq!(
        usage_unique.len(),
        usage.warnings.len(),
        "storage_usage warnings must be deduplicated across project/global/root walks: {:?}",
        usage.warnings
    );
}

/// 规格 154 Seam C 跨票统一生命周期测试（票 155 + 票 157 + 票 159）：
/// 在同一核心库同时填入 155（`global_instructions` + `workspace_instruction_override`）、
/// 157（`replace_operation` + `replace_checkpoint_entry` + 非空 `replace_undo_attempt` + 共享与独占 `before_blob`）
/// 与 159（`registered` 与 `cloning` 两态 `clone_operation`），完整走通：
/// `create_backup_with_sources`（防线 ③） -> `inspect_backup` -> `erase_project`（三张特性表零残余、
/// 全局指令／共享 `before_blob`／磁盘仓库目录完好、快照恢复＋账本重放绝不复活）
/// -> `restore_backup` -> 重开（`CloneService::reconcile_unfinished` 将 `cloning` 核对为 `unknown`，
/// 且 `PRAGMA foreign_key_check == 0`）。
#[test]
fn seam_c_unified_155_157_159_backup_erasure_ledger_and_restore_reconcile() {
    use durio_protocol::app::FullBackupRestoreOutcome;
    use durio_protocol::clone::CloneStatus;
    use durio_protocol::replace::{ReplaceOperationStatus, ReplaceUndoMode};

    use crate::clone::{CloneDeps, CloneService};
    use crate::full_backup::{create_backup_with_sources, inspect_backup, restore_backup};
    use crate::lifecycle::Lifecycle;
    use crate::model_service::ModelSources;
    use crate::store::{UndoAttemptItem, UndoItemOutcome};
    use crate::test_support::FakeCredentials;
    use crate::toolchain::{Locations, LoginShell, Toolchain};

    let (data, area, store, blobs, _files, svc) = open_fixture();
    let outside = tempfile::tempdir().unwrap();
    let home = outside.path().join("home");
    let backup_parent = outside.path().join("backups");
    let dir_a = outside.path().join("repo-a-cloned");
    let dir_b = outside.path().join("repo-b");
    let staging_b = outside.path().join(".durio-clone-b.partial");
    std::fs::create_dir_all(home.join("Library").join("Keychains")).unwrap();
    std::fs::create_dir_all(&backup_parent).unwrap();
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    std::fs::create_dir_all(&staging_b).unwrap();
    std::fs::write(dir_a.join("SENTINEL.txt"), b"cloned-disk-repo-intact\n").unwrap();
    std::fs::write(dir_b.join("main.rs"), b"fn main() {}\n").unwrap();

    let root_a = dir_a.canonicalize().unwrap();
    let root_b = dir_b.canonicalize().unwrap();
    let staging_b_real = staging_b.canonicalize().unwrap();
    let parent_real = outside.path().canonicalize().unwrap();

    let (project_a, ws_a, project_b, ws_b) = {
        let mut s = store.lock().unwrap();
        let ws_a = s.register_workspace(root_a.to_str().unwrap()).unwrap();
        let ws_b = s.register_workspace(root_b.to_str().unwrap()).unwrap();
        (ws_a.project_id.clone(), ws_a, ws_b.project_id.clone(), ws_b)
    };

    // 构造共享 before_blob（被 Project A 与 Project B 的 replace_checkpoint_entry 共同引用）与 A 独占过期 Blob。
    let shared_bytes = b"seam-c-shared-replace-before\n";
    let exclusive_bytes = b"seam-c-exclusive-replace-before\n";
    let shared_blob = blobs.put(shared_bytes, "application/octet-stream").unwrap();
    let exclusive_blob = blobs
        .put(exclusive_bytes, "application/octet-stream")
        .unwrap();
    // 回拨独占 Blob 的 mtime 超过 24 小时宽限期，确保 erase_project 立即回收它同时保住共享 Blob。
    std::fs::File::open(blobs.path_for_test(exclusive_blob.id()))
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(2 * 86_400))
        .unwrap();

    let global_text = "Seam C 全局指令：绝不编造未验证结果";
    let undo_items_json = serde_json::to_string(&vec![UndoAttemptItem {
        entry_id: 1,
        workspace_id: ws_a.id.clone(),
        root_path: root_a.display().to_string(),
        rel_path: "shared.txt".into(),
        before_disk: Some(FileVersion {
            sha256: "after-sha-a".into(),
            size: 12,
        }),
        expected_after: Some(FileVersion {
            sha256: "after-sha-a".into(),
            size: 12,
        }),
        outcome: Some(UndoItemOutcome::Restored {
            version: FileVersion {
                sha256: shared_blob.id().to_owned(),
                size: shared_bytes.len() as u64,
            },
        }),
        detail: None,
    }])
    .unwrap();

    let vol = "00112233445566778899AABBCCDDEEFF";
    {
        let mut s = store.lock().unwrap();
        // 155: 保存全局指令（安全明文）与双项目 workspace_instruction_override。
        s.save_global_instructions(global_text, true).unwrap();
        s.set_workspace_instruction_override(&ws_a.id, "AGENTS.md", false)
            .unwrap();
        s.set_workspace_instruction_override(&ws_a.id, ".durio/rules/rust.md", false)
            .unwrap();
        s.set_workspace_instruction_override(&ws_b.id, "AGENTS.md", false)
            .unwrap();

        // 157 + 159: 写入 blob、replace_operation、replace_checkpoint_entry、非空 replace_undo_attempt，
        // 以及 clone_operation（Project A: registered；Project B: cloning 未收束）。
        s.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) VALUES
               ('{sh_id}', {sh_len}, 'application/octet-stream', 500),
               ('{ex_id}', {ex_len}, 'application/octet-stream', 500);

             INSERT INTO replace_operation (
                 id, project_id, scope_kind, workspace_id, query_text, replacement,
                 case_sensitive, whole_word, regex, include_globs, exclude_globs,
                 include_ignored, scope_limited, dirty_buffers, status, created_at, ended_at
             ) VALUES
               ('rop-a', '{project_a}', 'currentWorkspace', '{ws_a_id}', 'old', 'new',
                0, 0, 0, '[]', '[]', 0, 0, '[]', 'partiallyUndone', 10000, 10010),
               ('rop-b', '{project_b}', 'currentWorkspace', '{ws_b_id}', 'old', 'new',
                0, 0, 0, '[]', '[]', 0, 0, '[]', 'applied', 10000, 10010);

             INSERT INTO replace_checkpoint_entry (
                 operation_id, seq, workspace_id, root_path, root_volume, root_object,
                 rel_path, before_blob, expected_before_sha256, expected_before_size,
                 after_sha256, after_size, encoding, mixed_eol, replaced_count,
                 status, requested_at, ended_at
             ) VALUES
               ('rop-a', 0, '{ws_a_id}', '{root_a}', X'{vol}', 101,
                'shared.txt', '{sh_id}', '{sh_id}', {sh_len},
                'after-sha-a', 12, 'utf8', 0, 1, 'restored', 10000, 10005),
               ('rop-a', 1, '{ws_a_id}', '{root_a}', X'{vol}', 101,
                'exclusive.txt', '{ex_id}', '{ex_id}', {ex_len},
                'after-sha-ex', 12, 'utf8', 0, 1, 'applied', 10000, 10006),
               ('rop-b', 0, '{ws_b_id}', '{root_b}', X'{vol}', 202,
                'shared.txt', '{sh_id}', '{sh_id}', {sh_len},
                'after-sha-b', 12, 'utf8', 0, 1, 'applied', 10000, 10007);

             INSERT INTO replace_undo_attempt (
                 id, operation_id, mode, status, requested_at, ended_at, items_json
             ) VALUES (
                 'rundo-a', 'rop-a', '{mode}', 'partiallyUndone', 10020, 10025, '{undo_json}'
             );

             INSERT INTO clone_operation (
                 id, source_url, parent_path, parent_volume, parent_object, folder_name,
                 staging_path, staging_volume, staging_object, target_path, target_volume, target_object,
                 placement_mode, project_id, workspace_id, status, staging_retained, started_at, ended_at
             ) VALUES
               ('clone-a-reg', 'https://example.invalid/org/repo-a.git', '{parent}', X'{vol}', 1, 'repo-a-cloned',
                '{parent}/.durio-clone-a.partial', X'{vol}', 2, '{root_a}', X'{vol}', 3,
                'newProject', '{project_a}', '{ws_a_id}', 'registered', 0, 10030, 10035),
               ('clone-b-cloning', 'https://example.invalid/org/repo-b-next.git', '{parent}', X'{vol}', 1, 'repo-b-next',
                '{staging_b}', X'{vol}', 4, '{parent}/repo-b-next', NULL, NULL,
                'addToProject', '{project_b}', NULL, 'cloning', 1, 10040, NULL);",
            sh_id = shared_blob.id(),
            sh_len = shared_bytes.len(),
            ex_id = exclusive_blob.id(),
            ex_len = exclusive_bytes.len(),
            ws_a_id = ws_a.id,
            ws_b_id = ws_b.id,
            root_a = root_a.display(),
            root_b = root_b.display(),
            mode = serde_json::to_value(ReplaceUndoMode::CleanOnly)
                .unwrap()
                .as_str()
                .unwrap(),
            undo_json = undo_items_json.replace('\'', "''"),
            parent = parent_real.display(),
            staging_b = staging_b_real.display(),
        ));
    }

    // 1. 经防线 ③ 创建完整备份并核验 inspect_backup 完好。
    let creds = Arc::new(FakeCredentials::default());
    let sources = Arc::new(ModelSources::new(
        Box::new(|_| None),
        creds,
        "durio.test.seam-c".into(),
    ));
    sources.known_secrets().learn("sk-seam-c-unrelated-secret");
    let protected = ProtectedDirs::new(&home, area.root());
    let created = create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        &backup_parent,
        "0.1.0-seam-c",
        &sources,
    )
    .unwrap();
    let backup_dir = PathBuf::from(&created.directory);
    let inspection = inspect_backup(&backup_dir, &area, SCHEMA_VERSION, &sources).unwrap();
    assert!(inspection.valid, "{inspection:?}");
    assert!(inspection.missing_blobs.is_empty());

    // 2. 制作清除前快照（VACUUM INTO）以验证快照恢复＋账本重放绝不复活 Project A 的 155/157/159 行。
    let backups_dir = area.backups_dir();
    std::fs::create_dir_all(&backups_dir).unwrap();
    let now_sec = (crate::shared::now_millis() / 1000) as u64 + 10;
    let pre_erasure_snap_name = {
        let ts = uuid::Timestamp::from_unix(uuid::NoContext, now_sec, 0);
        format!("core-v{SCHEMA_VERSION}-{}.db", uuid::Uuid::new_v7(ts))
    };
    let pre_erasure_snap_path = backups_dir.join(&pre_erasure_snap_name);
    store.lock().unwrap().inject_failure_for_test(&format!(
        "VACUUM INTO '{}';",
        pre_erasure_snap_path.display()
    ));

    // 3. 彻底清除 Project A（Project B 的 cloning 克隆不阻断 Project A）。
    let erased = svc
        .erase_project(&project_a, &CopyChoice::default())
        .unwrap();
    assert!(
        matches!(erased, EraseProjectOutcome::Erased { .. }),
        "erase_project(Project A) should succeed: {erased:?}"
    );
    {
        let s = store.lock().unwrap();
        for id in [
            project_a.as_str(),
            ws_a.id.as_str(),
            "rop-a",
            "rundo-a",
            "clone-a-reg",
        ] {
            assert_eq!(
                s.rows_holding_for_test(id),
                Vec::<(String, String)>::new(),
                "zero residual rows permitted for {id} across 155/157/159 tables"
            );
        }
        assert_eq!(s.global_instructions().unwrap().content, global_text);
        assert_eq!(
            s.workspace_instruction_overrides(&ws_b.id)
                .unwrap()
                .get("AGENTS.md"),
            Some(&false)
        );
        assert!(s.replace_operation("rop-b").unwrap().is_some());
        assert!(s.clone_operation("clone-b-cloning").unwrap().is_some());
        assert_eq!(s.foreign_key_violations_for_test(), Vec::<String>::new());
    }
    // 共享 before_blob、全局指令与 Project A 磁盘仓库目录 100% 完好；A 独占过期 Blob 已回收。
    assert_eq!(
        blobs.get_verified(shared_blob.id()).unwrap(),
        shared_bytes,
        "shared before_blob must survive erasing Project A"
    );
    assert!(
        blobs.get(exclusive_blob.id()).is_err(),
        "aged exclusive before_blob of Project A should be collected"
    );
    assert_eq!(
        std::fs::read(root_a.join("SENTINEL.txt")).unwrap(),
        b"cloned-disk-repo-intact\n",
        "erasing Project A must NEVER touch cloned repo files on disk"
    );

    // 4. 快照恢复 + 账本重放：Project A 的 155/157/159 行绝不复活！
    drop(svc);
    drop(store);
    crate::snapshot_restore::restore(&area, &pre_erasure_snap_name, SCHEMA_VERSION).unwrap();
    let (mut snap_store, _) = CoreStore::open(area.clone()).unwrap();
    assert!(!snap_store.rows_holding_for_test(&project_a).is_empty());
    let replayed =
        crate::snapshot_restore::replay_ledger_after_restore(&area, &mut snap_store, &blobs)
            .unwrap();
    assert_eq!(replayed, Some(1));
    for id in [
        project_a.as_str(),
        ws_a.id.as_str(),
        "rop-a",
        "rundo-a",
        "clone-a-reg",
    ] {
        assert_eq!(
            snap_store.rows_holding_for_test(id),
            Vec::<(String, String)>::new(),
            "erased Project A row {id} must never resurrect after snapshot restore + ledger replay"
        );
    }
    assert_eq!(
        snap_store.global_instructions().unwrap().content,
        global_text
    );
    assert_eq!(blobs.get_verified(shared_blob.id()).unwrap(), shared_bytes);
    assert_eq!(
        snap_store.foreign_key_violations_for_test(),
        Vec::<String>::new()
    );
    drop(snap_store);
    drop(data);

    // 5. 从第 1 步完整备份恢复到全新应用数据区 -> 重开 -> reconcile_unfinished -> foreign_key_check == 0。
    let restore_root = outside.path().join("restored-app-data");
    std::fs::create_dir_all(&restore_root).unwrap();
    let restore_area = Arc::new(AppDataArea::acquire(&restore_root).unwrap());
    let restore_blobs = BlobStore::new(restore_area.clone());
    let restored = restore_backup(
        &restore_area,
        &restore_blobs,
        &backup_dir,
        SCHEMA_VERSION,
        &sources,
        false,
    )
    .unwrap();
    assert!(
        matches!(restored, FullBackupRestoreOutcome::Restored { .. }),
        "restore_backup should succeed: {restored:?}"
    );

    let (reopened_store, _) = CoreStore::open(restore_area.clone()).unwrap();
    assert_eq!(
        reopened_store.foreign_key_violations_for_test(),
        Vec::<String>::new(),
        "PRAGMA foreign_key_check must return 0 violations right after restore_backup reopen"
    );
    assert_eq!(
        reopened_store.global_instructions().unwrap().content,
        global_text
    );
    assert_eq!(
        reopened_store
            .workspace_instruction_overrides(&ws_a.id)
            .unwrap()
            .get(".durio/rules/rust.md"),
        Some(&false)
    );
    let restored_rop_a = reopened_store.replace_operation("rop-a").unwrap().unwrap();
    assert_eq!(
        restored_rop_a.status,
        ReplaceOperationStatus::PartiallyUndone
    );
    assert_eq!(reopened_store.replace_entries("rop-a").unwrap().len(), 2);
    assert_eq!(
        reopened_store.replace_undo_attempts("rop-a").unwrap().len(),
        1
    );
    assert_eq!(
        restore_blobs.get_verified(shared_blob.id()).unwrap(),
        shared_bytes
    );

    // 运行启动克隆核对：cloning -> unknown（且披露 staging_retained == true），registered 保持不变。
    let reopened_store = Arc::new(Mutex::new(reopened_store));
    let restore_wb = Arc::new(Workbench::new(
        reopened_store.clone(),
        ProtectedDirs::new(&home, restore_area.root()),
    ));
    let exec_home = outside.path().join("exec-home");
    std::fs::create_dir_all(&exec_home).unwrap();
    let toolchain = Arc::new(Toolchain::new(
        reopened_store.clone(),
        Locations {
            home: home.clone(),
            homebrew: outside.path().join("no-homebrew"),
            command_line_tools: outside.path().join("no-clt"),
            bundled_node: outside.path().join("no-node"),
            control: vec![restore_area.root().to_path_buf()],
            temp_roots: vec![PathBuf::from("/private/tmp")],
            exec_home,
            login_shell: LoginShell {
                program: Err("test".into()),
                timeout: Duration::from_secs(1),
            },
        },
    ));
    let clone_svc = CloneService::new(CloneDeps {
        store: reopened_store.clone(),
        workbench: restore_wb,
        toolchain,
        known_secrets: restore_area.logs().secrets.clone(),
        lifecycle: Arc::new(Lifecycle::default()),
        notify: Arc::new(|_| {}),
        home,
    });
    let reconciled = clone_svc.reconcile_unfinished().unwrap();
    assert_eq!(reconciled.len(), 1);
    assert_eq!(reconciled[0].id, "clone-b-cloning");
    assert_eq!(reconciled[0].status, CloneStatus::Unknown);
    assert!(reconciled[0].staging_retained);
    assert!(reconciled[0].ended_at.is_some());

    let reg_after = clone_svc.operation("clone-a-reg").unwrap().unwrap();
    assert_eq!(reg_after.status, CloneStatus::Registered);
    assert_eq!(
        reopened_store
            .lock()
            .unwrap()
            .foreign_key_violations_for_test(),
        Vec::<String>::new(),
        "PRAGMA foreign_key_check must return 0 violations after reconcile_unfinished"
    );
}
