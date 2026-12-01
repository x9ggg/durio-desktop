//! 票 157 接缝 ① 测试：
//! - Schema v56 -> v57 非空库迁移 + `PRAGMA foreign_key_check`；
//! - 预览与执行同源匹配器（正则捕获组、超 200 字符长匹配、脏缓冲实时内容、上限与不可用工作目录范围受限）；
//! - UTF-8／UTF-8 BOM／UTF-16 LE BOM／UTF-16 BE BOM／非 BMP／混合 LF+CRLF 字节保真；
//! - 两段式耐久顺序（先落 `before_blob` 与 `pending` 再写盘）、持久化失败立即中止零新写盘、崩溃恢复三态分类；
//! - 实时 `EditorWrite` 交接（不走 `WriteFirst`）、变脏跳过、只读／禁区链接／版本漂移／busy 二次确认仅放行子集；
//! - 撤销替换三重预检（磁盘版本、`DirectoryIdentity` 同对象允许／异对象拒绝、实时编辑器非脏）、默认整批暂缓、
//!   「仅恢复干净项」临发布复核、重复撤销幂等与脏缓冲 `⌘Z` 提示；
//! - 零污染 `change_batch`、`BatchWriters` 混合来源归因与 Agent 恢复保护；
//! - 5 GB／30 天共享保留预算（Blob 去重、Held 与在途撤销事务内保护、`cleared` 不可恢复）；
//! - 跨项目／Trace 共享 Blob 清除保护与完整备份／恢复保留替换检查点。

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_protocol::app::{
    AcceptScope, BufferGateEvent, ChangeSource, ConflictChoice, CopyChoice, EditorProbeAnswer,
    EraseProjectOutcome, EraseProjectRefusal, ExecutionBlockerKind, FileOperation,
    FileOperationOutcome, FileVersion, ListDirectory, LiveGateFile, OpenWorkspace,
    RelocateWorkspace, RemoveWorkspace, RemoveWorkspaceRefusal, RestoreConflict,
    RestoreItemOutcome, RestoreOutcome, SearchQuery, SearchScope,
};
use durio_protocol::replace::{
    ApplyReplaceOutcome, ApplyReplaceRequest, DirtyBufferInput, DirtyBufferReplacedItem,
    ReplaceBusyTarget, ReplaceEntryStatus, ReplaceFileTarget, ReplaceOperationStatus,
    ReplacePreviewOutcome, ReplacePreviewRequest, ReplacePreviewSource, ReplaceSkipReason,
    ReplaceUndoConflictReason, ReplaceUndoMode, ReplaceUndoRefusal, ReplaceUndoStatus,
    UndoReplaceOutcome, UndoReplaceRequest,
};

use super::*;
use crate::blob_store::BlobStore;
use crate::buffers::Buffers;
use crate::checkpoint_retention::{Limits as RetentionLimits, Retention};
use crate::data_area::AppDataArea;
use crate::editor::version;
use crate::file_watch::FileWatch;
use crate::model_service::ModelSources;
use crate::project_erasure::ProjectErasure;
use crate::project_files::{Limits, ProjectFiles};
use crate::restore::Restore;
use crate::review::tests::fx as review_fx;
use crate::run_manager::UiEvent;
use crate::store::{CoreStore, SCHEMA_VERSION};
use crate::workspace::{ProtectedDirs, Workbench};
use crate::write_lease::WriteCoordinator;

struct Fx {
    _base: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    ws: PathBuf,
    ws2: PathBuf,
    outside: PathBuf,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    workbench: Arc<Workbench>,
    project_files: Arc<ProjectFiles>,
    writes: Arc<WriteCoordinator>,
    buffers: Arc<Buffers>,
    busy: Arc<Mutex<HashMap<String, Vec<String>>>>,
    gates: Arc<Mutex<Vec<BufferGateEvent>>>,
    replace: Arc<ReplaceService>,
    project_id: String,
    workspace_id: String,
}

impl Fx {
    async fn new() -> Self {
        Self::with_retention(RETENTION_LIMITS).await
    }

    async fn with_retention(retention_limits: RetentionLimits) -> Self {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let home = root.join("home");
        fs::create_dir_all(home.join("Library").join("Keychains")).unwrap();
        let data = root.join("apps").join("durio-data");
        fs::create_dir_all(&data).unwrap();
        let ws = root.join("ws1");
        let ws2 = root.join("ws2");
        let outside = root.join("outside");
        fs::create_dir_all(&ws).unwrap();
        fs::create_dir_all(&ws2).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let area = Arc::new(AppDataArea::acquire(&data).unwrap());
        let (opened_store, _) = CoreStore::open(area.clone()).unwrap();
        let store = Arc::new(Mutex::new(opened_store));
        let blobs = Arc::new(BlobStore::new(area.clone()));
        let protected = ProtectedDirs::new(&home, area.root());
        let workbench = Arc::new(Workbench::new(store.clone(), protected));
        let writes = WriteCoordinator::new();
        let project_files = Arc::new(ProjectFiles::new(
            workbench.clone(),
            writes.clone(),
            Box::new(|p| fs::remove_file(p).or_else(|_| fs::remove_dir_all(p))),
        ));
        let gates = Arc::new(Mutex::new(Vec::new()));
        let sink = gates.clone();
        let buffers = Buffers::new(
            store.clone(),
            Arc::new(move |event: UiEvent| {
                if let UiEvent::BufferGate(gate) = event {
                    sink.lock().unwrap().push(gate);
                }
            }),
        );
        let busy: Arc<Mutex<HashMap<String, Vec<String>>>> = Arc::new(Mutex::new(HashMap::new()));
        let busy_reader = busy.clone();
        let busy_provider: BusyProvider = Arc::new(move |ws_id| {
            busy_reader
                .lock()
                .unwrap()
                .get(ws_id)
                .cloned()
                .unwrap_or_default()
        });
        let replace = Arc::new(ReplaceService::with_retention_limits(
            store.clone(),
            blobs.clone(),
            workbench.clone(),
            project_files.clone(),
            buffers.clone(),
            writes.clone(),
            busy_provider,
            retention_limits,
        ));

        let OpenWorkspace::Opened { view, project, .. } =
            workbench.open(async { Ok(Some(ws.clone())) }).await
        else {
            panic!("opening primary workspace should succeed");
        };
        let workspace_id = view.workspace.id;
        let project_id = project.id;

        Self {
            _base: base,
            root,
            home,
            ws,
            ws2,
            outside,
            area,
            store,
            blobs,
            workbench,
            project_files,
            writes,
            buffers,
            busy,
            gates,
            replace,
            project_id,
            workspace_id,
        }
    }

    fn write(&self, rel: &str, bytes: &[u8]) {
        let path = self.ws.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        fs::read(self.ws.join(rel)).unwrap()
    }

    fn version(&self, rel: &str) -> FileVersion {
        version(&self.read(rel))
    }

    fn set_busy(&self, ws_id: &str, paths: &[&str]) {
        self.busy.lock().unwrap().insert(
            ws_id.to_owned(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
        );
    }

    fn query(&self, text: &str, regex: bool) -> SearchQuery {
        SearchQuery {
            text: text.to_owned(),
            case_sensitive: false,
            whole_word: false,
            regex,
            include: Vec::new(),
            exclude: Vec::new(),
            include_ignored: false,
            scope: Some(SearchScope::CurrentWorkspace {
                workspace_id: self.workspace_id.clone(),
            }),
        }
    }

    fn preview_disk(&self, query: SearchQuery, replacement: &str) -> ReplacePreviewOutcome {
        self.replace
            .preview(&ReplacePreviewRequest {
                query,
                replacement: replacement.to_owned(),
                dirty_buffers: Vec::new(),
            })
            .unwrap()
    }

    async fn apply_from_preview(
        &self,
        query: SearchQuery,
        replacement: &str,
        files: &[ReplaceFilePreview],
    ) -> ApplyReplaceOutcome {
        let targets = files
            .iter()
            .filter(|f| f.source == ReplacePreviewSource::Disk)
            .map(|f| ReplaceFileTarget {
                workspace_id: f.workspace_id.clone(),
                path: f.path.clone(),
                expected_version: f.version.clone(),
                match_indices: None,
            })
            .collect();
        self.replace
            .apply(&ApplyReplaceRequest {
                project_id: self.project_id.clone(),
                query,
                replacement: replacement.to_owned(),
                targets,
                force_busy_targets: Vec::new(),
                scope_limited: false,
                dirty_buffers: Vec::new(),
            })
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn v56_to_v57_migration_preserves_existing_data_and_passes_foreign_key_check() {
    let fx = Fx::new().await;
    fx.write("seed.txt", b"hello\n");
    {
        let mut store = fx.store.lock().unwrap();
        store
            .save_global_instructions("Keep global rule", true)
            .unwrap();
        // 回退至 schema v56（移除 v57 三张表并重置 user_version = 56），模拟真实非空旧库升级。
        store.revert_replace_checkpoints_for_test();
        store.inject_failure_for_test("PRAGMA user_version = 56;");
    }

    let (reopened, _) = CoreStore::open(fx.area.clone()).unwrap();
    const {
        assert!(SCHEMA_VERSION >= 57);
    }
    assert_eq!(reopened.schema_version_for_test(), SCHEMA_VERSION);
    assert_eq!(
        reopened.global_instructions().unwrap().content,
        "Keep global rule",
        "existing v56 data must survive v56 -> v57 upgrade"
    );
    assert_eq!(
        reopened.foreign_key_violations_for_test(),
        Vec::<String>::new(),
        "PRAGMA foreign_key_check must return 0 violations after v56 -> v57 migration"
    );
    assert_eq!(reopened.row_count_for_test("replace_operation"), 0);
    assert_eq!(reopened.row_count_for_test("replace_checkpoint_entry"), 0);
    assert_eq!(reopened.row_count_for_test("replace_undo_attempt"), 0);
}

#[tokio::test]
async fn preview_and_apply_share_single_source_matcher_for_regex_long_matches_and_dirty_buffers() {
    let fx = Fx::new().await;
    let long_tail = "z".repeat(260);
    let long_line = format!("item(alpha_{long_tail}, 42)\n");
    fx.write("disk.txt", long_line.as_bytes());
    fx.write("literal.txt", b"foo bar foo\n");
    fx.write("dirty.txt", b"disk_only_token\n");

    // 1. 正则捕获组 + 超 200 字符长匹配：预览与写盘共用同一匹配器，绝不从截断片段反推。
    let regex_query = fx.query(r"item\((alpha_z+), (\d+)\)", true);
    let ReplacePreviewOutcome::Previewed {
        files,
        scope_limited,
        ..
    } = fx.preview_disk(regex_query.clone(), "renamed($2, $1, $$)")
    else {
        panic!("regex preview should succeed");
    };
    assert!(!scope_limited);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "disk.txt");
    let ApplyReplaceOutcome::Completed { applied, .. } = fx
        .apply_from_preview(regex_query, "renamed($2, $1, $$)", &files)
        .await
    else {
        panic!("regex apply should succeed");
    };
    assert_eq!(applied.len(), 1);
    assert_eq!(
        String::from_utf8(fx.read("disk.txt")).unwrap(),
        format!("renamed(42, alpha_{long_tail}, $)\n"),
        "full >200-char match must expand regex capture groups without snippet truncation"
    );

    // 2. 非正则模式下 `$1` 保持字面量，不做捕获组展开。
    let lit_query = fx.query("foo", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(lit_query.clone(), "$1")
    else {
        panic!("literal preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { applied, .. } =
        fx.apply_from_preview(lit_query, "$1", &files).await
    else {
        panic!("literal apply should succeed");
    };
    assert_eq!(applied.len(), 1);
    assert_eq!(fx.read("literal.txt"), b"$1 bar $1\n");

    // 3. 未保存脏缓冲：按编辑器实时文本 + revision 扫描，命中仅存在于未保存修改中的内容，并返回完整替换文本。
    let dirty_long = format!("unsaved(key_{long_tail})");
    let dirty_query = fx.query(r"unsaved\((key_z+)\)", true);
    let dirty_input = DirtyBufferInput {
        workspace_id: fx.workspace_id.clone(),
        path: "dirty.txt".to_owned(),
        target: fx.ws.join("dirty.txt").display().to_string(),
        text: format!("{dirty_long}\n"),
        base: fx.version("dirty.txt"),
        revision: 7,
        generation: 3,
    };
    let ReplacePreviewOutcome::Previewed { files, .. } = fx
        .replace
        .preview(&ReplacePreviewRequest {
            query: dirty_query,
            replacement: "saved[$1]".to_owned(),
            dirty_buffers: vec![dirty_input],
        })
        .unwrap()
    else {
        panic!("dirty buffer preview should succeed");
    };
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].source, ReplacePreviewSource::DirtyBuffer);
    assert_eq!(files[0].revision, Some(7));
    assert_eq!(files[0].generation, Some(3));
    assert_eq!(
        files[0].matches[0].replacement_text.as_deref(),
        Some(format!("saved[key_{long_tail}]").as_str()),
        "dirty buffer match must deliver full untruncated replacement text"
    );
}

#[tokio::test]
async fn preview_marks_scope_limited_on_search_limits_and_unavailable_workspaces() {
    let fx = Fx::new().await;
    fx.write("a.txt", b"hit hit hit\n");
    fx.write("b.txt", b"hit hit hit\n");

    let query = fx.query("hit", false);
    let ReplacePreviewOutcome::Previewed {
        scope_limited,
        scope_limit_reasons,
        stats,
        ..
    } = fx
        .replace
        .preview_within(
            &ReplacePreviewRequest {
                query,
                replacement: "ok".to_owned(),
                dirty_buffers: Vec::new(),
            },
            Limits {
                matches: 2,
                files: 100,
                time: Duration::from_secs(30),
            },
        )
        .unwrap()
    else {
        panic!("limit preview should return Previewed");
    };
    assert!(scope_limited);
    assert!(stats.limit.is_some());
    assert!(
        scope_limit_reasons
            .iter()
            .any(|r| r.contains("仅替换当前已预览范围")),
        "{scope_limit_reasons:?}"
    );

    // 添加第二个工作目录后将其删除，使项目范围预览跳过不可用工作目录并标 scope_limited。
    let added = fx
        .workbench
        .add_workspace(&fx.project_id, async { Ok(Some(fx.ws2.clone())) })
        .await;
    assert!(matches!(
        added,
        durio_protocol::app::AddWorkspace::Added { .. }
    ));
    fs::remove_dir_all(&fx.ws2).unwrap();

    let project_query = SearchQuery {
        scope: Some(SearchScope::WholeProject {
            project_id: fx.project_id.clone(),
        }),
        ..fx.query("hit", false)
    };
    let ReplacePreviewOutcome::Previewed {
        scope_limited,
        scope_limit_reasons,
        stats,
        ..
    } = fx.preview_disk(project_query, "ok")
    else {
        panic!("project preview with unavailable workspace should succeed with warning");
    };
    assert!(scope_limited);
    assert_eq!(stats.skipped_workspaces.len(), 1);
    assert!(
        scope_limit_reasons
            .iter()
            .any(|r| r.contains("不可用工作目录")),
        "{scope_limit_reasons:?}"
    );
}

#[tokio::test]
async fn apply_and_undo_preserve_utf8_utf16_bom_non_bmp_and_mixed_eol_byte_for_byte() {
    let fx = Fx::new().await;

    // 1. UTF-8 BOM + 非 BMP 字符 + 混合 CRLF / LF 未改动行
    let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
    utf8_bom.extend_from_slice("第一行 😀 keep\r\n第二行 old 𠀀\n第三行 tail\r\n".as_bytes());
    fx.write("utf8_bom.txt", &utf8_bom);

    // 2. UTF-16 LE BOM + 非 BMP 代理对 + 混合行尾
    let utf16_src = "α 😀\r\nold 𠀀\nend\r\n";
    let mut utf16_le = vec![0xFF, 0xFE];
    for u in utf16_src.encode_utf16() {
        utf16_le.extend_from_slice(&u.to_le_bytes());
    }
    fx.write("utf16_le.txt", &utf16_le);

    // 3. UTF-16 BE BOM + 非 BMP 代理对 + 混合行尾
    let mut utf16_be = vec![0xFE, 0xFF];
    for u in utf16_src.encode_utf16() {
        utf16_be.extend_from_slice(&u.to_be_bytes());
    }
    fx.write("utf16_be.txt", &utf16_be);

    let query = fx.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(query.clone(), "new")
    else {
        panic!("preview should succeed");
    };
    assert_eq!(files.len(), 3);

    let ApplyReplaceOutcome::Completed {
        operation_id,
        applied,
        ..
    } = fx.apply_from_preview(query, "new", &files).await
    else {
        panic!("apply should succeed");
    };
    assert_eq!(applied.len(), 3);

    // 验证 UTF-8 BOM 与每一行原行尾逐字节保留
    let mut expected_utf8 = vec![0xEF, 0xBB, 0xBF];
    expected_utf8.extend_from_slice("第一行 😀 keep\r\n第二行 new 𠀀\n第三行 tail\r\n".as_bytes());
    assert_eq!(fx.read("utf8_bom.txt"), expected_utf8);

    // 验证 UTF-16 LE BOM 与 UTF-16 BE BOM 逐字节保留
    let utf16_after = "α 😀\r\nnew 𠀀\nend\r\n";
    let mut expected_le = vec![0xFF, 0xFE];
    let mut expected_be = vec![0xFE, 0xFF];
    for u in utf16_after.encode_utf16() {
        expected_le.extend_from_slice(&u.to_le_bytes());
        expected_be.extend_from_slice(&u.to_be_bytes());
    }
    assert_eq!(fx.read("utf16_le.txt"), expected_le);
    assert_eq!(fx.read("utf16_be.txt"), expected_be);

    // 撤销后逐字节恢复原文件（含 BOM 与混合行尾）
    let UndoReplaceOutcome::Completed {
        status, restored, ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo should succeed");
    };
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 3);
    assert_eq!(fx.read("utf8_bom.txt"), utf8_bom);
    assert_eq!(fx.read("utf16_le.txt"), utf16_le);
    assert_eq!(fx.read("utf16_be.txt"), utf16_be);
}

#[tokio::test]
async fn two_phase_durability_commits_before_disk_write_and_aborts_immediately_on_persistence_failure()
 {
    let fx = Fx::new().await;
    fx.write("a.txt", b"needle 1\n");
    fx.write("b.txt", b"needle 2\n");

    // 1. 钩子验证：在任何磁盘写入发生前，before_blob 与 pending 意图已全部持久化。
    let store_check = fx.store.clone();
    let blobs_check = fx.blobs.clone();
    let ws_check = fx.ws.clone();
    let saw_pending = Arc::new(Mutex::new(false));
    let saw_flag = saw_pending.clone();
    fx.replace
        .before_disk_write
        .set(Box::new(move |op_id| {
            // 磁盘尚未被改动
            assert_eq!(fs::read(ws_check.join("a.txt")).unwrap(), b"needle 1\n");
            assert_eq!(fs::read(ws_check.join("b.txt")).unwrap(), b"needle 2\n");
            let store = store_check.lock().unwrap();
            let op = store.replace_operation(op_id).unwrap().unwrap();
            assert_eq!(op.status, ReplaceOperationStatus::Pending);
            let entries = store.replace_entries(op_id).unwrap();
            assert_eq!(entries.len(), 2);
            for e in &entries {
                assert_eq!(e.status, ReplaceEntryStatus::Pending);
                let blob_id = e.before_blob.as_deref().unwrap();
                assert!(blobs_check.get_verified(blob_id).is_ok());
            }
            *saw_flag.lock().unwrap() = true;
        }))
        .ok();

    let query = fx.query("needle", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(query.clone(), "done")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { applied, .. } =
        fx.apply_from_preview(query.clone(), "done", &files).await
    else {
        panic!("apply should succeed");
    };
    assert!(*saw_pending.lock().unwrap());
    assert_eq!(applied.len(), 2);

    // 2. Phase 1 持久化失败 -> 零磁盘写入。
    let fx_p1 = Fx::new().await;
    fx_p1.write("a.txt", b"needle 1\n");
    fx_p1.write("b.txt", b"needle 2\n");
    let q1 = fx_p1.query("needle", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx_p1.preview_disk(q1.clone(), "done")
    else {
        panic!("preview should succeed");
    };
    fx_p1.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_p1 BEFORE INSERT ON replace_operation \
         BEGIN SELECT RAISE(ABORT, 'injected phase1 failure'); END;",
    );
    let outcome = fx_p1.apply_from_preview(q1, "done", &files).await;
    assert!(matches!(outcome, ApplyReplaceOutcome::Refused { .. }));
    assert_eq!(fx_p1.read("a.txt"), b"needle 1\n");
    assert_eq!(fx_p1.read("b.txt"), b"needle 2\n");

    // 3. Phase 2 第 1 个文件落库结局失败 -> 立即中止，绝不写入第 2 个文件。
    let fx_p2 = Fx::new().await;
    fx_p2.write("a.txt", b"needle 1\n");
    fx_p2.write("b.txt", b"needle 2\n");
    let q2 = fx_p2.query("needle", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx_p2.preview_disk(q2.clone(), "done")
    else {
        panic!("preview should succeed");
    };
    let mut sorted_files = files;
    sorted_files.sort_by(|x, y| x.path.cmp(&y.path));
    fx_p2.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_p2 BEFORE UPDATE ON replace_checkpoint_entry \
         BEGIN SELECT RAISE(ABORT, 'injected phase2 failure'); END;",
    );
    let ApplyReplaceOutcome::Completed {
        persistence_error,
        can_undo,
        ..
    } = fx_p2.apply_from_preview(q2, "done", &sorted_files).await
    else {
        panic!("phase2 failure should return Completed with persistence_error");
    };
    assert!(persistence_error.is_some());
    assert!(!can_undo);
    assert_eq!(
        fx_p2.read("a.txt"),
        b"done 1\n",
        "file 1 was already written"
    );
    assert_eq!(
        fx_p2.read("b.txt"),
        b"needle 2\n",
        "file 2 must NEVER be written after persistence failure on file 1"
    );
}

#[tokio::test]
async fn crash_recovery_classifies_not_started_partially_applied_and_unknown_truthfully() {
    let fx = Fx::new().await;
    fx.write("f1.txt", b"orig1\n");
    fx.write("f2.txt", b"orig2\n");
    fx.write("f3.txt", b"orig3\n");
    let v1 = fx.version("f1.txt");
    let v2 = fx.version("f2.txt");
    let v3 = fx.version("f3.txt");
    let b1 = fx
        .blobs
        .put(b"orig1\n", "application/octet-stream")
        .unwrap();
    let b2 = fx
        .blobs
        .put(b"orig2\n", "application/octet-stream")
        .unwrap();
    let b3 = fx
        .blobs
        .put(b"orig3\n", "application/octet-stream")
        .unwrap();
    let (_, ws_id_obj) = fx
        .workbench
        .registration_of(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let root_path = fx.ws.display().to_string();
    let query = fx.query("orig", false);

    // Case A: 全部未写盘 -> NotStarted
    {
        let mut store = fx.store.lock().unwrap();
        let op = crate::store::NewReplaceOperation {
            id: "op-not-started",
            project_id: &fx.project_id,
            query: &query,
            replacement: "new",
            scope_limited: false,
            dirty_buffers: &[],
            created_at: 1000,
        };
        store
            .begin_replace_operation(
                &op,
                &[crate::store::NewReplaceEntry {
                    seq: 0,
                    workspace_id: fx.workspace_id.clone(),
                    root_path: root_path.clone(),
                    root_identity: ws_id_obj,
                    rel_path: "f1.txt".to_owned(),
                    before_blob: Some(b1.clone()),
                    expected_before: v1.clone(),
                    encoding: durio_protocol::app::TextEncoding::Utf8,
                    mixed_eol: false,
                    status: ReplaceEntryStatus::Pending,
                    skip_reason: None,
                    ended_at: None,
                }],
            )
            .unwrap();
    }

    // Case B: 文件 1 已落库 applied，文件 2 仍停 pending 且磁盘未变 -> PartiallyApplied
    {
        let mut store = fx.store.lock().unwrap();
        let op = crate::store::NewReplaceOperation {
            id: "op-partial",
            project_id: &fx.project_id,
            query: &query,
            replacement: "new",
            scope_limited: false,
            dirty_buffers: &[],
            created_at: 1001,
        };
        let ids = store
            .begin_replace_operation(
                &op,
                &[
                    crate::store::NewReplaceEntry {
                        seq: 0,
                        workspace_id: fx.workspace_id.clone(),
                        root_path: root_path.clone(),
                        root_identity: ws_id_obj,
                        rel_path: "f1.txt".to_owned(),
                        before_blob: Some(b1),
                        expected_before: v1,
                        encoding: durio_protocol::app::TextEncoding::Utf8,
                        mixed_eol: false,
                        status: ReplaceEntryStatus::Pending,
                        skip_reason: None,
                        ended_at: None,
                    },
                    crate::store::NewReplaceEntry {
                        seq: 1,
                        workspace_id: fx.workspace_id.clone(),
                        root_path: root_path.clone(),
                        root_identity: ws_id_obj,
                        rel_path: "f2.txt".to_owned(),
                        before_blob: Some(b2),
                        expected_before: v2,
                        encoding: durio_protocol::app::TextEncoding::Utf8,
                        mixed_eol: false,
                        status: ReplaceEntryStatus::Pending,
                        skip_reason: None,
                        ended_at: None,
                    },
                ],
            )
            .unwrap();
        let after_v1 = version(b"new1\n");
        store
            .record_replace_entry_outcome(
                ids[0],
                ReplaceEntryStatus::Applied,
                Some(&after_v1),
                1,
                None,
                1002,
            )
            .unwrap();
    }

    // Case C: 悬停 pending 且磁盘内容已不同于 expected_before -> Unknown（绝不伪造 applied）
    fx.write("f3.txt", b"crashed-mid-write\n");
    {
        let mut store = fx.store.lock().unwrap();
        let op = crate::store::NewReplaceOperation {
            id: "op-unknown",
            project_id: &fx.project_id,
            query: &query,
            replacement: "new",
            scope_limited: false,
            dirty_buffers: &[],
            created_at: 1003,
        };
        store
            .begin_replace_operation(
                &op,
                &[crate::store::NewReplaceEntry {
                    seq: 0,
                    workspace_id: fx.workspace_id.clone(),
                    root_path,
                    root_identity: ws_id_obj,
                    rel_path: "f3.txt".to_owned(),
                    before_blob: Some(b3),
                    expected_before: v3,
                    encoding: durio_protocol::app::TextEncoding::Utf8,
                    mixed_eol: false,
                    status: ReplaceEntryStatus::Pending,
                    skip_reason: None,
                    ended_at: None,
                }],
            )
            .unwrap();
    }

    let results = fx.replace.reconcile_pending().unwrap();
    let by_id: HashMap<&str, &ReconciledReplaceOperation> = results
        .iter()
        .map(|r| (r.operation_id.as_str(), r))
        .collect();
    assert_eq!(
        by_id["op-not-started"].kind,
        ReplaceRecoveryKind::NotStarted
    );
    assert_eq!(by_id["op-not-started"].not_started_entries, 1);
    assert_eq!(
        by_id["op-partial"].kind,
        ReplaceRecoveryKind::PartiallyApplied
    );
    assert_eq!(by_id["op-partial"].applied_entries, 1);
    assert_eq!(by_id["op-partial"].not_started_entries, 1);
    assert_eq!(by_id["op-unknown"].kind, ReplaceRecoveryKind::Unknown);
    assert_eq!(by_id["op-unknown"].unknown_entries, 1);

    let store = fx.store.lock().unwrap();
    assert_eq!(
        store
            .replace_operation("op-not-started")
            .unwrap()
            .unwrap()
            .status,
        ReplaceOperationStatus::NotStarted
    );
    assert_eq!(
        store
            .replace_operation("op-partial")
            .unwrap()
            .unwrap()
            .status,
        ReplaceOperationStatus::PartiallyApplied
    );
    assert_eq!(
        store
            .replace_operation("op-unknown")
            .unwrap()
            .unwrap()
            .status,
        ReplaceOperationStatus::Unknown
    );
}

#[tokio::test]
async fn live_editor_handoff_skips_became_dirty_without_write_first_and_holds_lease_during_write() {
    let fx = Fx::new().await;
    fx.write("clean.txt", b"foo clean\n");
    fx.write("dirty_later.txt", b"foo dirty\n");
    fx.buffers.bind_editor();

    let query = fx.query("foo", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(query.clone(), "bar")
    else {
        panic!("preview should succeed");
    };
    assert_eq!(files.len(), 2);

    let dirty_target = fx.ws.join("dirty_later.txt").display().to_string();
    let dirty_base = fx.version("dirty_later.txt");

    // 启动后台任务回答实时 EditorProbe：声明 dirty_later.txt 已在预览后变脏，并持有完成信号检验租约未提前释放。
    let gates = fx.gates.clone();
    let buffers = fx.buffers.clone();
    let lease_done = Arc::new(Mutex::new(None::<tokio::sync::watch::Receiver<()>>));
    let lease_done_bg = lease_done.clone();
    let probe_task = tokio::spawn(async move {
        let req = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(BufferGateEvent::Probe { request }) = gates.lock().unwrap().first() {
                    return request.clone();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("EditorWrite probe must be sent before disk write");

        let rx = buffers
            .answer_probe(
                &req.id,
                &req.workspace_id,
                EditorProbeAnswer::Checked {
                    files: vec![LiveGateFile {
                        target: dirty_target,
                        base: dirty_base.sha256,
                        model: "9".to_owned(),
                    }],
                },
            )
            .unwrap();
        *lease_done_bg.lock().unwrap() = Some(rx);
    });

    // 在真正写盘时核对 EditorWrite 交接仍处于持有状态（未提前 drop）。
    let lease_during_write = lease_done.clone();
    let lease_held_verified = Arc::new(Mutex::new(false));
    let lease_flag = lease_held_verified.clone();
    fx.replace
        .before_disk_write
        .set(Box::new(move |_| {
            let guard = lease_during_write.lock().unwrap();
            let rx = guard.as_ref().expect("probe must have been answered");
            assert!(
                rx.has_changed().is_ok(),
                "EditorWrite lease must still be held during disk write"
            );
            *lease_flag.lock().unwrap() = true;
        }))
        .ok();

    let ApplyReplaceOutcome::Completed {
        applied, skipped, ..
    } = fx.apply_from_preview(query, "bar", &files).await
    else {
        panic!("apply should complete");
    };
    probe_task.await.unwrap();

    assert!(*lease_held_verified.lock().unwrap());
    // 写盘完成后 EditorWrite 交接已释放。
    let rx = lease_done.lock().unwrap().take().unwrap();
    assert!(
        rx.has_changed().is_err(),
        "EditorWrite lease must release after apply finishes"
    );

    // 未弹出任何通用 WriteFirst 门控询问。
    assert!(
        !fx.gates
            .lock()
            .unwrap()
            .iter()
            .any(|g| matches!(g, BufferGateEvent::Asked { .. })),
        "replace must NEVER emit generic WriteFirst modal gate"
    );

    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].path, "clean.txt");
    assert_eq!(fx.read("clean.txt"), b"bar clean\n");
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].path, "dirty_later.txt");
    assert_eq!(skipped[0].reason, ReplaceSkipReason::BecameDirty);
    assert!(skipped[0].detail.contains("已变为未保存缓冲，已跳过写盘"));
    assert_eq!(fx.read("dirty_later.txt"), b"foo dirty\n");
}

#[tokio::test]
async fn apply_skips_protected_readonly_stale_deleted_and_force_busy_only_releases_confirmed_subset()
 {
    let fx = Fx::new().await;
    fx.write("ok.txt", b"tok 1\n");
    fx.write("stale.txt", b"tok 2\n");
    fx.write("readonly.txt", b"tok 3\n");
    fx.write("deleted.txt", b"tok 4\n");
    fx.write("busy_a.txt", b"tok A\n");
    fx.write("busy_b.txt", b"tok B\n");
    // 禁区符号链接
    let secret_file = fx.home.join("Library").join("Keychains").join("secret.txt");
    fs::write(&secret_file, b"tok secret\n").unwrap();
    std::os::unix::fs::symlink(&secret_file, fx.ws.join("link_secret.txt")).unwrap();

    fx.set_busy(&fx.workspace_id, &["busy_a.txt", "busy_b.txt"]);
    let query = fx.query("tok", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(query.clone(), "val")
    else {
        panic!("preview should succeed");
    };

    // 预览后制造版本漂移、只读权限与删除
    fx.write("stale.txt", b"tok 2 changed\n");
    fs::set_permissions(
        fx.ws.join("readonly.txt"),
        fs::Permissions::from_mode(0o444),
    )
    .unwrap();
    fs::remove_file(fx.ws.join("deleted.txt")).unwrap();

    let mut targets: Vec<ReplaceFileTarget> = files
        .iter()
        .map(|f| ReplaceFileTarget {
            workspace_id: f.workspace_id.clone(),
            path: f.path.clone(),
            expected_version: f.version.clone(),
            match_indices: None,
        })
        .collect();
    // 额外手动传入符号链接目标核实 Restricted 拦截
    targets.push(ReplaceFileTarget {
        workspace_id: fx.workspace_id.clone(),
        path: "link_secret.txt".to_owned(),
        expected_version: version(b"tok secret\n"),
        match_indices: None,
    });

    let ApplyReplaceOutcome::Completed {
        applied, skipped, ..
    } = fx
        .replace
        .apply(&ApplyReplaceRequest {
            project_id: fx.project_id.clone(),
            query: query.clone(),
            replacement: "val".to_owned(),
            targets,
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply should complete");
    };

    // 清理只读权限，便于 tempdir 析构
    fs::set_permissions(
        fx.ws.join("readonly.txt"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();

    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].path, "ok.txt");
    let skip_map: HashMap<&str, &ReplaceSkipReason> = skipped
        .iter()
        .map(|s| (s.path.as_str(), &s.reason))
        .collect();
    assert!(matches!(
        skip_map["stale.txt"],
        ReplaceSkipReason::VersionChanged { .. }
    ));
    assert!(matches!(
        skip_map["readonly.txt"],
        ReplaceSkipReason::ReadOnly { .. }
    ));
    assert_eq!(skip_map["deleted.txt"], &ReplaceSkipReason::Deleted);
    assert_eq!(skip_map["link_secret.txt"], &ReplaceSkipReason::Restricted);
    assert_eq!(skip_map["busy_a.txt"], &ReplaceSkipReason::Busy);
    assert_eq!(skip_map["busy_b.txt"], &ReplaceSkipReason::Busy);
    assert_eq!(fx.read("busy_a.txt"), b"tok A\n");
    assert_eq!(fx.read("busy_b.txt"), b"tok B\n");

    // 二次确认：只放行 busy_a.txt，绝不顺带放行 busy_b.txt。
    let ver_a = fx.version("busy_a.txt");
    let ver_b = fx.version("busy_b.txt");
    let ApplyReplaceOutcome::Completed {
        applied: force_applied,
        skipped: force_skipped,
        ..
    } = fx
        .replace
        .apply(&ApplyReplaceRequest {
            project_id: fx.project_id.clone(),
            query: query.clone(),
            replacement: "val".to_owned(),
            targets: vec![
                ReplaceFileTarget {
                    workspace_id: fx.workspace_id.clone(),
                    path: "busy_a.txt".to_owned(),
                    expected_version: ver_a.clone(),
                    match_indices: None,
                },
                ReplaceFileTarget {
                    workspace_id: fx.workspace_id.clone(),
                    path: "busy_b.txt".to_owned(),
                    expected_version: ver_b.clone(),
                    match_indices: None,
                },
            ],
            force_busy_targets: vec![ReplaceBusyTarget {
                workspace_id: fx.workspace_id.clone(),
                path: "busy_a.txt".to_owned(),
            }],
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("force busy apply should complete");
    };
    assert_eq!(force_applied.len(), 1);
    assert_eq!(force_applied[0].path, "busy_a.txt");
    assert_eq!(fx.read("busy_a.txt"), b"val A\n");
    assert_eq!(force_skipped.len(), 1);
    assert_eq!(force_skipped[0].path, "busy_b.txt");
    assert_eq!(force_skipped[0].reason, ReplaceSkipReason::Busy);
    assert_eq!(fx.read("busy_b.txt"), b"tok B\n");

    // 即使在二次确认名单内，若原预览磁盘版本已变化，仍严格按 VersionChanged 跳过，绝不静默切换新版本。
    fx.write("busy_b.txt", b"tok B mutated by run\n");
    let ApplyReplaceOutcome::Completed {
        applied: stale_force_applied,
        skipped: stale_force_skipped,
        ..
    } = fx
        .replace
        .apply(&ApplyReplaceRequest {
            project_id: fx.project_id.clone(),
            query,
            replacement: "val".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: fx.workspace_id.clone(),
                path: "busy_b.txt".to_owned(),
                expected_version: ver_b, // 旧预览版本
                match_indices: None,
            }],
            force_busy_targets: vec![ReplaceBusyTarget {
                workspace_id: fx.workspace_id.clone(),
                path: "busy_b.txt".to_owned(),
            }],
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("stale force busy should complete");
    };
    assert!(stale_force_applied.is_empty());
    assert_eq!(stale_force_skipped.len(), 1);
    assert!(matches!(
        stale_force_skipped[0].reason,
        ReplaceSkipReason::VersionChanged { .. }
    ));
    assert_eq!(fx.read("busy_b.txt"), b"tok B mutated by run\n");
}

#[tokio::test]
async fn undo_triple_precheck_hold_clean_only_relocation_and_idempotency() {
    let fx = Fx::new().await;
    fx.write("clean.txt", b"old clean\n");
    fx.write("mod.txt", b"old mod\n");

    let query = fx.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(query.clone(), "new")
    else {
        panic!("preview should succeed");
    };
    let dirty_reminder = DirtyBufferReplacedItem {
        workspace_id: fx.workspace_id.clone(),
        path: "open_dirty.txt".to_owned(),
        target: fx.ws.join("open_dirty.txt").display().to_string(),
        replaced_count: 3,
    };
    let ApplyReplaceOutcome::Completed { operation_id, .. } = fx
        .replace
        .apply(&ApplyReplaceRequest {
            project_id: fx.project_id.clone(),
            query,
            replacement: "new".to_owned(),
            targets: files
                .iter()
                .map(|f| ReplaceFileTarget {
                    workspace_id: f.workspace_id.clone(),
                    path: f.path.clone(),
                    expected_version: f.version.clone(),
                    match_indices: None,
                })
                .collect(),
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: vec![dirty_reminder.clone()],
        })
        .await
        .unwrap()
    else {
        panic!("apply should succeed");
    };

    // 1. 磁盘版本冲突 -> 默认 HoldAll 整批暂缓，零磁盘写入（连干净的 clean.txt 也不写）。
    fx.write("mod.txt", b"user edited after replace\n");
    let UndoReplaceOutcome::Completed {
        status,
        restored,
        conflicts,
        clean_remaining,
        dirty_buffer_reminders,
        ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo should return Held");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);
    assert!(restored.is_empty());
    assert_eq!(clean_remaining, 1);
    assert_eq!(conflicts.len(), 1);
    assert!(matches!(
        conflicts[0].reason,
        ReplaceUndoConflictReason::DiskModified { .. }
    ));
    assert_eq!(dirty_buffer_reminders, vec![dirty_reminder.clone()]);
    assert_eq!(fx.read("clean.txt"), b"new clean\n");
    let attempts = fx
        .store
        .lock()
        .unwrap()
        .replace_undo_attempts(&operation_id)
        .unwrap();
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].2, "held");
    assert!(
        attempts[0].5.iter().any(|item| item.before_disk.is_some()),
        "undo attempt must persist pre-restore disk evidence: {:?}",
        attempts[0].5
    );

    // 2. 实时编辑器脏缓冲 -> 同样判 Held、零磁盘写入。
    fx.write("mod.txt", b"new mod\n"); // 先恢复成 after_version，让冲突仅来自脏缓冲
    fx.buffers.bind_editor();
    let dirty_abs = fx.ws.join("mod.txt").display().to_string();
    let dirty_base = fx.version("mod.txt");
    let gates = fx.gates.clone();
    let buffers = fx.buffers.clone();
    let probe_task = tokio::spawn(async move {
        let req = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if let Some(BufferGateEvent::Probe { request }) = gates.lock().unwrap().last() {
                    return request.clone();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        let _ = buffers
            .answer_probe(
                &req.id,
                &req.workspace_id,
                EditorProbeAnswer::Checked {
                    files: vec![LiveGateFile {
                        target: dirty_abs,
                        base: dirty_base.sha256,
                        model: "5".to_owned(),
                    }],
                },
            )
            .unwrap();
    });
    let UndoReplaceOutcome::Completed {
        status,
        conflicts,
        restored,
        ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("dirty undo should return Held");
    };
    probe_task.await.unwrap();
    assert_eq!(status, ReplaceUndoStatus::Held);
    assert!(restored.is_empty());
    assert_eq!(conflicts[0].reason, ReplaceUndoConflictReason::DirtyBuffer);
    assert_eq!(fx.read("clean.txt"), b"new clean\n");

    // 3. 「仅恢复干净项」+ 重复撤销幂等：用新的 Fx 测试干净项恢复与重复撤销。
    let fx2 = Fx::new().await;
    fx2.write("c1.txt", b"old 1\n");
    fx2.write("c2.txt", b"old 2\n");
    let q2 = fx2.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx2.preview_disk(q2.clone(), "new") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op2, ..
    } = fx2.apply_from_preview(q2, "new", &files).await
    else {
        panic!("apply should succeed");
    };
    fx2.write("c2.txt", b"manual edit\n");

    let UndoReplaceOutcome::Completed {
        status,
        restored,
        conflicts,
        ..
    } = fx2
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op2.clone(),
            mode: ReplaceUndoMode::CleanOnly,
        })
        .await
        .unwrap()
    else {
        panic!("clean only undo should complete");
    };
    assert_eq!(status, ReplaceUndoStatus::PartiallyUndone);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].path, "c1.txt");
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "c2.txt");
    assert_eq!(fx2.read("c1.txt"), b"old 1\n");
    assert_eq!(fx2.read("c2.txt"), b"manual edit\n");

    // 再次恢复前修改 c1.txt 证明重复撤销绝不覆写已恢复项 c1.txt；把 c2.txt 复原成 after_version 让其完成撤销。
    fx2.write("c1.txt", b"post-undo user edit\n");
    fx2.write("c2.txt", b"new 2\n");
    let UndoReplaceOutcome::Completed {
        status,
        restored,
        already_restored,
        ..
    } = fx2
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op2.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("second undo should finish remaining entry");
    };
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].path, "c2.txt");
    assert_eq!(already_restored.len(), 1);
    assert_eq!(already_restored[0].path, "c1.txt");
    assert_eq!(fx2.read("c1.txt"), b"post-undo user edit\n");
    assert_eq!(fx2.read("c2.txt"), b"old 2\n");

    // 第三次撤销完全幂等
    let UndoReplaceOutcome::Completed {
        status,
        restored,
        already_restored,
        ..
    } = fx2
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op2,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("third undo should be idempotent");
    };
    assert_eq!(status, ReplaceUndoStatus::AlreadyUndone);
    assert!(restored.is_empty());
    assert_eq!(already_restored.len(), 2);

    // 4. CleanOnly 临发布复核：在 Phase 1 与 write_verified_undo 之间文件被改写 -> 临发布拦截、不覆写。
    let fx_race = Fx::new().await;
    fx_race.write("race.txt", b"old race\n");
    let qr = fx_race.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx_race.preview_disk(qr.clone(), "new")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_r, ..
    } = fx_race.apply_from_preview(qr, "new", &files).await
    else {
        panic!("apply should succeed");
    };
    let race_path = fx_race.ws.join("race.txt");
    fx_race
        .replace
        .before_undo_write
        .set(Box::new(move |_| {
            fs::write(&race_path, b"mutated right before publish\n").unwrap();
        }))
        .ok();
    let UndoReplaceOutcome::Completed {
        status,
        restored,
        conflicts,
        ..
    } = fx_race
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_r,
            mode: ReplaceUndoMode::CleanOnly,
        })
        .await
        .unwrap()
    else {
        panic!("race undo should hold conflicted file");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);
    assert!(restored.is_empty());
    assert!(matches!(
        conflicts[0].reason,
        ReplaceUndoConflictReason::DiskModified { .. }
    ));
    assert_eq!(fx_race.read("race.txt"), b"mutated right before publish\n");

    // 5. 工作目录异对象重新定位（拷贝目录）-> 阻止写入；同对象改名重新定位 -> 允许恢复。
    let fx_reloc = Fx::new().await;
    fx_reloc.write("a.txt", b"old reloc\n");
    let q_reloc = fx_reloc.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } =
        fx_reloc.preview_disk(q_reloc.clone(), "new")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_reloc,
        ..
    } = fx_reloc.apply_from_preview(q_reloc, "new", &files).await
    else {
        panic!("apply should succeed");
    };
    // 拷贝到新目录对象并移除原目录，触发异对象重新定位
    let copied_dir = fx_reloc.root.join("ws_copied");
    fs::create_dir_all(&copied_dir).unwrap();
    fs::write(copied_dir.join("a.txt"), b"new reloc\n").unwrap();
    let original_moved = fx_reloc.root.join("ws_moved_same_obj");
    fs::rename(&fx_reloc.ws, &original_moved).unwrap();

    let RelocateWorkspace::NeedsConfirmation { preview } = fx_reloc
        .workbench
        .preview_relocate_workspace(&fx_reloc.workspace_id, async {
            Ok(Some(copied_dir.clone()))
        })
        .await
    else {
        panic!("preview relocate to copied dir should succeed");
    };
    let confirmed = fx_reloc
        .workbench
        .confirm_relocate_workspace(&fx_reloc.workspace_id, &preview.confirmation)
        .await;
    assert!(matches!(confirmed, RelocateWorkspace::Relocated { .. }));

    let UndoReplaceOutcome::Completed {
        status,
        restored,
        conflicts,
        ..
    } = fx_reloc
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_reloc.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo after different-object relocate must be Held");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);
    assert!(restored.is_empty());
    assert_eq!(
        conflicts[0].reason,
        ReplaceUndoConflictReason::WorkspaceRelocatedDifferentObject
    );
    assert_eq!(
        fs::read(copied_dir.join("a.txt")).unwrap(),
        b"new reloc\n",
        "copied directory must NEVER be overwritten by old replace checkpoint"
    );

    // 将拷贝目录删掉后，重新定位回真正的同对象移动目录 -> DirectoryIdentity 一致，撤销成功！
    fs::remove_dir_all(&copied_dir).unwrap();
    let RelocateWorkspace::NeedsConfirmation {
        preview: same_preview,
    } = fx_reloc
        .workbench
        .preview_relocate_workspace(&fx_reloc.workspace_id, async {
            Ok(Some(original_moved.clone()))
        })
        .await
    else {
        panic!("preview relocate to same-object moved dir should succeed");
    };
    let same_res = fx_reloc
        .workbench
        .confirm_relocate_workspace(&fx_reloc.workspace_id, &same_preview.confirmation)
        .await;
    assert!(matches!(same_res, RelocateWorkspace::Relocated { .. }));

    let UndoReplaceOutcome::Completed {
        status, restored, ..
    } = fx_reloc
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_reloc,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo on same-object relocated dir should succeed");
    };
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 1);
    assert_eq!(
        fs::read(original_moved.join("a.txt")).unwrap(),
        b"old reloc\n"
    );
}

#[tokio::test]
async fn replace_never_pollutes_change_batch_and_marks_overlapping_agent_batch_mixed_source() {
    // 1. 独立全局替换与撤销绝不写 change_batch
    let fx_clean = Fx::new().await;
    fx_clean.write("solo.txt", b"alpha\n");
    let q = fx_clean.query("alpha", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx_clean.preview_disk(q.clone(), "beta")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { operation_id, .. } =
        fx_clean.apply_from_preview(q, "beta", &files).await
    else {
        panic!("apply should succeed");
    };
    assert_eq!(
        fx_clean
            .store
            .lock()
            .unwrap()
            .row_count_for_test("change_batch"),
        0
    );
    fx_clean
        .replace
        .undo(&UndoReplaceRequest {
            operation_id,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap();
    assert_eq!(
        fx_clean
            .store
            .lock()
            .unwrap()
            .row_count_for_test("change_batch"),
        0
    );

    // 2. 与活跃 Run 的 ChangeBatch 重叠：全局替换写盘、撤销写盘与悬停 unknown 均被 BatchWriters 识别为混合来源，
    //    且 Agent 恢复拒绝覆盖用户替换！
    let r = review_fx().await;
    r.write("shared.txt", "agent_v0 foo\n");
    let project_id = r.workbench.current_project().unwrap().unwrap().project.id;
    let writes = WriteCoordinator::new();
    let buffers = Buffers::new(r.store.clone(), Arc::new(|_| {}));
    let project_files = Arc::new(ProjectFiles::new(
        r.workbench.clone(),
        writes.clone(),
        Box::new(|p| fs::remove_file(p)),
    ));
    let replace = ReplaceService::new(
        r.store.clone(),
        r.blobs.clone(),
        r.workbench.clone(),
        project_files,
        buffers.clone(),
        writes.clone(),
        Arc::new(|_| Vec::new()),
    );
    let restore = Restore::new(r.store.clone(), r.blobs.clone(), buffers, writes);

    // 打开活跃 Agent 批次：Agent 先修改 shared.txt，用户在同批次窗口内对 shared.txt 执行全局替换。
    let batch = r.open_batch();
    r.write("shared.txt", "agent_v1 foo\n");
    let q_overlap = SearchQuery {
        text: "foo".to_owned(),
        case_sensitive: false,
        whole_word: false,
        regex: false,
        include: Vec::new(),
        exclude: Vec::new(),
        include_ignored: false,
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r.workspace_id.clone(),
        }),
    };
    let ReplacePreviewOutcome::Previewed { files, .. } = replace
        .preview(&ReplacePreviewRequest {
            query: q_overlap.clone(),
            replacement: "user_replaced".to_owned(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { applied, .. } = replace
        .apply(&ApplyReplaceRequest {
            project_id: project_id.clone(),
            query: q_overlap.clone(),
            replacement: "user_replaced".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r.workspace_id.clone(),
                path: "shared.txt".to_owned(),
                expected_version: files[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply should succeed");
    };
    assert_eq!(applied.len(), 1);
    r.settle(&batch);

    let reviews = r.reviews();
    let file = reviews[0]
        .files
        .iter()
        .find(|f| f.path == "shared.txt")
        .unwrap();
    assert!(
        file.sources.contains(&ChangeSource::IncludesYourEdits),
        "replace write overlapping an active Run must mark ChangeSource::IncludesYourEdits: {:?}",
        file.sources
    );

    let RestoreOutcome::Done {
        restore: restore_rec,
    } = restore
        .restore(&durio_protocol::app::RestoreChanges {
            batch_id: batch.clone(),
            scope: AcceptScope::Batch,
            paths: Vec::new(),
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap()
    else {
        panic!("restore should return Held record with MixedSource conflict");
    };
    assert!(
        restore_rec.items.iter().any(|item| {
            item.path == "shared.txt"
                && matches!(
                    item.outcome,
                    Some(RestoreItemOutcome::Conflict {
                        conflict: RestoreConflict::MixedSource
                    })
                )
        }),
        "Agent restore must refuse to overwrite user replace with MixedSource: {restore_rec:?}"
    );
    assert_eq!(
        fs::read_to_string(r.ws.join("shared.txt")).unwrap(),
        "agent_v1 user_replaced\n"
    );

    // 3. 悬停 unknown 替换意图重叠活跃批次 -> 标 AttributionUncertain（混合来源未知）且同样阻止 Agent 覆盖。
    let r2 = review_fx().await;
    r2.write("uncertain.txt", "base\n");
    let pid2 = r2.workbench.current_project().unwrap().unwrap().project.id;
    let (_, ws_obj2) = r2
        .workbench
        .registration_of(&r2.workspace_id)
        .unwrap()
        .unwrap();
    let batch2 = r2.open_batch();
    r2.write("uncertain.txt", "agent_modified\n");
    let b_unc = r2.blobs.put(b"base\n", "application/octet-stream").unwrap();
    let q_uncertain = SearchQuery {
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r2.workspace_id.clone(),
        }),
        ..q_overlap.clone()
    };
    {
        let mut store = r2.store.lock().unwrap();
        let now = now_millis();
        let op = crate::store::NewReplaceOperation {
            id: "op-uncertain-overlap",
            project_id: &pid2,
            query: &q_uncertain,
            replacement: "x",
            scope_limited: false,
            dirty_buffers: &[],
            created_at: now,
        };
        let ids = store
            .begin_replace_operation(
                &op,
                &[crate::store::NewReplaceEntry {
                    seq: 0,
                    workspace_id: r2.workspace_id.clone(),
                    root_path: r2.ws.display().to_string(),
                    root_identity: ws_obj2,
                    rel_path: "uncertain.txt".to_owned(),
                    before_blob: Some(b_unc),
                    expected_before: version(b"base\n"),
                    encoding: durio_protocol::app::TextEncoding::Utf8,
                    mixed_eol: false,
                    status: ReplaceEntryStatus::Pending,
                    skip_reason: None,
                    ended_at: None,
                }],
            )
            .unwrap();
        store
            .record_replace_entry_outcome(
                ids[0],
                ReplaceEntryStatus::Unknown,
                None,
                0,
                Some("unknown crash outcome"),
                now,
            )
            .unwrap();
        store
            .finish_replace_operation("op-uncertain-overlap", ReplaceOperationStatus::Unknown, now)
            .unwrap();
    }
    r2.settle(&batch2);
    let rev2 = r2.reviews();
    let f2 = rev2[0]
        .files
        .iter()
        .find(|f| f.path == "uncertain.txt")
        .unwrap();
    assert!(
        f2.sources.contains(&ChangeSource::AttributionUncertain),
        "unknown replace intent must mark AttributionUncertain: {:?}",
        f2.sources
    );

    // 4. 撤销替换写盘重叠活跃 Agent 批次 -> 同样被 BatchWriters 识别为 IncludesYourEdits 且 Agent 恢复拒绝覆盖！
    let r3 = review_fx().await;
    r3.write("undo_overlap.txt", "before_tok\n");
    let pid3 = r3.workbench.current_project().unwrap().unwrap().project.id;
    let writes3 = WriteCoordinator::new();
    let buffers3 = Buffers::new(r3.store.clone(), Arc::new(|_| {}));
    let pf3 = Arc::new(ProjectFiles::new(
        r3.workbench.clone(),
        writes3.clone(),
        Box::new(|p| fs::remove_file(p)),
    ));
    let replace3 = ReplaceService::new(
        r3.store.clone(),
        r3.blobs.clone(),
        r3.workbench.clone(),
        pf3,
        buffers3.clone(),
        writes3.clone(),
        Arc::new(|_| Vec::new()),
    );
    let restore3 = Restore::new(r3.store.clone(), r3.blobs.clone(), buffers3, writes3);
    let q3 = SearchQuery {
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r3.workspace_id.clone(),
        }),
        ..q_overlap
    };
    let q3 = SearchQuery {
        text: "before_tok".to_owned(),
        ..q3
    };
    let ReplacePreviewOutcome::Previewed { files: f3_prev, .. } = replace3
        .preview(&ReplacePreviewRequest {
            query: q3.clone(),
            replacement: "after_tok".to_owned(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("preview 3 should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op3, ..
    } = replace3
        .apply(&ApplyReplaceRequest {
            project_id: pid3,
            query: q3,
            replacement: "after_tok".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r3.workspace_id.clone(),
                path: "undo_overlap.txt".to_owned(),
                expected_version: f3_prev[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply 3 should succeed");
    };
    // 打开活跃 Agent 批次后，用户在该批次窗口内执行「撤销替换」写回原内容。
    let batch3 = r3.open_batch();
    let UndoReplaceOutcome::Completed {
        status: undo3_status,
        ..
    } = replace3
        .undo(&UndoReplaceRequest {
            operation_id: op3,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo 3 should succeed");
    };
    assert_eq!(undo3_status, ReplaceUndoStatus::Undone);
    r3.settle(&batch3);
    let rev3 = r3.reviews();
    let f3 = rev3[0]
        .files
        .iter()
        .find(|f| f.path == "undo_overlap.txt")
        .unwrap();
    assert!(
        f3.sources.contains(&ChangeSource::IncludesYourEdits),
        "undo replace write overlapping active Run must mark IncludesYourEdits: {:?}",
        f3.sources
    );
    let RestoreOutcome::Done {
        restore: restore3_rec,
    } = restore3
        .restore(&durio_protocol::app::RestoreChanges {
            batch_id: batch3,
            scope: AcceptScope::Batch,
            paths: Vec::new(),
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap()
    else {
        panic!("restore 3 should hold on MixedSource");
    };
    assert!(
        restore3_rec.items.iter().any(|item| {
            item.path == "undo_overlap.txt"
                && matches!(
                    item.outcome,
                    Some(RestoreItemOutcome::Conflict {
                        conflict: RestoreConflict::MixedSource
                    })
                )
        }),
        "Agent restore must refuse to overwrite user undo replace: {restore3_rec:?}"
    );
}

#[tokio::test]
async fn unified_5gb_retention_deduplicates_blobs_protects_held_and_active_undo_and_marks_cleared()
{
    let fx = Fx::with_retention(RetentionLimits {
        max_age_ms: 30 * 24 * 3600 * 1000,
        max_bytes: 5_000_000_000,
    })
    .await;
    // 默认限制确实与 5 GB (5,000,000,000 字节) 单源一致。
    assert_eq!(RETENTION_LIMITS.max_bytes, 5_000_000_000);

    let payload = vec![b'A'; 4096];
    let mut payload_text = b"hit ".to_vec();
    payload_text.extend_from_slice(&payload);
    fx.write("big1.txt", &payload_text);
    let q = fx.query("hit", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q.clone(), "rep") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op1, ..
    } = fx.apply_from_preview(q.clone(), "rep", &files).await
    else {
        panic!("apply op1 should succeed");
    };

    // 1. Blob ID 去重：同一文件在 ChangeBatch 基线检查点与 ReplaceOperation 检查点同时引用同一 Blob ID，
    //    checkpoint_bytes 必须按 Blob ID 去重只计一次，且混合容量清理按时间顺序淘汰未受保护项。
    let bytes_after_op1 = fx.store.lock().unwrap().checkpoint_bytes().unwrap();
    assert_eq!(bytes_after_op1, payload_text.len() as i64);

    // 复用 review_fx 验证 ChangeBatch + ReplaceOperation 共享 Blob 去重与混合淘汰。
    let r_mix = review_fx().await;
    let mix_str = std::str::from_utf8(&payload_text).unwrap();
    r_mix.write("shared_cap.txt", mix_str);
    let mix_batch = r_mix.open_batch();
    r_mix.settle(&mix_batch);
    let bytes_batch_only = r_mix.store.lock().unwrap().checkpoint_bytes().unwrap();
    let mix_pid = r_mix
        .workbench
        .current_project()
        .unwrap()
        .unwrap()
        .project
        .id;
    let mix_writes = WriteCoordinator::new();
    let mix_buffers = Buffers::new(r_mix.store.clone(), Arc::new(|_| {}));
    let mix_pf = Arc::new(ProjectFiles::new(
        r_mix.workbench.clone(),
        mix_writes.clone(),
        Box::new(|p| fs::remove_file(p)),
    ));
    let mix_replace = ReplaceService::new(
        r_mix.store.clone(),
        r_mix.blobs.clone(),
        r_mix.workbench.clone(),
        mix_pf,
        mix_buffers,
        mix_writes,
        Arc::new(|_| Vec::new()),
    );
    let mix_q = SearchQuery {
        text: "hit".to_owned(),
        case_sensitive: false,
        whole_word: false,
        regex: false,
        include: Vec::new(),
        exclude: Vec::new(),
        include_ignored: false,
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r_mix.workspace_id.clone(),
        }),
    };
    let ReplacePreviewOutcome::Previewed {
        files: mix_files, ..
    } = mix_replace
        .preview(&ReplacePreviewRequest {
            query: mix_q.clone(),
            replacement: "rep".to_owned(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("mix preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: mix_op,
        ..
    } = mix_replace
        .apply(&ApplyReplaceRequest {
            project_id: mix_pid,
            query: mix_q,
            replacement: "rep".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r_mix.workspace_id.clone(),
                path: "shared_cap.txt".to_owned(),
                expected_version: mix_files[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("mix apply should succeed");
    };
    let bytes_shared = r_mix.store.lock().unwrap().checkpoint_bytes().unwrap();
    assert_eq!(
        bytes_shared, bytes_batch_only,
        "shared Blob between ChangeBatch and ReplaceOperation must be deduplicated by Blob ID"
    );
    // 结束 Run 并置 ChangeBatch 为固定，验证混合清理只清未受保护的 ReplaceOperation，保留受保护 ChangeBatch。
    {
        let mut store = r_mix.store.lock().unwrap();
        store
            .finish_run(
                &r_mix.run_id,
                &durio_protocol::app::RunStatus::Completed,
                None,
            )
            .unwrap();
        store
            .set_batch_pinned(&mix_batch, true, now_millis())
            .unwrap();
    }
    let mix_retention = Retention::with_limits(
        r_mix.store.clone(),
        r_mix.blobs.clone(),
        RetentionLimits {
            max_age_ms: 30 * 24 * 3600 * 1000,
            max_bytes: 100,
        },
    );
    // 仍超限时：先清理未受保护的 mix_op，最终因 pinned mix_batch 挡住而拒绝。
    let mix_err = mix_retention.make_room().unwrap_err();
    assert!(
        mix_err.contains(&format!("批次 {mix_batch}：已固定")),
        "{mix_err}"
    );
    assert_eq!(
        r_mix
            .store
            .lock()
            .unwrap()
            .replace_operation(&mix_op)
            .unwrap()
            .unwrap()
            .status,
        ReplaceOperationStatus::Cleared
    );

    // 2. Held 保护与在途撤销保护：在清理事务内均拒绝清除，并保留 Blob，拒绝文案明确标出全局替换。
    fx.write("big1.txt", b"modified so hold triggers\n");
    let UndoReplaceOutcome::Completed { status, .. } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op1.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo should hold");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);

    let tiny_retention = Retention::with_limits(
        fx.store.clone(),
        fx.blobs.clone(),
        RetentionLimits {
            max_age_ms: 1000,
            max_bytes: 100,
        },
    );
    // 即使超过容量与年龄，Held 替换操作也受保护，make_room 拒绝覆盖式清掉它。
    let hold_err = tiny_retention.make_room().unwrap_err();
    assert!(
        hold_err.contains(&format!("全局替换 {op1}：撤销存在冲突（已暂缓）")),
        "{hold_err}"
    );
    assert!(
        !fx.store
            .lock()
            .unwrap()
            .clear_replace_checkpoints(&op1, now_millis())
            .unwrap()
    );

    // 3. 无保护替换操作在统一 5 GB / 30 天保留清理时被清除：原子释放 before_blob 引用、标 cleared，撤销返回 CheckpointCleared。
    let fx_clear = Fx::new().await;
    fx_clear.write("evict.txt", &payload_text);
    let q_evict = fx_clear.query("hit", false);
    let ReplacePreviewOutcome::Previewed { files, .. } =
        fx_clear.preview_disk(q_evict.clone(), "rep")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_evict,
        ..
    } = fx_clear.apply_from_preview(q_evict, "rep", &files).await
    else {
        panic!("apply should succeed");
    };

    // 先测在途撤销事务内保护：写入一条 pending replace_undo_attempt，事务内 clear_replace_checkpoints 必须返回 false。
    let crate::store::BeginUndoOutcome::Started(attempt_id) = fx_clear
        .store
        .lock()
        .unwrap()
        .begin_replace_undo(&op_evict, ReplaceUndoMode::HoldAll, &[], now_millis())
        .unwrap()
    else {
        panic!("begin_replace_undo should start");
    };
    assert!(
        !fx_clear
            .store
            .lock()
            .unwrap()
            .clear_replace_checkpoints(&op_evict, now_millis())
            .unwrap(),
        "active replace_undo_attempt must protect replace_operation inside cleanup transaction"
    );
    // 收束在途撤销后，再触发容量清理 -> 原子清理并标记 cleared。
    fx_clear
        .store
        .lock()
        .unwrap()
        .settle_replace_undo(&attempt_id, now_millis())
        .unwrap();

    let cap_retention = Retention::with_limits(
        fx_clear.store.clone(),
        fx_clear.blobs.clone(),
        RetentionLimits {
            max_age_ms: 30 * 24 * 3600 * 1000,
            max_bytes: 100,
        },
    );
    cap_retention.make_room().unwrap();
    assert_eq!(
        fx_clear.store.lock().unwrap().checkpoint_bytes().unwrap(),
        0
    );
    let op_row = fx_clear
        .store
        .lock()
        .unwrap()
        .replace_operation(&op_evict)
        .unwrap()
        .unwrap();
    assert_eq!(op_row.status, ReplaceOperationStatus::Cleared);
    assert!(op_row.cleared_at.is_some());

    let UndoReplaceOutcome::Refused { reason, .. } = fx_clear
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_evict,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo on cleared checkpoint must be refused");
    };
    assert_eq!(reason, ReplaceUndoRefusal::CheckpointCleared);
}

#[tokio::test]
async fn shared_blob_survives_project_erasure_and_full_backup_preserves_replace_checkpoints() {
    let fx = Fx::new().await;
    let shared_bytes = b"shared-payload token\n";
    fx.write("shared.txt", shared_bytes);

    // Project A 执行一次全局替换，产生 before_blob X。
    let q_a = fx.query("token", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q_a.clone(), "a_done")
    else {
        panic!("preview A should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_a, ..
    } = fx.apply_from_preview(q_a, "a_done", &files).await
    else {
        panic!("apply A should succeed");
    };
    let shared_blob_id = fx.store.lock().unwrap().replace_entries(&op_a).unwrap()[0]
        .before_blob
        .clone()
        .unwrap();

    // 打开第二个独立 Project B，写入相同原字节并执行替换，使其 replace_checkpoint_entry 共享同一 Blob X。
    let ws_b = fx.root.join("project_b_ws");
    fs::create_dir_all(&ws_b).unwrap();
    fs::write(ws_b.join("shared.txt"), shared_bytes).unwrap();
    let OpenWorkspace::Opened {
        view: view_b,
        project: proj_b,
        ..
    } = fx.workbench.open(async { Ok(Some(ws_b.clone())) }).await
    else {
        panic!("opening project B should succeed");
    };
    let q_b = SearchQuery {
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: view_b.workspace.id.clone(),
        }),
        ..fx.query("token", false)
    };
    let ReplacePreviewOutcome::Previewed { files: files_b, .. } =
        fx.preview_disk(q_b.clone(), "b_done")
    else {
        panic!("preview B should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_b, ..
    } = fx
        .replace
        .apply(&ApplyReplaceRequest {
            project_id: proj_b.id.clone(),
            query: q_b,
            replacement: "b_done".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: view_b.workspace.id.clone(),
                path: "shared.txt".to_owned(),
                expected_version: files_b[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply B should succeed");
    };
    assert_eq!(
        fx.store.lock().unwrap().replace_entries(&op_b).unwrap()[0].before_blob,
        Some(shared_blob_id.clone())
    );

    // 1. 完整备份必须包含 replace_checkpoint_entry.before_blob 且检验通过。
    let backup_parent = fx.outside.join("backups");
    fs::create_dir_all(&backup_parent).unwrap();
    let created = crate::full_backup::create_backup(
        &fx.area,
        &fx.blobs,
        fx.workbench.protected(),
        &backup_parent,
        "0.1.0-test",
    )
    .unwrap();
    let backup_dir = PathBuf::from(&created.directory);
    let model = ModelSources::new(
        Box::new(|_| None),
        Arc::new(crate::test_support::FakeCredentials::default()),
        "app.durio.desktop.test.replace".into(),
    );
    let inspection =
        crate::full_backup::inspect_backup(&backup_dir, &fx.area, SCHEMA_VERSION, &model).unwrap();
    assert!(inspection.valid, "{inspection:?}");
    assert!(inspection.missing_blobs.is_empty());

    // 2. 彻底清除 Project A：清除 A 全部替换表行，绝不删共享 Blob X，Project B 撤销替换仍正常恢复！
    let file_watch = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let erasure = ProjectErasure::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        file_watch,
    );
    let preview = erasure.preview_project_erasure(&fx.project_id).unwrap();
    assert!(preview.shared_blob_count >= 1);
    let outcome = erasure
        .erase_project(&fx.project_id, &CopyChoice::default())
        .unwrap();
    assert!(matches!(
        outcome,
        durio_protocol::app::EraseProjectOutcome::Erased { .. }
    ));
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .rows_holding_for_test(&fx.project_id),
        Vec::<(String, String)>::new()
    );
    assert!(
        fx.blobs.get_verified(&shared_blob_id).is_ok(),
        "erasing Project A must NEVER delete a Blob shared with Project B's replace checkpoint"
    );

    // Project B 撤销替换验证共享 Blob 完好无损。
    let UndoReplaceOutcome::Completed {
        status, restored, ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_b,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("project B undo must still work after project A erasure");
    };
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 1);
    assert_eq!(fs::read(ws_b.join("shared.txt")).unwrap(), shared_bytes);

    // 3. 从完整备份恢复后，Project A 的 replace_operation 与 before_blob 完整保留。
    let restore_data = fx.outside.join("restored-data");
    fs::create_dir_all(&restore_data).unwrap();
    let restore_area = Arc::new(AppDataArea::acquire(&restore_data).unwrap());
    let restore_blobs = BlobStore::new(restore_area.clone());
    let restored_outcome = crate::full_backup::restore_backup(
        &restore_area,
        &restore_blobs,
        &backup_dir,
        SCHEMA_VERSION,
        &model,
        false,
    )
    .unwrap();
    assert!(matches!(
        restored_outcome,
        durio_protocol::app::FullBackupRestoreOutcome::Restored { .. }
    ));
    let (restored_store, _) = CoreStore::open(restore_area).unwrap();
    let restored_op = restored_store.replace_operation(&op_a).unwrap().unwrap();
    assert_eq!(restored_op.status, ReplaceOperationStatus::Applied);
    assert!(restore_blobs.get_verified(&shared_blob_id).is_ok());
}

#[tokio::test]
async fn trace_cleanup_and_erasure_never_delete_blob_shared_with_replace_checkpoint() {
    let r = review_fx().await;
    let shared_bytes = b"shared-trace-and-replace token\n";
    r.write(
        "trace_shared.txt",
        std::str::from_utf8(shared_bytes).unwrap(),
    );
    let project_id = r.workbench.current_project().unwrap().unwrap().project.id;
    let writes = WriteCoordinator::new();
    let buffers = Buffers::new(r.store.clone(), Arc::new(|_| {}));
    let project_files = Arc::new(ProjectFiles::new(
        r.workbench.clone(),
        writes.clone(),
        Box::new(|p| fs::remove_file(p)),
    ));
    let replace = ReplaceService::new(
        r.store.clone(),
        r.blobs.clone(),
        r.workbench.clone(),
        project_files,
        buffers,
        writes,
        Arc::new(|_| Vec::new()),
    );

    // 1. 不建立 ChangeBatch，仅在 Run 的 turn_context(role='attachment') 中引用 shared_blob，
    //    确保稍后清理追踪内容与彻底清除追踪时，全库唯一剩余引用来自 replace_checkpoint_entry.before_blob。
    let shared_blob = r
        .blobs
        .put(shared_bytes, "text/plain; charset=utf-8")
        .unwrap();
    {
        let mut store = r.store.lock().unwrap();
        let sha = shared_blob.id();
        let size = shared_bytes.len();
        store.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO blob (id, byte_len, media_type, created_at) \
             VALUES ('{sha}', {size}, 'text/plain; charset=utf-8', 100); \
             INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, snapshot_blob, truncated) \
             SELECT turn_id, 1, 'attachment', 'trace_shared.txt', '{sha}', {size}, 'sent', '{sha}', 0 \
             FROM run WHERE id = '{}' LIMIT 1;",
            r.run_id
        ));
        store
            .finish_run(&r.run_id, &durio_protocol::app::RunStatus::Completed, None)
            .unwrap();
    }

    // 2. 全局替换产生 replace_checkpoint_entry.before_blob == shared_blob.id。
    let query = SearchQuery {
        text: "token".to_owned(),
        case_sensitive: false,
        whole_word: false,
        regex: false,
        include: Vec::new(),
        exclude: Vec::new(),
        include_ignored: false,
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r.workspace_id.clone(),
        }),
    };
    let ReplacePreviewOutcome::Previewed { files, .. } = replace
        .preview(&ReplacePreviewRequest {
            query: query.clone(),
            replacement: "done".to_owned(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_id,
        ..
    } = replace
        .apply(&ApplyReplaceRequest {
            project_id,
            query,
            replacement: "done".to_owned(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r.workspace_id.clone(),
                path: "trace_shared.txt".to_owned(),
                expected_version: files[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply should succeed");
    };
    assert_eq!(
        r.store.lock().unwrap().replace_entries(&op_id).unwrap()[0].before_blob,
        Some(shared_blob.id().to_owned())
    );

    // 3. 追踪内容清理 + 追踪彻底清除后，该共享 Blob 仍受 replace_checkpoint_entry 保护，绝不进入孤立 Blob 回收。
    let cleanup =
        crate::trace_cleanup::TraceCleanup::new(r.store.clone(), r.blobs.clone(), r.area.clone());
    let sel = durio_protocol::app::RunSelection::Runs {
        run_ids: vec![r.run_id.clone()],
    };
    let cleaned = cleanup
        .clean(&r.workspace_id, &sel, &CopyChoice::default())
        .unwrap();
    assert!(
        cleaned
            .shared_attachments
            .iter()
            .any(|a| a.path.as_deref() == Some("trace_shared.txt")),
        "TraceCleanup::clean must detect blob shared with replace_checkpoint_entry: {cleaned:?}"
    );
    assert!(
        r.blobs.get_verified(shared_blob.id()).is_ok(),
        "trace content cleanup must never delete blob referenced by replace_checkpoint_entry"
    );
    cleanup
        .erase_in(
            crate::store::RunScope::Workspace(&r.workspace_id),
            &sel,
            &CopyChoice::default(),
        )
        .unwrap();
    {
        let mut store = r.store.lock().unwrap();
        let cols = store.blob_reference_columns().unwrap();
        assert!(
            store.is_blob_referenced(shared_blob.id(), &cols).unwrap(),
            "blob referenced by replace_checkpoint_entry must remain referenced after trace erasure"
        );
        assert_eq!(
            store
                .release_blob(shared_blob.id(), &cols, now_millis() + 10_000_000)
                .unwrap(),
            crate::blob_store::Collect::Referenced,
            "release_blob must NOT delete blob still referenced by replace_checkpoint_entry"
        );
    }
    assert!(r.blobs.get_verified(shared_blob.id()).is_ok());

    // 4. 撤销替换仍可精确恢复原文件字节。
    let UndoReplaceOutcome::Completed {
        status, restored, ..
    } = replace
        .undo(&UndoReplaceRequest {
            operation_id: op_id,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("replace undo must still work after trace cleanup & erasure");
    };
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 1);
    assert_eq!(
        fs::read(r.ws.join("trace_shared.txt")).unwrap(),
        shared_bytes
    );
}

#[tokio::test]
async fn preview_single_file_and_dirty_buffer_match_limit_overflow_sets_scope_limited() {
    // 1. 单个文件内匹配数超过 limits.matches 时，绝不静默丢弃：必须置 stats.limit = Matches 且 scope_limited = true。
    let fx = Fx::new().await;
    fx.write("only.txt", b"hit hit hit hit hit\n");
    let query = fx.query("hit", false);
    let ReplacePreviewOutcome::Previewed {
        files,
        stats,
        scope_limited,
        scope_limit_reasons,
    } = fx
        .replace
        .preview_within(
            &ReplacePreviewRequest {
                query,
                replacement: "ok".to_owned(),
                dirty_buffers: Vec::new(),
            },
            Limits {
                matches: 3,
                files: 100,
                time: Duration::from_secs(30),
            },
        )
        .unwrap()
    else {
        panic!("single-file overflow preview should succeed");
    };
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].matches.len(), 3);
    assert_eq!(stats.matches, 3);
    assert_eq!(stats.limit, Some(durio_protocol::app::SearchLimit::Matches));
    assert!(scope_limited);
    assert!(
        scope_limit_reasons
            .iter()
            .any(|r| r.contains("仅替换当前已预览范围")),
        "{scope_limit_reasons:?}"
    );

    // 2. 最后一个未被磁盘遍历访问到的脏缓冲溢出 limits.matches 时，同样立即置 stats.limit = Matches 且 scope_limited = true。
    let fx_dirty = Fx::new().await;
    fx_dirty.write(".gitignore", b"ignored_dirty.txt\n");
    fx_dirty.write("ignored_dirty.txt", b"disk\n");
    let dirty_query = fx_dirty.query("hit", false);
    let dirty_input = DirtyBufferInput {
        workspace_id: fx_dirty.workspace_id.clone(),
        path: "ignored_dirty.txt".to_owned(),
        target: fx_dirty.ws.join("ignored_dirty.txt").display().to_string(),
        text: "hit hit hit hit\n".to_owned(),
        base: fx_dirty.version("ignored_dirty.txt"),
        revision: 2,
        generation: 1,
    };
    let ReplacePreviewOutcome::Previewed {
        files: d_files,
        stats: d_stats,
        scope_limited: d_limited,
        ..
    } = fx_dirty
        .replace
        .preview_within(
            &ReplacePreviewRequest {
                query: dirty_query,
                replacement: "ok".to_owned(),
                dirty_buffers: vec![dirty_input],
            },
            Limits {
                matches: 2,
                files: 100,
                time: Duration::from_secs(30),
            },
        )
        .unwrap()
    else {
        panic!("unvisited dirty buffer overflow preview should succeed");
    };
    assert_eq!(d_files.len(), 1);
    assert_eq!(d_files[0].matches.len(), 2);
    assert_eq!(
        d_stats.limit,
        Some(durio_protocol::app::SearchLimit::Matches)
    );
    assert!(d_limited);
}

#[tokio::test]
async fn undo_settles_attempt_when_finish_replace_undo_fails_avoiding_wedged_blocker() {
    let fx = Fx::new().await;
    fx.write("a.txt", b"old val\n");
    let q = fx.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q.clone(), "new") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { operation_id, .. } =
        fx.apply_from_preview(q, "new", &files).await
    else {
        panic!("apply should succeed");
    };

    // 注入仅拦截 finish_replace_undo 的 UPDATE replace_operation 失败。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_finish_undo BEFORE UPDATE ON replace_operation \
         BEGIN SELECT RAISE(ABORT, 'injected finish_replace_undo failure'); END;",
    );

    let UndoReplaceOutcome::Completed {
        status,
        persistence_error,
        restored,
        ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo with finish failure should return Completed with persistence_error");
    };
    assert_eq!(status, ReplaceUndoStatus::Unknown);
    assert!(persistence_error.is_some());
    assert_eq!(restored.len(), 1);
    assert_eq!(fx.read("a.txt"), b"old val\n");

    // 关键：finish_replace_undo 失败后必须已调用 settle_replace_undo，绝不残留幻影 RestoringBatch 阻塞。
    let store = fx.store.lock().unwrap();
    assert!(
        !store.replace_undo_active(&operation_id).unwrap(),
        "replace_undo_active must be false after finish_replace_undo failure"
    );
    assert!(
        store.all_execution_blockers().unwrap().is_empty(),
        "no phantom RestoringBatch blocker may remain after finish_replace_undo failure"
    );
}

#[tokio::test]
async fn concurrent_active_undo_refuses_both_begin_and_held_with_undo_in_flight_and_preserves_mode()
{
    let fx = Fx::new().await;
    fx.write("a.txt", b"old a\n");
    fx.write("b.txt", b"old b\n");
    let q = fx.query("old", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q.clone(), "new") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { operation_id, .. } =
        fx.apply_from_preview(q, "new", &files).await
    else {
        panic!("apply should succeed");
    };

    // 1. 事务内存在在途撤销时：begin_replace_undo 与 record_replace_undo_held 均返回 Active（绝不误报 Cleared，也不改写条目为 held）。
    let active_attempt = {
        let mut store = fx.store.lock().unwrap();
        let crate::store::BeginUndoOutcome::Started(id) = store
            .begin_replace_undo(&operation_id, ReplaceUndoMode::HoldAll, &[], now_millis())
            .unwrap()
        else {
            panic!("first undo should start");
        };
        assert_eq!(
            store
                .begin_replace_undo(&operation_id, ReplaceUndoMode::HoldAll, &[], now_millis())
                .unwrap(),
            crate::store::BeginUndoOutcome::Active,
            "concurrent begin_replace_undo must return Active, not Cleared"
        );
        let entry_ids: Vec<i64> = store
            .replace_entries(&operation_id)
            .unwrap()
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(
            store
                .record_replace_undo_held(
                    &operation_id,
                    ReplaceUndoMode::CleanOnly,
                    &[],
                    &entry_ids,
                    now_millis(),
                )
                .unwrap(),
            crate::store::BeginUndoOutcome::Active,
            "concurrent record_replace_undo_held must return Active without mutating entries to held"
        );
        assert!(
            store
                .replace_entries(&operation_id)
                .unwrap()
                .iter()
                .all(|e| e.status == ReplaceEntryStatus::Applied)
        );
        id
    };

    // 2. 通过服务入口：在途撤销期间再次调用 undo 返回 UndoInFlight（而非 CheckpointCleared）。
    let UndoReplaceOutcome::Refused { reason, .. } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("service undo during active undo must refuse");
    };
    assert_eq!(reason, ReplaceUndoRefusal::UndoInFlight);

    // 3. 收束在途撤销后，令全部文件冲突并以 CleanOnly 模式调用 undo -> record_replace_undo_held 保留真实 mode = 'cleanOnly'。
    fx.store
        .lock()
        .unwrap()
        .settle_replace_undo(&active_attempt, now_millis())
        .unwrap();
    fx.write("a.txt", b"changed a\n");
    fx.write("b.txt", b"changed b\n");
    let UndoReplaceOutcome::Completed { status, .. } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::CleanOnly,
        })
        .await
        .unwrap()
    else {
        panic!("cleanOnly with 0 clean files should return Held");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);
    let attempts = fx
        .store
        .lock()
        .unwrap()
        .replace_undo_attempts(&operation_id)
        .unwrap();
    assert_eq!(
        attempts.last().unwrap().1,
        "cleanOnly",
        "record_replace_undo_held must record real request mode rather than hardcoding holdAll"
    );
}

/// 回归（Defect #2）：嵌套／重叠多 Workspace（`/proj` + `/proj/sub`）执行 `apply` 与 `undo` 时，
/// 必须先完成全部 `EditorWrite` 交接（期间零 `Publication` 租约持有）再原子取得全部 `Publication` 租约，
/// 避免在等待第二个 Workspace 的 WebView 探针期间与并发 `WriteCoordinator::protect_baseline` 发生 AB-BA 死锁。
#[tokio::test]
async fn overlapping_multi_workspace_apply_and_undo_never_deadlock_with_protect_baseline() {
    let fx = Fx::new().await;
    let sub_dir = fx.ws.join("sub");
    fs::create_dir_all(&sub_dir).unwrap();
    let durio_protocol::app::AddWorkspace::Added { view: sub_view, .. } = fx
        .workbench
        .add_workspace(&fx.project_id, async { Ok(Some(sub_dir.clone())) })
        .await
    else {
        panic!("adding nested sub-workspace should succeed");
    };
    let sub_ws_id = sub_view.workspace.id;
    let (_, sub_identity) = fx.workbench.registration_of(&sub_ws_id).unwrap().unwrap();
    let sub_scope = WriteScope::new(&sub_dir, sub_identity);

    fx.write("root.txt", b"old root\n");
    fs::write(sub_dir.join("child.txt"), b"old child\n").unwrap();
    fx.buffers.bind_editor();

    let capture_blocked = Arc::new(tokio::sync::Notify::new());
    let capture_blocked_hook = capture_blocked.clone();
    fx.writes
        .capture_waiting_for_publication
        .set(Box::new(move || {
            capture_blocked_hook.notify_waiters();
        }))
        .ok();

    let whole_query = SearchQuery {
        scope: Some(SearchScope::WholeProject {
            project_id: fx.project_id.clone(),
        }),
        ..fx.query("old", false)
    };
    let targets = vec![
        ReplaceFileTarget {
            workspace_id: fx.workspace_id.clone(),
            path: "root.txt".to_owned(),
            expected_version: fx.version("root.txt"),
            match_indices: None,
        },
        ReplaceFileTarget {
            workspace_id: sub_ws_id.clone(),
            path: "child.txt".to_owned(),
            expected_version: version(&fs::read(sub_dir.join("child.txt")).unwrap()),
            match_indices: None,
        },
    ];

    // Helper: 回答第 1 个 Workspace 的探针；收到第 2 个 Workspace 的探针时并发调用 protect_baseline(/proj/sub)，
    // 验证其不被先导 Publication 阻塞，随后释放 Capture 并回答第 2 个探针。
    let run_probe_race = |start_idx: usize| {
        let gates = fx.gates.clone();
        let buffers = fx.buffers.clone();
        let writes = fx.writes.clone();
        let sub_scope = sub_scope.clone();
        let capture_blocked = capture_blocked.clone();
        tokio::spawn(async move {
            let mut next = start_idx;
            let mut probes = Vec::with_capacity(2);
            while probes.len() < 2 {
                let maybe = {
                    let guard = gates.lock().unwrap();
                    if next < guard.len() {
                        let ev = guard[next].clone();
                        next += 1;
                        Some(ev)
                    } else {
                        None
                    }
                };
                if let Some(BufferGateEvent::Probe { request }) = maybe {
                    if probes.is_empty() {
                        buffers
                            .answer_probe(
                                &request.id,
                                &request.workspace_id,
                                EditorProbeAnswer::Checked { files: Vec::new() },
                            )
                            .unwrap();
                    }
                    probes.push(request);
                } else {
                    tokio::task::yield_now().await;
                }
            }
            let second = probes.pop().unwrap();
            let (cap_tx, cap_rx) = tokio::sync::oneshot::channel();
            let cap_task = tokio::spawn(async move {
                let lease = writes.protect_baseline(&sub_scope).await;
                let _ = cap_tx.send(lease);
            });
            // 若旧实现在探针 #2 之前就持有了 /proj 的 Publication 租约，protect_baseline 会触发 capture_blocked 并死锁；
            // 修复后此时零 Publication 租约被持有，protect_baseline 立即成功返回。
            let cap_lease = tokio::select! {
                res = cap_rx => Some(res.expect("protect_baseline task should not panic")),
                _ = capture_blocked.notified() => None,
            };
            buffers
                .answer_probe(
                    &second.id,
                    &second.workspace_id,
                    EditorProbeAnswer::Checked { files: Vec::new() },
                )
                .unwrap();
            drop(cap_lease);
            tokio::time::timeout(Duration::from_secs(2), cap_task)
                .await
                .expect("protect_baseline must complete without AB-BA deadlock")
                .unwrap();
        })
    };

    // 1. 验证 apply 阶段零 AB-BA 死锁。
    let probe_apply = run_probe_race(0);
    let ApplyReplaceOutcome::Completed {
        operation_id,
        applied,
        ..
    } = tokio::time::timeout(
        Duration::from_secs(2),
        fx.replace.apply(&ApplyReplaceRequest {
            project_id: fx.project_id.clone(),
            query: whole_query,
            replacement: "new".to_owned(),
            targets,
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        }),
    )
    .await
    .expect("multi-workspace apply must not deadlock with protect_baseline")
    .unwrap()
    else {
        panic!("apply should succeed");
    };
    probe_apply.await.unwrap();
    assert_eq!(applied.len(), 2);
    assert_eq!(fx.read("root.txt"), b"new root\n");
    assert_eq!(fs::read(sub_dir.join("child.txt")).unwrap(), b"new child\n");

    // 2. 验证 undo 阶段零 AB-BA 死锁。
    let gate_offset = fx.gates.lock().unwrap().len();
    let probe_undo = run_probe_race(gate_offset);
    let UndoReplaceOutcome::Completed {
        status, restored, ..
    } = tokio::time::timeout(
        Duration::from_secs(2),
        fx.replace.undo(&UndoReplaceRequest {
            operation_id,
            mode: ReplaceUndoMode::HoldAll,
        }),
    )
    .await
    .expect("multi-workspace undo must not deadlock with protect_baseline")
    .unwrap()
    else {
        panic!("undo should succeed");
    };
    probe_undo.await.unwrap();
    assert_eq!(status, ReplaceUndoStatus::Undone);
    assert_eq!(restored.len(), 2);
    assert_eq!(fx.read("root.txt"), b"old root\n");
    assert_eq!(fs::read(sub_dir.join("child.txt")).unwrap(), b"old child\n");
}

/// 回归（Defect #3 + #4 Seam 1）：
/// 1. 在途 `replace_operation`（Phase 1 已提交、Phase 2 尚未结束）必须阻断 Q6 `execution_blockers`
///    （`remove_workspace`、`erase_project`、`all_execution_blockers` / `restore_from_full_backup`），
///    但不误拦同项目无关 Workspace；正常结束后阻塞自动清零。
/// 2. `apply` Phase 2 在第 1 个文件落盘后持久化失败时：
///    - 必须把已写盘的 File #1 如实列入 `applied`（供编辑器刷新打开的干净标签）；
///    - 立即中止，绝不写入 File #2；
///    - 当场了结 `replace_operation`，绝不残留幻影 Q6 阻塞卡死至重启。
#[tokio::test]
async fn inflight_replace_operation_blocks_q6_and_phase2_persistence_failure_reports_written_file_without_wedging_blockers()
 {
    // Part A: 在途 replace_operation 必须出现在 Workspace / Project / All 三级 Q6 execution_blockers。
    let fx = Fx::new().await;
    fx.write("a.txt", b"needle 1\n");
    // 同项目添加第二个不参与本次替换的 Workspace ws2，验证 Workspace 作用域精准不误拦。
    let durio_protocol::app::AddWorkspace::Added { view: ws2_view, .. } = fx
        .workbench
        .add_workspace(&fx.project_id, async { Ok(Some(fx.ws2.clone())) })
        .await
    else {
        panic!("adding ws2 should succeed");
    };
    let ws2_id = ws2_view.workspace.id;

    let file_watch = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let erasure = Arc::new(ProjectErasure::new(
        fx.store.clone(),
        fx.blobs.clone(),
        fx.area.clone(),
        file_watch,
    ));

    let store_hook = fx.store.clone();
    let erasure_hook = erasure.clone();
    let project_id_hook = fx.project_id.clone();
    let ws1_id_hook = fx.workspace_id.clone();
    let ws2_id_hook = ws2_id.clone();
    let verified_inflight = Arc::new(Mutex::new(false));
    let verified_flag = verified_inflight.clone();
    fx.replace
        .before_disk_write
        .set(Box::new(move |op_id| {
            // 1) All（restore_from_full_backup 入口）必须包含该在途 replace_operation。
            let all = store_hook.lock().unwrap().all_execution_blockers().unwrap();
            assert!(
                all.iter()
                    .any(|b| b.kind == ExecutionBlockerKind::RestoringBatch && b.id == op_id),
                "all_execution_blockers must include in-flight replace_operation {op_id}: {all:?}"
            );

            // 2) remove_workspace(ws1) 必须因在途 replace_operation 被拒。
            let rm_ws1 = erasure_hook.remove_workspace(&ws1_id_hook).unwrap();
            let RemoveWorkspace::Refused {
                reason:
                    RemoveWorkspaceRefusal::ActiveExecutions {
                        blockers: ws1_blockers,
                    },
            } = rm_ws1
            else {
                panic!("remove_workspace(ws1) must refuse during in-flight replace: {rm_ws1:?}");
            };
            assert!(
                ws1_blockers
                    .iter()
                    .any(|b| b.kind == ExecutionBlockerKind::RestoringBatch && b.id == op_id),
                "{ws1_blockers:?}"
            );

            // 3) erase_project(project_id) 必须因在途 replace_operation 被拒。
            let erased = erasure_hook
                .erase_project(&project_id_hook, &CopyChoice::default())
                .unwrap();
            let EraseProjectOutcome::Refused {
                reason:
                    EraseProjectRefusal::ActiveExecutions {
                        blockers: proj_blockers,
                    },
            } = erased
            else {
                panic!("erase_project must refuse during in-flight replace: {erased:?}");
            };
            assert!(
                proj_blockers
                    .iter()
                    .any(|b| b.kind == ExecutionBlockerKind::RestoringBatch && b.id == op_id),
                "{proj_blockers:?}"
            );

            // 4) 同项目未参与本次替换的 ws2 不应被 ws1 的单目录替换误拦（可直接通过公开 remove_workspace 移除）。
            let rm_ws2 = erasure_hook.remove_workspace(&ws2_id_hook).unwrap();
            assert!(
                matches!(rm_ws2, RemoveWorkspace::Removed { .. }),
                "unrelated workspace must not be blocked by single-workspace replace: {rm_ws2:?}"
            );

            *verified_flag.lock().unwrap() = true;
        }))
        .ok();

    let q = fx.query("needle", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q.clone(), "done") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed { applied, .. } =
        fx.apply_from_preview(q, "done", &files).await
    else {
        panic!("apply should succeed");
    };
    assert!(*verified_inflight.lock().unwrap());
    assert_eq!(applied.len(), 1);
    assert!(
        fx.store
            .lock()
            .unwrap()
            .all_execution_blockers()
            .unwrap()
            .is_empty(),
        "completed replace_operation must clear Q6 blockers"
    );

    // Part B: apply Phase 2 在 File #1 写盘成功后持久化失败 ->
    // File #1 必须出现在 applied 中，File #2 绝不写盘，且 replace_operation 已了结（零残留 Q6 阻塞）。
    let fx_p2 = Fx::new().await;
    fx_p2.write("a.txt", b"needle 1\n");
    fx_p2.write("b.txt", b"needle 2\n");
    let q2 = fx_p2.query("needle", false);
    let ReplacePreviewOutcome::Previewed { mut files, .. } = fx_p2.preview_disk(q2.clone(), "done")
    else {
        panic!("preview should succeed");
    };
    files.sort_by(|x, y| x.path.cmp(&y.path));
    fx_p2.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_apply_p2 BEFORE UPDATE ON replace_checkpoint_entry \
         BEGIN SELECT RAISE(ABORT, 'injected apply phase2 failure'); END;",
    );
    let ApplyReplaceOutcome::Completed {
        operation_id,
        status,
        applied,
        can_undo,
        persistence_error,
        ..
    } = fx_p2.apply_from_preview(q2, "done", &files).await
    else {
        panic!("apply phase2 failure should return Completed with persistence_error");
    };
    assert!(persistence_error.is_some());
    assert_eq!(status, ReplaceOperationStatus::Unknown);
    assert!(!can_undo);
    assert_eq!(
        applied.len(),
        1,
        "already-written file 1 MUST be reported in applied so clean open tabs refresh"
    );
    assert_eq!(applied[0].path, "a.txt");
    assert_eq!(fx_p2.read("a.txt"), b"done 1\n");
    assert_eq!(fx_p2.read("b.txt"), b"needle 2\n");

    let store = fx_p2.store.lock().unwrap();
    let op_row = store.replace_operation(&operation_id).unwrap().unwrap();
    assert_eq!(op_row.status, ReplaceOperationStatus::Unknown);
    assert!(
        op_row.ended_at.is_some(),
        "replace_operation must be settled on Phase-2 persistence failure"
    );
    assert!(
        store.all_execution_blockers().unwrap().is_empty(),
        "settled Phase-2 persistence failure must NEVER wedge Q6 blockers"
    );
}

/// 回归（Defect #4 Seam 3）：`undo` Phase 2 在第 1 个文件已写回磁盘后持久化失败时，
/// 绝不能伪报 `ReplaceUndoStatus::Held`（零磁盘写入）或丢弃 `restored`，
/// 必须返回 `ReplaceUndoStatus::Unknown`、在 `restored` 中如实列出已写盘的 File #1、
/// 立即中止不写 File #2，并当场了结撤销尝试不留幻影阻塞。
#[tokio::test]
async fn undo_phase2_persistence_failure_after_disk_write_returns_unknown_lists_restored_and_settles()
 {
    let fx = Fx::new().await;
    fx.write("a.txt", b"old 1\n");
    fx.write("b.txt", b"old 2\n");
    let q = fx.query("old", false);
    let ReplacePreviewOutcome::Previewed { mut files, .. } = fx.preview_disk(q.clone(), "new")
    else {
        panic!("preview should succeed");
    };
    files.sort_by(|x, y| x.path.cmp(&y.path));
    let ApplyReplaceOutcome::Completed { operation_id, .. } =
        fx.apply_from_preview(q, "new", &files).await
    else {
        panic!("apply should succeed");
    };
    assert_eq!(fx.read("a.txt"), b"new 1\n");
    assert_eq!(fx.read("b.txt"), b"new 2\n");

    // 注入拦截 Phase 2 `record_replace_undo_item` 的触发器（不影响 Phase 1 INSERT）。
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_undo_p2 BEFORE UPDATE ON replace_checkpoint_entry \
         BEGIN SELECT RAISE(ABORT, 'injected undo phase2 failure'); END;",
    );

    let UndoReplaceOutcome::Completed {
        status,
        restored,
        persistence_error,
        ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: operation_id.clone(),
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo phase2 failure should return Completed with persistence_error");
    };

    assert!(persistence_error.is_some());
    assert_ne!(
        status,
        ReplaceUndoStatus::Held,
        "undo with an already-written disk file MUST NEVER masquerade as Held"
    );
    assert_eq!(status, ReplaceUndoStatus::Unknown);
    assert_eq!(
        restored.len(),
        1,
        "file 1 was already restored on disk and MUST appear in restored so clean open tabs refresh"
    );
    assert_eq!(restored[0].path, "a.txt");
    assert_eq!(
        fx.read("a.txt"),
        b"old 1\n",
        "file 1 was restored on disk before persistence failed"
    );
    assert_eq!(
        fx.read("b.txt"),
        b"new 2\n",
        "file 2 must NEVER be written after persistence failure on file 1"
    );

    let store = fx.store.lock().unwrap();
    assert!(!store.replace_undo_active(&operation_id).unwrap());
    assert!(
        store.all_execution_blockers().unwrap().is_empty(),
        "settled undo attempt must not wedge Q6 blockers"
    );
}

/// 规格 154 Seam B（票 158 + 票 157）：
/// 1. 同一活跃 Agent `ChangeBatch` 期间同时发生 158 `FileOperation::Move` 与 157 `replace`／`undo`：
///    两者均不污染 `change_batch`，双边移动路径与替换／撤销路径均正确标为 `IncludesYourEdits`，
///    且 Agent 整批恢复（`HoldBatch`）全部暂缓、零覆写；
/// 2. 157 替换文件后经 158 `Move` 移走，再触发 157 `undo`：必须返回 `ReplaceUndoStatus::Held`
///    （`Deleted` 冲突）、零磁盘写入且绝不覆写移动后的文件；
/// 3. `store/review.rs` 核验：`replace_undo_attempt` 在同对象重新定位与 `finish_replace_undo` 失败收束
///    （`coalesce(ended_at, settled_at)`）后仍被 `written_saves` 准确归因。
#[tokio::test]
async fn seam_b_move_and_replace_undo_combined_provenance_and_move_then_undo_holds() {
    let lookup_object = |pf: &ProjectFiles, ws_id: &str, dir: &str, name: &str| -> String {
        let ListDirectory::Listed { entries, .. } = pf.list_directory_in(Some(ws_id), dir).unwrap()
        else {
            panic!("listing {dir} should succeed");
        };
        entries
            .into_iter()
            .find(|e| e.name == name)
            .expect("entry should exist")
            .object
    };

    // Part 1: 同一 Agent ChangeBatch 同时重叠 158 Move 与 157 replace + undo。
    let r = review_fx().await;
    r.write("src/moved.txt", "move-orig\n");
    r.write("shared.txt", "agent_v0 foo\n");
    r.write("undone.txt", "agent_v0 bar\n");
    fs::create_dir_all(r.ws.join("dst")).unwrap();
    let project_id = r.workbench.current_project().unwrap().unwrap().project.id;
    let writes = WriteCoordinator::new();
    let buffers = Buffers::new(r.store.clone(), Arc::new(|_| {}));
    let project_files = Arc::new(ProjectFiles::new(
        r.workbench.clone(),
        writes.clone(),
        Box::new(|p| fs::remove_file(p)),
    ));
    let replace = ReplaceService::new(
        r.store.clone(),
        r.blobs.clone(),
        r.workbench.clone(),
        project_files.clone(),
        buffers.clone(),
        writes.clone(),
        Arc::new(|_| Vec::new()),
    );
    let restore = Restore::new(r.store.clone(), r.blobs.clone(), buffers, writes);

    let batch = r.open_batch();
    let batches_before = r.review.batches(&r.workspace_id).unwrap().len();
    r.write("shared.txt", "agent_v1 foo\n");
    r.write("undone.txt", "agent_v1 bar\n");

    // 158 Move: src/moved.txt -> dst/moved.txt，随后 Agent 重建 src/moved.txt。
    let moved_obj = lookup_object(&project_files, &r.workspace_id, "src", "moved.txt");
    let move_res = project_files
        .perform_in(
            Some(&r.workspace_id),
            &FileOperation::Move {
                path: "src/moved.txt".into(),
                object: moved_obj,
                target_dir: "dst".into(),
            },
        )
        .unwrap();
    assert!(
        matches!(move_res, FileOperationOutcome::Done { ref path, .. } if path == "dst/moved.txt"),
        "{move_res:?}"
    );
    r.write("src/moved.txt", "agent-recreated-source\n");

    // 157 replace on shared.txt (foo -> user_foo)
    let make_query = |text: &str| SearchQuery {
        text: text.to_owned(),
        case_sensitive: false,
        whole_word: false,
        regex: false,
        include: Vec::new(),
        exclude: Vec::new(),
        include_ignored: false,
        scope: Some(SearchScope::CurrentWorkspace {
            workspace_id: r.workspace_id.clone(),
        }),
    };
    let q_foo = make_query("foo");
    let ReplacePreviewOutcome::Previewed { files: f_foo, .. } = replace
        .preview(&ReplacePreviewRequest {
            query: q_foo.clone(),
            replacement: "user_foo".into(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("preview foo should succeed");
    };
    let ApplyReplaceOutcome::Completed { applied, .. } = replace
        .apply(&ApplyReplaceRequest {
            project_id: project_id.clone(),
            query: q_foo,
            replacement: "user_foo".into(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r.workspace_id.clone(),
                path: "shared.txt".into(),
                expected_version: f_foo[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply foo should succeed");
    };
    assert_eq!(applied.len(), 1);

    // 157 replace + undo on undone.txt (bar -> user_bar -> undone back to bar)
    let q_bar = make_query("bar");
    let ReplacePreviewOutcome::Previewed { files: f_bar, .. } = replace
        .preview(&ReplacePreviewRequest {
            query: q_bar.clone(),
            replacement: "user_bar".into(),
            dirty_buffers: Vec::new(),
        })
        .unwrap()
    else {
        panic!("preview bar should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_bar,
        ..
    } = replace
        .apply(&ApplyReplaceRequest {
            project_id: project_id.clone(),
            query: q_bar,
            replacement: "user_bar".into(),
            targets: vec![ReplaceFileTarget {
                workspace_id: r.workspace_id.clone(),
                path: "undone.txt".into(),
                expected_version: f_bar[0].version.clone(),
                match_indices: None,
            }],
            force_busy_targets: Vec::new(),
            scope_limited: false,
            dirty_buffers: Vec::new(),
        })
        .await
        .unwrap()
    else {
        panic!("apply bar should succeed");
    };
    let UndoReplaceOutcome::Completed {
        status: undo_bar_status,
        ..
    } = replace
        .undo(&UndoReplaceRequest {
            operation_id: op_bar,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo bar should succeed");
    };
    assert_eq!(undo_bar_status, ReplaceUndoStatus::Undone);

    r.settle(&batch);
    assert_eq!(
        r.review.batches(&r.workspace_id).unwrap().len(),
        batches_before,
        "158 Move and 157 replace/undo must NEVER create Agent change_batch records"
    );

    let reviews = r.reviews();
    for path in ["src/moved.txt", "dst/moved.txt", "shared.txt", "undone.txt"] {
        let file = reviews[0]
            .files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("expected {path} in batch review"));
        assert!(
            file.sources.contains(&ChangeSource::IncludesYourEdits),
            "path {path} must carry IncludesYourEdits: {:?}",
            file.sources
        );
    }

    let RestoreOutcome::Done {
        restore: restore_rec,
    } = restore
        .restore(&durio_protocol::app::RestoreChanges {
            batch_id: batch.clone(),
            scope: AcceptScope::Batch,
            paths: Vec::new(),
            on_conflict: ConflictChoice::HoldBatch,
        })
        .await
        .unwrap()
    else {
        panic!("restore should return Done(Held)");
    };
    assert_eq!(restore_rec.state, durio_protocol::app::RestoreState::Held);
    for path in ["src/moved.txt", "dst/moved.txt", "shared.txt", "undone.txt"] {
        assert!(
            restore_rec.items.iter().any(|i| {
                i.path == path
                    && matches!(
                        i.outcome,
                        Some(RestoreItemOutcome::Conflict {
                            conflict: RestoreConflict::MixedSource
                        })
                    )
            }),
            "expected MixedSource conflict on {path}: {:?}",
            restore_rec.items
        );
    }
    assert_eq!(
        fs::read(r.ws.join("dst/moved.txt")).unwrap(),
        b"move-orig\n"
    );
    assert_eq!(
        fs::read(r.ws.join("shared.txt")).unwrap(),
        b"agent_v1 user_foo\n"
    );
    assert_eq!(
        fs::read(r.ws.join("undone.txt")).unwrap(),
        b"agent_v1 bar\n"
    );

    // Part 2: 157 replace 写盘后，158 Move 移走该文件，再触发 157 undo -> Held(Deleted) + 零覆写。
    let fx = Fx::new().await;
    fx.write("src/target.txt", b"before token\n");
    fs::create_dir_all(fx.ws.join("dst")).unwrap();
    let q = fx.query("token", false);
    let ReplacePreviewOutcome::Previewed { files, .. } = fx.preview_disk(q.clone(), "after") else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_move,
        applied,
        ..
    } = fx.apply_from_preview(q, "after", &files).await
    else {
        panic!("apply should succeed");
    };
    assert_eq!(applied.len(), 1);
    assert_eq!(fx.read("src/target.txt"), b"before after\n");

    let target_obj = lookup_object(&fx.project_files, &fx.workspace_id, "src", "target.txt");
    let moved = fx
        .project_files
        .perform_in(
            Some(&fx.workspace_id),
            &FileOperation::Move {
                path: "src/target.txt".into(),
                object: target_obj,
                target_dir: "dst".into(),
            },
        )
        .unwrap();
    assert!(
        matches!(moved, FileOperationOutcome::Done { ref path, .. } if path == "dst/target.txt"),
        "{moved:?}"
    );

    let UndoReplaceOutcome::Completed {
        status,
        restored,
        conflicts,
        ..
    } = fx
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_move,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo after 158 Move must return Completed(Held)");
    };
    assert_eq!(status, ReplaceUndoStatus::Held);
    assert!(restored.is_empty(), "Held must perform zero disk writes");
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].path, "src/target.txt");
    assert_eq!(conflicts[0].reason, ReplaceUndoConflictReason::Deleted);
    assert!(
        !fx.ws.join("src/target.txt").exists(),
        "undo must never recreate moved-away file"
    );
    assert_eq!(
        fx.read("dst/target.txt"),
        b"before after\n",
        "moved file content must remain intact"
    );

    // Part 3: 验证 store/review.rs 清理：finish_replace_undo 失败收束后（ended_at IS NULL, settled_at IS NOT NULL）
    // 且 Workspace 同对象重新定位后，written_saves 仍按 coalesce(ended_at, settled_at) 与 workspace JOIN 准确命中。
    let fx_prov = Fx::new().await;
    fx_prov.write("reloc.txt", b"old_val\n");
    let orig_sha = version(b"old_val\n").sha256;
    let q_p = fx_prov.query("old_val", false);
    let ReplacePreviewOutcome::Previewed { files: pf, .. } =
        fx_prov.preview_disk(q_p.clone(), "new_val")
    else {
        panic!("preview should succeed");
    };
    let ApplyReplaceOutcome::Completed {
        operation_id: op_prov,
        ..
    } = fx_prov.apply_from_preview(q_p, "new_val", &pf).await
    else {
        panic!("apply should succeed");
    };
    fx_prov.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_finish_prov BEFORE UPDATE ON replace_operation \
         BEGIN SELECT RAISE(ABORT, 'injected finish failure'); END;",
    );
    let UndoReplaceOutcome::Completed {
        status: prov_status,
        persistence_error,
        ..
    } = fx_prov
        .replace
        .undo(&UndoReplaceRequest {
            operation_id: op_prov,
            mode: ReplaceUndoMode::HoldAll,
        })
        .await
        .unwrap()
    else {
        panic!("undo should return Completed");
    };
    assert_eq!(prov_status, ReplaceUndoStatus::Unknown);
    assert!(persistence_error.is_some());

    // 模拟同对象重新定位后，written_saves 按新路径与 coalesce(ended_at, settled_at) 均可命中已恢复的 orig_sha。
    let relocated_root = fx_prov.root.join("ws1-relocated");
    fx_prov
        .store
        .lock()
        .unwrap()
        .inject_failure_for_test(&format!(
            "UPDATE workspace SET root_path = '{}' WHERE id = '{}';",
            relocated_root.display(),
            fx_prov.workspace_id
        ));
    let relocated_abs = relocated_root.join("reloc.txt").display().to_string();
    let saves = fx_prov
        .store
        .lock()
        .unwrap()
        .written_saves(&relocated_abs)
        .unwrap();
    assert!(
        saves.iter().any(|s| s.sha256 == orig_sha),
        "written_saves must match settled partial undo across relocated workspace via coalesce(ended_at, settled_at) + workspace JOIN: {saves:?}"
    );
}
