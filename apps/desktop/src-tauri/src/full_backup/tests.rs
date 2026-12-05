//! 完整备份、检验、全局 Q6 拦截、安全移旁恢复与全类撤权账本重放测试（票 151，接缝 ①）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_platform::CredentialFailure;
use durio_protocol::app::{
    ApprovalDecision, ApprovalState, CredentialProblem, CredentialState, ExecutionBlockerKind,
    FullBackupRestoreOutcome, FullBackupRestoreRefusal, HistoryEntityKind, HistorySearchQuery,
    ModelServiceChange, ModelServiceState, ModelSettings, ProviderBinding, RuleDisabled,
    RunSelection,
};
use durio_protocol::control::AccessAction;
use rusqlite::Connection;

use super::{
    BackupManifest, MANIFEST_FILE, create_backup, format_utc_stamp, inspect_backup, restore_backup,
};
use crate::approvals::Resource;
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::file_watch::FileWatch;
use crate::gateway::GatewayLaunch;
use crate::host::{Host, Launched};
use crate::ledger::{Entry, Ledger, ModelServiceLedgerAction};
use crate::model_service::ModelSources;
use crate::model_settings::ModelConfig;
use crate::project_erasure::ProjectErasure;
use crate::snapshot_restore::{
    disable_rules_after_restore, parse_replaced_dir, replay_ledger_after_restore,
};
use crate::store::{
    CoreStore, NewApproval, NewRun, NewToolCall, SCHEMA_VERSION, ToolCallEnd, ToolEnd,
    search_history_at,
};
use crate::supervisor::SupervisorLaunch;
use crate::test_support::{FakeCredentials, all_file_bytes, contains, file_digests, sha256};
use crate::trace_cleanup::TraceCleanup;
use crate::workspace::ProtectedDirs;

const KEYCHAIN_SERVICE: &str = "app.durio.desktop.test.full-backup";
const SYNTHETIC_SECRET: &str = "sk-synthetic-full-backup-secret-do-not-leak";

fn test_binding(model_service: &str) -> ProviderBinding {
    ProviderBinding {
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
        service_id: None,
        model_service: model_service.into(),
        model_id: "model-a".into(),
        protocol: "openai-responses".into(),
        upstream_base_url: "https://api.example.test/v1".into(),
        relay_endpoint: "http://127.0.0.1:2/runs/r/v1".into(),
        credential_source: Some("登录钥匙串 backup-key（设置修订 1）".into()),
        model_source: None,
        parameters: None,
    }
}

fn model_settings(label: &str, credential_name: &str) -> ModelSettings {
    ModelSettings {
        label: label.into(),
        base_url: "https://api.example.test/v1".into(),
        model_id: "model-a".into(),
        credential_name: credential_name.into(),
    }
}

/// 在 `store` 中构造一条带模型请求、Attempt Blob 与已结束 ToolCall（含输出 Blob）的已完成 Run。
/// 返回 `(run_id, tool_call_id, blob_ids)`。
fn seed_finished_run_with_blobs(
    store: &mut CoreStore,
    blobs: &BlobStore,
    workspace_id: &str,
    workspace_root: &str,
    run_id: &str,
    input: &str,
    tag: &str,
) -> (String, String, Vec<String>) {
    let binding = test_binding("OpenDesign");
    store
        .accept_run(NewRun {
            run_id,
            workspace_id,
            input,
            binding: &binding,
        })
        .unwrap();
    let req_blob = blobs
        .put(format!("req-{tag}").as_bytes(), "application/json")
        .unwrap();
    let resp_blob = blobs
        .put(format!("resp-{tag}").as_bytes(), "text/event-stream")
        .unwrap();
    let out_blob = blobs
        .put(
            format!("out-{tag}\n").as_bytes(),
            "text/plain; charset=utf-8",
        )
        .unwrap();
    let ids = store
        .begin_attempt(run_id, "POST", "/responses", &req_blob, &[])
        .unwrap();
    let call_id = format!("call-{tag}");
    let usage = durio_protocol::app::AttemptUsage::default();
    store
        .finish_attempt(
            &ids.attempt_id,
            &crate::store::AttemptEnd {
                state: durio_protocol::app::AttemptState::Completed,
                http_status: Some(200),
                response: Some(&resp_blob),
                usage: &usage,
                error: None,
                proposed_calls: std::slice::from_ref(&call_id),
            },
        )
        .unwrap();
    let tool_call_id = store
        .register_tool_call(&NewToolCall {
            run_id,
            provider_call_id: &format!("{call_id}|fc"),
            model_call_id: &call_id,
            tool: "bash",
            command: &format!("echo {tag}"),
            workspace_root,
            executor: "executionSupervisor",
            proposed_by: &ids.model_request_id,
        })
        .unwrap();
    let exited = ToolEnd::Exited {
        exit_code: 0,
        signal: None,
    };
    store
        .finish_tool_call(
            &tool_call_id,
            &ToolCallEnd {
                git_effects: None,
                state: &exited,
                output: Some(&out_blob),
                stop_requested: false,
                host_stop: None,
                process: None,
            },
        )
        .unwrap();
    store
        .finish_run(
            run_id,
            &durio_protocol::app::RunStatus::Completed,
            Some(&format!("reply-{tag}")),
        )
        .unwrap();
    (
        run_id.to_owned(),
        tool_call_id,
        vec![
            req_blob.id().to_owned(),
            resp_blob.id().to_owned(),
            out_blob.id().to_owned(),
        ],
    )
}

fn copy_dir_recursive(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir_recursive(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

#[test]
fn utc_stamp_formats_known_epochs_deterministically() {
    assert_eq!(format_utc_stamp(0), "19700101-000000");
    assert_eq!(format_utc_stamp(1_700_000_000_000), "20231114-221320");
    assert_eq!(format_utc_stamp(1_709_164_800_000), "20240229-000000");
}

#[test]
fn create_backup_produces_consistent_snapshot_verified_blobs_and_excludes_sensitive_dirs() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();

    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let protected = ProtectedDirs::new(home.path(), area.root());

    let credentials = Arc::new(FakeCredentials::default());
    let sources = Arc::new(ModelSources::new(
        Box::new(|_| None),
        credentials.clone(),
        KEYCHAIN_SERVICE.into(),
    ));
    let model = ModelConfig::new(store.clone(), sources.clone());
    model.save(
        model_settings("OpenDesign", "backup-key"),
        Some(SYNTHETIC_SECRET.into()),
    );

    let (ws, blob_ids) = {
        let mut s = store.lock().unwrap();
        let ws = s
            .register_workspace(ws_dir.path().to_str().unwrap())
            .unwrap();
        let (_, _, blob_ids) = seed_finished_run_with_blobs(
            &mut s,
            &blobs,
            &ws.id,
            &ws.root_path,
            "run-1",
            "hello backup",
            "run1",
        );
        (ws, blob_ids)
    };
    // 放入一份未被核心库引用的孤儿 Blob：备份不应纳入。
    let orphan = blobs
        .put(b"orphan-blob-not-referenced", "text/plain")
        .unwrap();

    // 在应用数据区构造各类明确排除的目录与文件。
    let prov = area.provider_dir("pi-sdk", &ws.id).unwrap();
    std::fs::write(prov.join("private.json"), b"provider-secret").unwrap();
    std::fs::create_dir_all(area.index_dir().join(&ws.id)).unwrap();
    std::fs::write(area.index_dir().join(&ws.id).join("idx.db"), b"index").unwrap();
    std::fs::create_dir_all(area.copies_dir().join(&ws.id)).unwrap();
    std::fs::write(area.copies_dir().join(&ws.id).join("copy.txt"), b"copy").unwrap();
    std::fs::create_dir_all(area.backups_dir()).unwrap();
    std::fs::write(area.backups_dir().join("core-v1-old.db"), b"snap").unwrap();
    std::fs::create_dir_all(area.root().join("replaced/core-1")).unwrap();
    std::fs::write(area.root().join("replaced/core-1/core.db"), b"old").unwrap();
    Ledger::new(&area)
        .append(&Entry::ApprovalRevocation {
            at: 100,
            approval_id: "ap-old".into(),
        })
        .unwrap();
    area.logs()
        .host
        .prepare()
        .and_then(|()| {
            area.logs()
                .host
                .append(serde_json::json!({"event": "test"}), true)
        })
        .unwrap();

    let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let backup_dir = PathBuf::from(&created.directory);

    assert!(backup_dir.is_dir());
    assert!(
        backup_dir
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("durio-backup-")
    );
    assert!(
        std::fs::read_dir(out_dir.path()).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_str()
            .unwrap()
            .ends_with(".partial")),
        "no .partial staging dir left behind"
    );
    assert_eq!(created.schema_version, SCHEMA_VERSION);
    assert_eq!(created.blob_count, blob_ids.len() as u64);
    assert!(created.missing_blobs.is_empty());
    assert_eq!(created.core_db_sha256, sha256(&backup_dir.join("core.db")));

    for id in &blob_ids {
        let p = backup_dir.join("blobs").join(&id[..2]).join(id);
        assert!(p.is_file(), "referenced blob {id} copied");
        assert_eq!(sha256(&p), *id);
    }
    assert!(
        !backup_dir
            .join("blobs")
            .join(&orphan.id()[..2])
            .join(orphan.id())
            .exists(),
        "unreferenced orphan blob must not enter backup"
    );
    for forbidden in [
        "providers.noindex",
        "index.noindex",
        "copies",
        "ledger",
        "backups",
        "replaced",
        "logs",
    ] {
        assert!(
            !backup_dir.join(forbidden).exists(),
            "{forbidden} must be excluded from backup"
        );
    }
    for (path, bytes) in all_file_bytes(&backup_dir) {
        assert!(
            !contains(&bytes, SYNTHETIC_SECRET),
            "credential secret leaked into {}",
            path.display()
        );
    }

    // 纯只读检验：不改动备份目录任何字节，统计与钥匙串状态准确。
    let before_inspect = file_digests(&backup_dir);
    let inspected = inspect_backup(&backup_dir, &area, SCHEMA_VERSION, &sources).unwrap();
    assert_eq!(file_digests(&backup_dir), before_inspect);
    assert!(inspected.valid, "{inspected:?}");
    assert_eq!(inspected.project_count, 1);
    assert_eq!(inspected.workspace_count, 1);
    assert_eq!(inspected.run_count, 1);
    assert_eq!(inspected.credentials.len(), 1);
    assert_eq!(inspected.credentials[0].credential_name, "backup-key");
    assert_eq!(inspected.credentials[0].problem, None);

    // 钥匙串移除该项后，inspect_backup 如实报告缺失。
    credentials.set(
        KEYCHAIN_SERVICE,
        "backup-key",
        Err(CredentialFailure::Missing),
    );
    let after_missing = inspect_backup(&backup_dir, &area, SCHEMA_VERSION, &sources).unwrap();
    assert!(after_missing.valid);
    assert_eq!(
        after_missing.credentials[0].problem,
        Some(CredentialProblem::Missing)
    );

    // 同秒连续两次写入同一父目录必须生成互不碰撞的独立备份目录（回归：UUIDv7 前 8 位为高位时间戳）。
    let second = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    assert_ne!(second.directory, created.directory);
    assert!(
        Path::new(&created.directory)
            .join("manifest.json")
            .is_file()
    );
    assert!(Path::new(&second.directory).join("manifest.json").is_file());
}

#[test]
fn create_backup_refuses_app_data_area_symlinks_and_protected_locations() {
    let container = tempfile::tempdir().unwrap();
    let data_dir = container.path().join("app-data");
    let nested_in_data = data_dir.join("nested");
    std::fs::create_dir_all(&nested_in_data).unwrap();
    let home = tempfile::tempdir().unwrap();
    let keychains = home.path().join("Library/Keychains");
    std::fs::create_dir_all(&keychains).unwrap();

    let outside = tempfile::tempdir().unwrap();
    let alias_to_data = outside.path().join("alias-to-data");
    std::os::unix::fs::symlink(&data_dir, &alias_to_data).unwrap();
    let real_target = outside.path().join("real-target");
    std::fs::create_dir_all(&real_target).unwrap();
    let alias_to_outside = outside.path().join("alias-to-outside");
    std::os::unix::fs::symlink(&real_target, &alias_to_outside).unwrap();

    let area = Arc::new(AppDataArea::reacquire(&data_dir).unwrap());
    let _store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());

    let cases: [(&Path, &str); 9] = [
        (area.root(), "应用数据区"),
        (&nested_in_data, "应用数据区"),
        (container.path(), "应用数据区"),
        (&alias_to_data, "应用数据区"),
        (&alias_to_outside, "符号链接"),
        (home.path(), "主目录"),
        (&keychains, "凭证库"),
        (Path::new("/"), "根卷"),
        (Path::new("relative/dir"), "绝对路径"),
    ];
    for (dir, expected) in cases {
        let err = create_backup(&area, &blobs, &protected, dir, "0.1.0").unwrap_err();
        assert!(
            err.contains(expected),
            "path {} expected {expected:?}, got: {err}",
            dir.display()
        );
    }
    assert!(std::fs::read_dir(&real_target).unwrap().next().is_none());
}

#[test]
fn create_backup_honestly_records_missing_and_corrupt_blobs_without_copying_bad_bytes() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();

    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());
    let sources = ModelSources::unconfigured();

    let ws = store
        .register_workspace(ws_dir.path().to_str().unwrap())
        .unwrap();
    let (_, _, blob_ids) = seed_finished_run_with_blobs(
        &mut store,
        &blobs,
        &ws.id,
        &ws.root_path,
        "run-gap",
        "gap test",
        "gap",
    );
    let [good_id, missing_id, corrupt_id] = &blob_ids[..] else {
        panic!("expected 3 blobs: {blob_ids:?}");
    };
    std::fs::remove_file(blobs.path_for_test(missing_id)).unwrap();
    std::fs::write(blobs.path_for_test(corrupt_id), b"CORRUPTED_BAD_BYTES").unwrap();

    let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let backup_dir = PathBuf::from(&created.directory);

    assert_eq!(created.blob_count, 1);
    assert_eq!(created.missing_blobs.len(), 2);
    let gaps: BTreeMap<&str, &str> = created
        .missing_blobs
        .iter()
        .map(|g| (g.id.as_str(), g.reason.as_str()))
        .collect();
    assert!(gaps[missing_id.as_str()].contains("内容缺失"), "{gaps:?}");
    assert!(gaps[corrupt_id.as_str()].contains("内容损坏"), "{gaps:?}");
    assert!(
        backup_dir
            .join("blobs")
            .join(&good_id[..2])
            .join(good_id)
            .is_file()
    );
    assert!(
        !backup_dir
            .join("blobs")
            .join(&missing_id[..2])
            .join(missing_id)
            .exists()
    );
    assert!(
        !backup_dir
            .join("blobs")
            .join(&corrupt_id[..2])
            .join(corrupt_id)
            .exists()
    );
    for (path, bytes) in all_file_bytes(&backup_dir) {
        assert!(
            !contains(&bytes, "CORRUPTED_BAD_BYTES"),
            "corrupt bytes must never be written into {}",
            path.display()
        );
    }

    let inspected = inspect_backup(&backup_dir, &area, SCHEMA_VERSION, &sources).unwrap();
    assert!(inspected.valid, "{inspected:?}");
    assert_eq!(inspected.missing_blobs, created.missing_blobs);
}

#[test]
fn inspect_backup_rejects_tampering_missing_files_path_escape_symlinks_and_newer_schema() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();

    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());
    let sources = ModelSources::unconfigured();

    let ws = store
        .register_workspace(ws_dir.path().to_str().unwrap())
        .unwrap();
    let (_, _, blob_ids) = seed_finished_run_with_blobs(
        &mut store,
        &blobs,
        &ws.id,
        &ws.root_path,
        "run-t",
        "tamper test",
        "tamper",
    );
    let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let original = PathBuf::from(&created.directory);

    let clone_case = || {
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("bk");
        copy_dir_recursive(&original, &copy);
        (dir, copy)
    };

    // 1. 缺 manifest.json
    {
        let (_d, copy) = clone_case();
        std::fs::remove_file(copy.join(MANIFEST_FILE)).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains(MANIFEST_FILE));
    }

    // 2. 不支持的 formatVersion
    {
        let (_d, copy) = clone_case();
        let mut m: BackupManifest =
            serde_json::from_slice(&std::fs::read(copy.join(MANIFEST_FILE)).unwrap()).unwrap();
        m.format_version = 2;
        std::fs::write(copy.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("v2"));
    }

    // 3. 高版本 schema（降级拒绝）
    {
        let (_d, copy) = clone_case();
        let newer = SCHEMA_VERSION + 1;
        {
            let conn = Connection::open(copy.join("core.db")).unwrap();
            conn.pragma_update(None, "user_version", newer).unwrap();
        }
        let mut m: BackupManifest =
            serde_json::from_slice(&std::fs::read(copy.join(MANIFEST_FILE)).unwrap()).unwrap();
        m.schema_version = newer;
        m.core_db.bytes = std::fs::metadata(copy.join("core.db")).unwrap().len();
        m.core_db.sha256 = sha256(&copy.join("core.db"));
        std::fs::write(copy.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("降级"));
    }

    // 4. 篡改 core.db（翻转 1 字节）
    {
        let (_d, copy) = clone_case();
        let db_path = copy.join("core.db");
        let mut bytes = std::fs::read(&db_path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        std::fs::write(&db_path, bytes).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("校验和"));
    }

    // 5. 篡改任意 Blob
    {
        let (_d, copy) = clone_case();
        let target_id = &blob_ids[0];
        let blob_path = copy.join("blobs").join(&target_id[..2]).join(target_id);
        std::fs::write(&blob_path, b"tampered-blob").unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains(target_id));
    }

    // 6. 缺失任意声明 Blob
    {
        let (_d, copy) = clone_case();
        let target_id = &blob_ids[0];
        let blob_path = copy.join("blobs").join(&target_id[..2]).join(target_id);
        std::fs::remove_file(&blob_path).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains(target_id));
    }

    // 7. 路径逃逸（manifest 内相对路径含 ..）
    {
        let (_d, copy) = clone_case();
        let mut m: BackupManifest =
            serde_json::from_slice(&std::fs::read(copy.join(MANIFEST_FILE)).unwrap()).unwrap();
        m.core_db.path = "../escape.db".into();
        std::fs::write(copy.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("穿越"));
    }

    // 8. 备份目录自身是符号链接
    {
        let d = tempfile::tempdir().unwrap();
        let link = d.path().join("backup-link");
        std::os::unix::fs::symlink(&original, &link).unwrap();
        let res = inspect_backup(&link, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("符号链接"));
    }

    // 9. 备份包内部文件为符号链接
    {
        let (d, copy) = clone_case();
        let external_db = d.path().join("external.db");
        std::fs::copy(copy.join("core.db"), &external_db).unwrap();
        std::fs::remove_file(copy.join("core.db")).unwrap();
        std::os::unix::fs::symlink(&external_db, copy.join("core.db")).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("符号链接"));
    }

    // 10. 备份清单遗漏核心库引用的 Blob
    {
        let (_d, copy) = clone_case();
        let mut m: BackupManifest =
            serde_json::from_slice(&std::fs::read(copy.join(MANIFEST_FILE)).unwrap()).unwrap();
        let dropped = m.blobs.pop().unwrap();
        std::fs::write(copy.join(MANIFEST_FILE), serde_json::to_vec(&m).unwrap()).unwrap();
        let res = inspect_backup(&copy, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains(&dropped.id));
    }

    // 11. 备份目录与应用数据区重叠
    {
        let inside = area.root().join("sneaky-backup");
        copy_dir_recursive(&original, &inside);
        let res = inspect_backup(&inside, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid);
        assert!(res.refusal.unwrap().contains("重叠"));
    }
}

#[test]
fn full_backup_restore_and_ledger_replay_close_all_revocation_and_erasure_resurrection_gaps() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_a_dir = tempfile::tempdir().unwrap();
    let ws_b_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();

    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let protected = ProtectedDirs::new(home.path(), area.root());
    let files = Arc::new(FileWatch::new(Arc::new(|_| {})));
    let cleanup = TraceCleanup::new(store.clone(), blobs.clone(), area.clone());
    let project_erasure =
        ProjectErasure::new(store.clone(), blobs.clone(), area.clone(), files.clone());
    let credentials = Arc::new(FakeCredentials::default());
    let sources = Arc::new(ModelSources::new(
        Box::new(|_| None),
        credentials.clone(),
        KEYCHAIN_SERVICE.into(),
    ));
    let model = ModelConfig::new(store.clone(), sources.clone());
    let ledger = Ledger::new(&area);

    // 1. 准备模型服务 #1、两个项目、三条 Run（清理 / 清除 / 存活校验 Blob 修复）、批准与两条保存规则。
    model.save(
        model_settings("PrimarySvc", "key-svc1"),
        Some(SYNTHETIC_SECRET.into()),
    );
    let svc1_id = store
        .lock()
        .unwrap()
        .model_settings()
        .unwrap()
        .unwrap()
        .service_id;

    let (ws_a, ws_b, ap1_id, rule1_id, rule2_id, surviving_blobs) = {
        let mut s = store.lock().unwrap();
        let ws_a = s
            .register_workspace(ws_a_dir.path().to_str().unwrap())
            .unwrap();
        let ws_b = s
            .register_workspace(ws_b_dir.path().to_str().unwrap())
            .unwrap();
        let (_, tc_clean, _) = seed_finished_run_with_blobs(
            &mut s,
            &blobs,
            &ws_a.id,
            &ws_a.root_path,
            "run-clean",
            "prompt-to-clean",
            "clean",
        );
        seed_finished_run_with_blobs(
            &mut s,
            &blobs,
            &ws_a.id,
            &ws_a.root_path,
            "run-erase",
            "prompt-to-erase",
            "erase",
        );
        let (_, tc_keep, surviving_blobs) = seed_finished_run_with_blobs(
            &mut s,
            &blobs,
            &ws_a.id,
            &ws_a.root_path,
            "run-keep",
            "prompt-surviving",
            "keep",
        );
        seed_finished_run_with_blobs(
            &mut s,
            &blobs,
            &ws_b.id,
            &ws_b.root_path,
            "run-proj-b",
            "prompt-proj-b",
            "projb",
        );

        let ap1 = s
            .request_approval(&NewApproval {
                run_id: "run-keep",
                tool_call_id: &tc_keep,
                resources: &[Resource {
                    requested: "/outside/one".into(),
                    resolved: "/outside/one".into(),
                    action: AccessAction::Read,
                    identity: "vol:1".into(),
                }],
                purpose: "read outside one",
                expires_at: i64::MAX,
            })
            .unwrap();
        s.decide_approval(&ap1, &ApprovalDecision::Approve { save_as_rule: true })
            .unwrap();
        let ap2 = s
            .request_approval(&NewApproval {
                run_id: "run-clean",
                tool_call_id: &tc_clean,
                resources: &[Resource {
                    requested: "/outside/two".into(),
                    resolved: "/outside/two".into(),
                    action: AccessAction::Write,
                    identity: "vol:2".into(),
                }],
                purpose: "write outside two",
                expires_at: i64::MAX,
            })
            .unwrap();
        s.decide_approval(&ap2, &ApprovalDecision::Approve { save_as_rule: true })
            .unwrap();
        let (_, rules) = s.listed_workspace_rules(&ws_a.id).unwrap();
        assert_eq!(rules.len(), 2);
        (ws_a, ws_b, ap1, rules[0].id, rules[1].id, surviving_blobs)
    };

    // 写入 Provider 私有目录文件，验证恢复时会被移旁保留。
    let prov_file = area
        .provider_dir("pi-sdk", &ws_a.id)
        .unwrap()
        .join("state.json");
    std::fs::write(&prov_file, b"provider-state-before-restore").unwrap();

    // 1.5 设置应用级并发执行上限为 4（验证完整备份／恢复 round-trip 保真，#36 O5）。
    store.lock().unwrap().set_max_concurrent_runs(4).unwrap();

    // 2. 创建完整备份 #1。
    let backup1 = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let backup1_dir = PathBuf::from(&backup1.directory);
    // 备份后把当前运行中的库改回 1，验证恢复后回到备份中的 4。
    store.lock().unwrap().set_max_concurrent_runs(1).unwrap();

    // 3. 备份之后执行全部 6 类清除与撤权操作（每一项都写账本）。
    cleanup
        .clean(
            &ws_a.id,
            &RunSelection::Runs {
                run_ids: vec!["run-clean".into()],
            },
            &Default::default(),
        )
        .unwrap();
    cleanup
        .erase(
            &ws_a.id,
            &RunSelection::Runs {
                run_ids: vec!["run-erase".into()],
            },
            &Default::default(),
        )
        .unwrap();
    let proj_erased = project_erasure
        .erase_project(&ws_b.project_id, &Default::default())
        .unwrap();
    assert!(matches!(
        proj_erased,
        durio_protocol::app::EraseProjectOutcome::Erased { .. }
    ));
    {
        let mut s = store.lock().unwrap();
        s.revoke_approval_with(&ap1_id, |at| {
            ledger.append(&Entry::ApprovalRevocation {
                at,
                approval_id: ap1_id.clone(),
            })
        })
        .unwrap();
        s.remove_workspace_rule_with(rule1_id, |workspace_id, at| {
            ledger.append(&Entry::WorkspaceRuleRemoval {
                at,
                rule_id: rule1_id,
                workspace_id: workspace_id.to_owned(),
            })
        })
        .unwrap();
        s.change_model_service_with(ModelServiceChange::Revoke, |service_id, _, at| {
            ledger.append(&Entry::ModelServiceRevocation {
                at,
                service_id,
                action: ModelServiceLedgerAction::Revoke,
            })
        })
        .unwrap()
        .unwrap();
    }

    // 模拟本机 Blob 磁盘缺失一份、损坏一份（均被存活的 run-keep 引用）并删除钥匙串项。
    let [blob_keep, blob_missing, blob_corrupt] = &surviving_blobs[..] else {
        panic!("expected 3 blobs");
    };
    let expected_missing_bytes = blobs.get_verified(blob_missing).unwrap();
    let expected_corrupt_bytes = blobs.get_verified(blob_corrupt).unwrap();
    std::fs::remove_file(blobs.path_for_test(blob_missing)).unwrap();
    std::fs::write(blobs.path_for_test(blob_corrupt), b"corrupted-local-blob").unwrap();
    credentials.set(
        KEYCHAIN_SERVICE,
        "key-svc1",
        Err(CredentialFailure::Missing),
    );

    // 4. 关闭当前 CoreStore 文件句柄并从 backup1 恢复。
    store.lock().unwrap().close_for_replacement().unwrap();
    let restored =
        restore_backup(&area, &blobs, &backup1_dir, SCHEMA_VERSION, &sources, false).unwrap();
    let FullBackupRestoreOutcome::Restored {
        replaced,
        restored_blobs,
        kept_blobs,
        credentials: reported_creds,
        ..
    } = restored
    else {
        panic!("expected restored outcome, got: {restored:?}");
    };
    assert!(
        restored_blobs >= 2,
        "missing + corrupt blobs repaired: {restored_blobs}"
    );
    assert!(kept_blobs >= 1, "intact blob kept untouched: {kept_blobs}");
    assert!(!blobs.get_verified(blob_keep).unwrap().is_empty());
    assert_eq!(
        blobs.get_verified(blob_missing).unwrap(),
        expected_missing_bytes
    );
    assert_eq!(
        blobs.get_verified(blob_corrupt).unwrap(),
        expected_corrupt_bytes
    );
    assert_eq!(reported_creds.len(), 1);
    assert_eq!(reported_creds[0].problem, Some(CredentialProblem::Missing));

    // 核对旧核心库与 providers.noindex/ 被移旁保留在 replaced/core-<ms>/（绝不删除）。
    let replaced_path = PathBuf::from(&replaced);
    assert!(parse_replaced_dir(&replaced_path).is_some());
    assert!(replaced_path.join("core.db").is_file());
    assert_eq!(
        std::fs::read(
            replaced_path
                .join("providers.noindex/pi-sdk")
                .join(&ws_a.id)
                .join("state.json")
        )
        .unwrap(),
        b"provider-state-before-restore"
    );
    assert!(
        !area.providers_dir().exists(),
        "providers.noindex was sidelined"
    );
    let host_log = std::fs::read_to_string(area.logs().host.path()).unwrap();
    assert!(
        host_log.contains("\"event\":\"full-backup-restore\""),
        "{host_log}"
    );
    // 核对应用级 execution_settings.max_concurrent_runs 随完整备份准确还原为 4（#36 O5）。
    {
        let (reopened, _) = CoreStore::open(area.clone()).unwrap();
        assert_eq!(
            reopened.execution_settings().unwrap().max_concurrent_runs,
            4,
            "full backup restore must preserve execution_settings.max_concurrent_runs"
        );
    }

    // 5. 模拟重启：打开恢复出的 core.db → 执行账本重放与停用剩余规则。
    let (mut reopened, _) = CoreStore::open(area.clone()).unwrap();
    // 票 151 ↔ 票 153 接缝：重放前备份恢复出的旧核心库仍含已清理／已清除实体及 FTS5 索引词项。
    let proj_b_name = reopened
        .list_projects(true)
        .unwrap()
        .into_iter()
        .find(|p| p.project.id == ws_b.project_id)
        .expect("project B present in backup before replay")
        .project
        .name;
    let search_terms = |term: &str| {
        search_history_at(
            &area.core_db(),
            &HistorySearchQuery {
                query: term.into(),
                ..Default::default()
            },
        )
        .unwrap()
        .hits
    };
    let search_proj_b_title = || {
        search_history_at(
            &area.core_db(),
            &HistorySearchQuery {
                query: proj_b_name.clone(),
                project_id: Some(ws_b.project_id.clone()),
                entity_kinds: Some(vec![HistoryEntityKind::ProjectTitle]),
                limit: None,
            },
        )
        .unwrap()
        .hits
    };
    for term in [
        "prompt-to-clean",
        "reply-clean",
        "prompt-to-erase",
        "reply-erase",
        "prompt-proj-b",
        "reply-projb",
    ] {
        assert!(
            !search_terms(term).is_empty(),
            "expected restored backup to contain FTS5 hit for {term:?} before ledger replay"
        );
    }
    assert!(
        !search_proj_b_title().is_empty(),
        "expected restored backup to contain ProjectTitle FTS5 hit before ledger replay"
    );

    let replayed = replay_ledger_after_restore(&area, &mut reopened, &blobs).unwrap();
    assert_eq!(replayed, Some(6), "all 6 ledger entries must replay");
    disable_rules_after_restore(&area, &mut reopened).unwrap();

    // 零复活断言：
    // (a) ContentCleanup
    let cleaned_run = reopened.run_detail("run-clean").unwrap().unwrap();
    assert_eq!(cleaned_run.run.input, "");
    // (b) Trace Erasure
    assert_eq!(reopened.run_detail("run-erase").unwrap(), None);
    // (c) Project Erasure
    assert!(
        reopened
            .list_projects(true)
            .unwrap()
            .iter()
            .all(|p| p.project.id != ws_b.project_id),
        "erased project must not resurrect"
    );
    // (a–c FTS5 同步断言，票 151 ↔ 票 153)：重放 ContentCleanup／Erasure／ProjectErasure 后，
    // 独立只读 WAL 检索对全部已清理／已清除 Run 及已清除项目返回 0 命中，存活 Run 保持可检索且索引零漂移。
    for term in [
        "prompt-to-clean",
        "reply-clean",
        "prompt-to-erase",
        "reply-erase",
        "prompt-proj-b",
        "reply-projb",
    ] {
        assert!(
            search_terms(term).is_empty(),
            "FTS5 must return 0 hits for cleaned/erased term {term:?} after full backup restore + replay"
        );
    }
    assert!(
        search_proj_b_title().is_empty(),
        "FTS5 must return 0 hits for erased project title after full backup restore + replay"
    );
    for surviving in ["prompt-surviving", "reply-keep"] {
        assert!(
            !search_terms(surviving).is_empty(),
            "FTS5 must preserve surviving run term {surviving:?} after ledger replay"
        );
    }
    reopened.verify_fts_integrity_for_test().unwrap();
    // (d) ApprovalRevocation
    assert!(matches!(
        reopened.approval(&ap1_id).unwrap().unwrap().state,
        ApprovalState::Revoked { .. }
    ));
    // (e) WorkspaceRuleRemoval + remaining rule disabled
    let (_, listed_rules) = reopened.listed_workspace_rules(&ws_a.id).unwrap();
    assert_eq!(
        listed_rules.len(),
        1,
        "removed rule must not resurrect: {listed_rules:?}"
    );
    assert_eq!(listed_rules[0].id, rule2_id);
    assert_eq!(
        listed_rules[0].disabled,
        Some(RuleDisabled::SnapshotRestore)
    );
    // (f) ModelServiceRevocation (Revoke)
    assert_eq!(
        reopened.model_service_state(svc1_id).unwrap(),
        ModelServiceState::Revoked
    );
    // 重复重放幂等返回 0
    assert_eq!(
        crate::ledger::replay(&ledger, &mut reopened, &blobs).unwrap(),
        0
    );

    // 缺失钥匙串凭证在 ModelConfig::view() 如实报 CredentialProblem::Missing
    let reopened_arc = Arc::new(Mutex::new(reopened));
    let reopened_model = ModelConfig::new(reopened_arc.clone(), sources.clone());
    assert_eq!(
        reopened_model.view().unwrap().credential,
        CredentialState::Problem {
            problem: CredentialProblem::Missing
        }
    );

    // 6. 可逆保护（changed_at >= at）：撤权 → 重新启用 → 新备份 → 恢复，绝不误撤有效服务！
    {
        let mut s = reopened_arc.lock().unwrap();
        let enabled = s
            .change_model_service(ModelServiceChange::Enable)
            .unwrap()
            .unwrap();
        assert_eq!(enabled.state, ModelServiceState::Enabled);
    }
    let backup2 = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    reopened_arc
        .lock()
        .unwrap()
        .close_for_replacement()
        .unwrap();
    let restored2 = restore_backup(
        &area,
        &blobs,
        Path::new(&backup2.directory),
        SCHEMA_VERSION,
        &sources,
        false,
    )
    .unwrap();
    assert!(matches!(
        restored2,
        FullBackupRestoreOutcome::Restored { .. }
    ));
    let (mut reopened2, _) = CoreStore::open(area.clone()).unwrap();
    let replayed2 = replay_ledger_after_restore(&area, &mut reopened2, &blobs).unwrap();
    assert_eq!(
        replayed2,
        Some(0),
        "re-enabled service in newer backup must NOT be false-revoked"
    );
    assert_eq!(
        reopened2.model_service_state(svc1_id).unwrap(),
        ModelServiceState::Enabled
    );

    // 7. 不可逆 Delete：删除服务后写账本，恢复 backup2 仍保持 Deleted。
    reopened2
        .change_model_service_with(ModelServiceChange::Delete, |service_id, _, at| {
            ledger.append(&Entry::ModelServiceRevocation {
                at,
                service_id,
                action: ModelServiceLedgerAction::Delete,
            })
        })
        .unwrap()
        .unwrap();
    reopened2.close_for_replacement().unwrap();
    let restored3 = restore_backup(
        &area,
        &blobs,
        Path::new(&backup2.directory),
        SCHEMA_VERSION,
        &sources,
        false,
    )
    .unwrap();
    assert!(matches!(
        restored3,
        FullBackupRestoreOutcome::Restored { .. }
    ));
    let (mut reopened3, _) = CoreStore::open(area.clone()).unwrap();
    let replayed3 = replay_ledger_after_restore(&area, &mut reopened3, &blobs).unwrap();
    assert_eq!(replayed3, Some(1));
    assert_eq!(
        reopened3.model_service_state(svc1_id).unwrap(),
        ModelServiceState::Deleted
    );
}

#[test]
fn revocation_ledger_write_failure_rolls_back_all_three_revocation_transactions() {
    let data = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let mut store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area);

    store
        .save_model_settings(&model_settings("Svc", "cred-k"))
        .unwrap();
    let svc_id = store.model_settings().unwrap().unwrap().service_id;
    let ws = store
        .register_workspace(ws_dir.path().to_str().unwrap())
        .unwrap();
    let (_, tc_id, _) = seed_finished_run_with_blobs(
        &mut store,
        &blobs,
        &ws.id,
        &ws.root_path,
        "run-rb",
        "rollback test",
        "rb",
    );
    let ap_id = store
        .request_approval(&NewApproval {
            run_id: "run-rb",
            tool_call_id: &tc_id,
            resources: &[Resource {
                requested: "/outside/rb".into(),
                resolved: "/outside/rb".into(),
                action: AccessAction::Read,
                identity: "vol:rb".into(),
            }],
            purpose: "rollback",
            expires_at: i64::MAX,
        })
        .unwrap();
    store
        .decide_approval(&ap_id, &ApprovalDecision::Approve { save_as_rule: true })
        .unwrap();
    let (v_before, rules_before) = store.listed_workspace_rules(&ws.id).unwrap();
    let rule_id = rules_before[0].id;

    assert!(
        store
            .revoke_approval_with(&ap_id, |_| Err("ledger write failed".into()))
            .is_err()
    );
    assert!(matches!(
        store.approval(&ap_id).unwrap().unwrap().state,
        ApprovalState::Approved { .. }
    ));

    assert!(
        store
            .remove_workspace_rule_with(rule_id, |_, _| Err("ledger write failed".into()))
            .is_err()
    );
    let (v_after, rules_after) = store.listed_workspace_rules(&ws.id).unwrap();
    assert_eq!((v_after, rules_after.len()), (v_before, 1));

    assert!(
        store
            .change_model_service_with(ModelServiceChange::Revoke, |_, _, _| {
                Err("ledger write failed".into())
            })
            .is_err()
    );
    assert_eq!(
        store.model_service_state(svc_id).unwrap(),
        ModelServiceState::Enabled
    );
}

#[test]
fn global_q6_all_execution_blockers_aggregates_across_all_projects_and_kinds() {
    let data = tempfile::tempdir().unwrap();
    let ws1_dir = tempfile::tempdir().unwrap();
    let ws2_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let mut store = CoreStore::open(area).unwrap().0;

    let ws1 = store
        .register_workspace(ws1_dir.path().to_str().unwrap())
        .unwrap();
    let ws2 = store
        .register_workspace(ws2_dir.path().to_str().unwrap())
        .unwrap();
    assert!(store.all_execution_blockers().unwrap().is_empty());

    // 项目 1：运行中的 Run
    store
        .accept_run(NewRun {
            run_id: "r-active",
            workspace_id: &ws1.id,
            input: "project one active run",
            binding: &test_binding("OpenDesign"),
        })
        .unwrap();
    // 项目 2：在途 Git 操作 + 进行中的终端
    let grant = durio_protocol::supervisor::ExecutionGrant {
        read_write: vec![ws2.root_path.clone()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    store
        .begin_git_panel(
            &durio_protocol::git_panel::GitPanelRecord {
                id: "git-op-all".into(),
                workspace_id: ws2.id.clone(),
                action: durio_protocol::git_panel::GitPanelAction::Commit {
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
    store
        .begin_terminal(
            &crate::store::NewSession {
                id: "term-sess-1",
                workspace_id: &ws2.id,
                command: "sleep 60",
                pty: false,
                service_port: None,
            },
            &crate::store::NewInstance {
                id: "term-inst-1",
                session_id: "term-sess-1",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();

    let blockers = store.all_execution_blockers().unwrap();
    let kinds: Vec<ExecutionBlockerKind> = blockers.iter().map(|b| b.kind).collect();
    assert_eq!(blockers.len(), 3, "{blockers:?}");
    assert!(kinds.contains(&ExecutionBlockerKind::Run), "{kinds:?}");
    assert!(kinds.contains(&ExecutionBlockerKind::Terminal), "{kinds:?}");
    assert!(
        kinds.contains(&ExecutionBlockerKind::GitOperation),
        "{kinds:?}"
    );
}

async fn start_test_host(data: &Path, credentials: Arc<FakeCredentials>) -> Launched {
    let area = Arc::new(AppDataArea::reacquire(data).unwrap());
    let sources = ModelSources::new(Box::new(|_| None), credentials, KEYCHAIN_SERVICE.into());
    Host::start(
        area,
        GatewayLaunch::development,
        SupervisorLaunch::development(data.join("cache/exec")),
        sources,
        Box::new(|_| {}),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn live_host_restore_refuses_active_execution_with_zero_mutation_and_succeeds_when_idle() {
    let data = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let credentials = Arc::new(FakeCredentials::default());

    let Launched::Ready(host) = start_test_host(data.path(), credentials.clone()).await else {
        panic!("fresh host must start");
    };
    host.model.save(
        model_settings("LiveSvc", "live-key"),
        Some(SYNTHETIC_SECRET.into()),
    );
    let (ws, ap_id, rule_id) = {
        let mut s = host.workbench.store().lock().unwrap();
        let ws = s
            .register_workspace(ws_dir.path().to_str().unwrap())
            .unwrap();
        let (_, tc_id, _) = seed_finished_run_with_blobs(
            &mut s,
            &host.backup_parts().1,
            &ws.id,
            &ws.root_path,
            "run-live-seed",
            "live seed run",
            "liveseed",
        );
        let ap_id = s
            .request_approval(&NewApproval {
                run_id: "run-live-seed",
                tool_call_id: &tc_id,
                resources: &[Resource {
                    requested: "/outside/live".into(),
                    resolved: "/outside/live".into(),
                    action: AccessAction::Read,
                    identity: "vol:live".into(),
                }],
                purpose: "live approval",
                expires_at: i64::MAX,
            })
            .unwrap();
        s.decide_approval(&ap_id, &ApprovalDecision::Approve { save_as_rule: true })
            .unwrap();
        let (_, rules) = s.listed_workspace_rules(&ws.id).unwrap();
        (ws, ap_id, rules[0].id)
    };

    let created = host
        .create_full_backup(out_dir.path(), "0.1.0")
        .await
        .unwrap();
    let backup_dir = PathBuf::from(&created.directory);
    let inspected = host.inspect_full_backup(&backup_dir).await.unwrap();
    assert!(inspected.valid, "{inspected:?}");

    // 1. 宿主侧 create_full_backup 与 restore_from_full_backup 共用序列化互斥锁，并发请求必须以忙碌拒绝。
    {
        let _held = host.lock_full_backup_op_for_test();
        let create_busy = host
            .create_full_backup(out_dir.path(), "0.1.0")
            .await
            .unwrap_err();
        assert!(create_busy.contains("正在进行"), "{create_busy}");
        let restore_busy = host.restore_from_full_backup(&backup_dir).await.unwrap();
        assert!(
            matches!(
                restore_busy,
                FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::Busy { .. }
                }
            ),
            "expected Busy refusal while full_backup_op is held, got: {restore_busy:?}"
        );
    }

    // 2. 退出确认流程进行中（QuitPhase::Review）时，创建备份与恢复均被拒绝，取消退出后恢复可用。
    {
        let quit_view = host.request_quit().unwrap();
        let quit_id = quit_view.id.expect("quit request should carry an id");
        let create_during_quit = host
            .create_full_backup(out_dir.path(), "0.1.0")
            .await
            .unwrap_err();
        assert!(create_during_quit.contains("退出"), "{create_during_quit}");
        let restore_during_quit = host.restore_from_full_backup(&backup_dir).await.unwrap();
        assert!(
            matches!(
                restore_during_quit,
                FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::Busy { .. }
                }
            ),
            "expected Busy refusal during QuitPhase::Review, got: {restore_during_quit:?}"
        );
        host.cancel_quit(&quit_id).unwrap();
    }

    // 制造全局 Q6 活跃阻塞项（在途 Git 操作，不受 Gateway 降级重试影响）-> 实时恢复必须拒绝且核心库零改动。
    let grant = durio_protocol::supervisor::ExecutionGrant {
        read_write: vec![ws.root_path.clone()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    host.workbench
        .store()
        .lock()
        .unwrap()
        .begin_git_panel(
            &durio_protocol::git_panel::GitPanelRecord {
                id: "git-live-blocker".into(),
                workspace_id: ws.id.clone(),
                action: durio_protocol::git_panel::GitPanelAction::Commit {
                    message: "blocking live restore".into(),
                },
                before: None,
                started_at: 100,
                result: None,
            },
            Some(&grant),
            &[],
        )
        .unwrap();
    let before_refused = sha256(&data.path().join("core.db"));
    let refused = host.restore_from_full_backup(&backup_dir).await.unwrap();
    assert!(
        matches!(
            refused,
            FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::ActiveExecutions { ref blockers }
            } if blockers.len() == 1 && blockers[0].kind == ExecutionBlockerKind::GitOperation
        ),
        "expected Q6 refusal, got: {refused:?}"
    );
    assert_eq!(sha256(&data.path().join("core.db")), before_refused);
    assert!(
        !data.path().join("replaced").exists(),
        "zero mutation on Q6 refusal"
    );

    // 结束阻塞操作，并通过 Host::change_model_service 撤权（写入账本）后再恢复完整备份。
    let empty_result = host
        .backup_parts()
        .1
        .put(b"{}", "application/json")
        .unwrap();
    host.workbench
        .store()
        .lock()
        .unwrap()
        .finish_git_panel("git-live-blocker", &empty_result, 200)
        .unwrap();
    // 经真实 RunManager／Host 入口执行全部三类撤权（均写入 ledger/erasures.jsonl），再恢复备份。
    host.runs.revoke_approval(&ap_id).unwrap();
    host.runs.remove_workspace_rule(rule_id).unwrap();
    Host::change_model_service(&host.runs, &host.model, ModelServiceChange::Revoke).unwrap();

    // 捕获恢复前的受理票据：恢复封锁受理后，旧票据提交、新受理与迟到退出请求均不得突破防线。
    let pre_restore_admission = host.lifecycle.enter().unwrap();

    let outcome = host.restore_from_full_backup(&backup_dir).await.unwrap();
    let FullBackupRestoreOutcome::Restored { replaced, .. } = outcome else {
        panic!("expected live restore to succeed when idle, got: {outcome:?}");
    };
    assert!(
        pre_restore_admission.commit(|| Ok(())).is_err(),
        "pre-restore admission must fail once restore seals lifecycle"
    );
    assert!(
        host.lifecycle.enter().is_err(),
        "new admissions must be rejected once restore seals lifecycle"
    );
    let late_quit = host.lifecycle.request(Vec::new());
    assert!(
        late_quit.id.is_none(),
        "late quit request must not open a cancelable Review flow after restore seal: {late_quit:?}"
    );
    assert!(
        host.create_full_backup(out_dir.path(), "0.1.0")
            .await
            .is_err(),
        "create_full_backup must be refused after restore seals/shuts down host"
    );
    assert!(Path::new(&replaced).join("core.db").is_file());
    assert!(Path::new(&replaced).join("providers.noindex").exists());
    drop(host);

    // 重启宿主：自动重放全部 3 条撤权账本，批准、规则与模型服务均保持撤权／删除，零复活。
    let Launched::Ready(restarted) = start_test_host(data.path(), credentials).await else {
        panic!("restored host must start");
    };
    assert_eq!(restarted.startup.ledger_replay, Some(3));
    let detail = restarted.runs.run_detail("run-live-seed").unwrap().unwrap();
    assert!(
        matches!(detail.approvals[0].state, ApprovalState::Revoked { .. }),
        "approval revoked via RunManager must not resurrect: {:?}",
        detail.approvals
    );
    assert!(
        restarted
            .runs
            .workspace_rules(&ws.id)
            .unwrap()
            .rules
            .is_empty(),
        "rule removed via RunManager must not resurrect"
    );
    assert_eq!(
        restarted.model.view().unwrap().saved.unwrap().state,
        ModelServiceState::Revoked
    );
    restarted.shutdown().await;
}

#[tokio::test]
async fn blocked_startup_inspects_and_restores_full_backup_with_corrupt_suffix_when_damaged() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let credentials = Arc::new(FakeCredentials::default());

    let backup_dir = {
        let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
        let mut store = CoreStore::open(area.clone()).unwrap().0;
        let blobs = BlobStore::new(area.clone());
        let protected = ProtectedDirs::new(home.path(), area.root());
        let ws = store
            .register_workspace(ws_dir.path().to_str().unwrap())
            .unwrap();
        seed_finished_run_with_blobs(
            &mut store,
            &blobs,
            &ws.id,
            &ws.root_path,
            "run-blocked",
            "recover me",
            "blk",
        );
        let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
        drop(store);
        area.exit_cleanly().unwrap();
        PathBuf::from(created.directory)
    };

    // 人为破坏 core.db 并标为异常退出，使启动进入 BlockedStartup（Damaged）。
    std::fs::write(data.path().join("exit.marker"), "99999").unwrap();
    std::fs::write(data.path().join("core.db"), b"NOT A VALID SQLITE DATABASE").unwrap();

    let Launched::Blocked(blocked) = start_test_host(data.path(), credentials.clone()).await else {
        panic!("damaged store must block startup");
    };
    let inspected = blocked.inspect_full_backup(&backup_dir).await.unwrap();
    assert!(inspected.valid, "{inspected:?}");

    // BlockedStartup 上 snapshot restore 与 full-backup restore 共用序列化互斥锁，并发调用必须拒绝。
    {
        let _held = blocked.lock_restore_for_test();
        let busy_full = blocked.restore_from_full_backup(&backup_dir).await.unwrap();
        assert!(
            matches!(
                busy_full,
                FullBackupRestoreOutcome::Refused {
                    reason: FullBackupRestoreRefusal::Busy { .. }
                }
            ),
            "expected Busy refusal while BlockedStartup restore_lock is held: {busy_full:?}"
        );
        let busy_snap = blocked.restore_snapshot("core-v53.db").unwrap_err();
        assert!(busy_snap.contains("正在进行"), "{busy_snap}");
    }

    let outcome = blocked.restore_from_full_backup(&backup_dir).await.unwrap();
    let FullBackupRestoreOutcome::Restored { replaced, .. } = outcome else {
        panic!("blocked startup restore must succeed: {outcome:?}");
    };
    assert!(
        replaced.ends_with("-corrupt"),
        "damaged store must be sidelined with -corrupt suffix: {replaced}"
    );
    assert!(parse_replaced_dir(Path::new(&replaced)).is_some());
    blocked.shutdown();
    drop(blocked);

    // 重启后恢复到备份状态。
    let Launched::Ready(restarted) = start_test_host(data.path(), credentials).await else {
        panic!("host must start after restoring full backup");
    };
    assert!(
        restarted.runs.run_detail("run-blocked").unwrap().is_some(),
        "restored run is readable"
    );
    restarted.shutdown().await;
}

#[test]
fn inspect_backup_rejects_wal_mode_core_db_and_stray_sqlite_sidecars() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let _store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());
    let sources = ModelSources::new(
        Box::new(|_| None),
        Arc::new(FakeCredentials::default()),
        KEYCHAIN_SERVICE.into(),
    );

    let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let base_dir = PathBuf::from(&created.directory);

    // 1. 任意未受清单保护的 SQLite 附属文件（-wal / -shm / -journal）均须被拒绝。
    for suffix in ["-wal", "-shm", "-journal"] {
        let dir = out_dir.path().join(format!("sidecar{suffix}"));
        copy_dir_recursive(&base_dir, &dir);
        std::fs::write(dir.join(format!("core.db{suffix}")), b"stray sidecar").unwrap();
        let res = inspect_backup(&dir, &area, SCHEMA_VERSION, &sources).unwrap();
        assert!(!res.valid, "sidecar {suffix} must be refused");
        assert!(
            res.refusal
                .as_deref()
                .unwrap_or("")
                .contains("未受清单保护的 SQLite 附属文件"),
            "unexpected refusal for {suffix}: {:?}",
            res.refusal
        );
    }

    // 2. 即使重新计算了 manifest 中的 SHA-256 且无附属文件，处于 WAL 模式（头字节 18/19 == 2）的 core.db 也必须被拒绝。
    let wal_dir = out_dir.path().join("wal-mode-core-db");
    copy_dir_recursive(&base_dir, &wal_dir);
    let wal_db = wal_dir.join("core.db");
    {
        let conn = Connection::open(&wal_db).unwrap();
        let mode: String = conn
            .pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_ascii_lowercase(), "wal");
    }
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(wal_dir.join(format!("core.db{suffix}")));
    }
    let (new_bytes, new_sha) = super::hash_file(&wal_db).unwrap();
    let manifest_path = wal_dir.join(MANIFEST_FILE);
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
    manifest["coreDb"]["bytes"] = serde_json::json!(new_bytes);
    manifest["coreDb"]["sha256"] = serde_json::json!(new_sha);
    std::fs::write(
        &manifest_path,
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let res = inspect_backup(&wal_dir, &area, SCHEMA_VERSION, &sources).unwrap();
    assert!(!res.valid, "WAL-mode core.db must be refused");
    assert!(
        res.refusal
            .as_deref()
            .unwrap_or("")
            .contains("WAL 日志模式"),
        "unexpected WAL refusal: {:?}",
        res.refusal
    );
}

#[test]
fn lifecycle_seal_if_idle_enforces_atomic_admission_closure_and_cannot_be_reopened() {
    let lifecycle = Arc::new(crate::lifecycle::Lifecycle::default());

    // 1. 回调返回 Err（模拟 Q6 阻塞项）时不得封锁受理，后续 enter() 仍成功。
    let blocked = lifecycle.seal_if_idle(|| Err::<(), &str>("active blocker"));
    assert_eq!(blocked, Ok(Err("active blocker")));
    assert!(lifecycle.is_idle_accepting());
    assert!(lifecycle.enter().is_ok());

    // 2. 处于 QuitPhase::Review 时拒绝封锁，取消退出后恢复可封锁。
    let review = lifecycle.request(Vec::new());
    let review_id = review.id.clone().expect("review should allocate quit id");
    assert!(!lifecycle.is_idle_accepting());
    assert!(lifecycle.seal_if_idle(|| Ok::<(), ()>(())).is_err());
    lifecycle.cancel(&review_id).unwrap();
    assert!(lifecycle.is_idle_accepting());

    // 3. 预捕获的 Admission 在 seal_if_idle 成功后立刻失效，新 enter()/decide() 均被拒，
    //    且后续 request()/cancel() 绝不能重新打开受理。
    let pre_seal = lifecycle.enter().unwrap();
    assert_eq!(lifecycle.seal_if_idle(|| Ok::<(), ()>(())), Ok(Ok(())));
    assert!(!lifecycle.is_idle_accepting());
    assert!(pre_seal.commit(|| Ok(())).is_err());
    assert!(lifecycle.enter().is_err());
    assert!(lifecycle.decide(|| ()).is_err());
    let late = lifecycle.request(Vec::new());
    assert!(late.id.is_none());
    assert!(lifecycle.cancel(&review_id).is_err());
    assert!(lifecycle.enter().is_err());
}

/// 票 171（P0-2）：完整备份的多卷预检必须独立核验外部备份目标父目录所在卷；
/// 即使应用数据区卷空间充裕，外部备份卷低于 256 MiB 阈值时也必须直接拒绝、激活全局门禁、
/// 不留 `.partial` 或备份目录，且用户重新检测解封后绝不自动重放备份。
#[test]
fn full_backup_preflight_checks_external_backup_volume_separately_and_blocks_without_creating_partial_dir()
 {
    use std::sync::atomic::{AtomicU64, Ordering};

    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let real_out = out_dir.path().canonicalize().unwrap();
    let area = Arc::new(AppDataArea::reacquire(data.path()).unwrap());
    let _store = CoreStore::open(area.clone()).unwrap().0;
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());

    let ext_free = Arc::new(AtomicU64::new(16 * 1024 * 1024));
    let ext_free_probe = ext_free.clone();
    let app_root = area.root().to_path_buf();
    let out_root = real_out.clone();
    let gate = Arc::new(crate::storage_gate::StorageFullGate::with_probe(
        area.clone(),
        Arc::new(move |p: &Path| {
            if p.starts_with(&out_root) {
                Ok(durio_platform::VolumeSpace {
                    volume_id: "fs:external-backup".into(),
                    mount_point: "/Volumes/ExternalBackup".into(),
                    available_bytes: ext_free_probe.load(Ordering::SeqCst),
                    total_bytes: 100 * 1024 * 1024 * 1024,
                })
            } else {
                Ok(durio_platform::VolumeSpace {
                    volume_id: format!("fs:app:{}", app_root.display()),
                    mount_point: "/".into(),
                    available_bytes: 10 * 1024 * 1024 * 1024,
                    total_bytes: 100 * 1024 * 1024 * 1024,
                })
            }
        }),
        crate::storage_gate::STORAGE_LOW_FREE_BYTES,
    ));

    let err = super::create_backup_with_storage_gate(
        &area,
        &blobs,
        &protected,
        out_dir.path(),
        "0.1.0",
        gate.clone(),
    )
    .expect_err("low external backup volume must block full backup");
    assert!(err.contains("磁盘空间不足"), "{err}");

    let snap = gate.snapshot();
    let state = snap.state.expect("gate must be active");
    assert_eq!(
        state.source,
        durio_protocol::app::StorageFullSource::Preflight
    );
    assert_eq!(state.volumes.len(), 1);
    assert_eq!(
        state.volumes[0].role,
        durio_protocol::app::StorageVolumeRole::ExternalBackup
    );
    assert!(
        std::fs::read_dir(&real_out).unwrap().next().is_none(),
        "preflight refusal must not leave any partial or backup directory"
    );

    // 恢复外部卷空间后重新检测：门禁清除，但不自动重放先前失败的备份。
    ext_free.store(4 * 1024 * 1024 * 1024, Ordering::SeqCst);
    let cleared = gate.recheck();
    assert!(cleared.state.is_none());
    assert!(cleared.generation > snap.generation);
    assert!(
        std::fs::read_dir(&real_out).unwrap().next().is_none(),
        "recheck must never auto-replay a previously refused backup"
    );

    // #36 #8：sync_dir / 外部备份落盘遭遇 ENOSPC 经 map_backup_io_err 必须触发 StorageFullGate。
    let enospc = std::io::Error::from_raw_os_error(libc::ENOSPC);
    let msg = super::map_backup_io_err(Some(&gate), &real_out, enospc, "无法同步备份目录");
    assert!(msg.contains("无法同步备份目录"), "{msg}");
    let after_sync_err = gate
        .snapshot()
        .state
        .expect("ENOSPC on sync_dir must activate gate");
    assert_eq!(
        after_sync_err.source,
        durio_protocol::app::StorageFullSource::Enospc
    );
    assert_eq!(
        after_sync_err.volumes[0].role,
        durio_protocol::app::StorageVolumeRole::ExternalBackup
    );
}

#[test]
fn full_backup_excludes_jobs_dir_and_strips_detached_runtime_fields_without_wal_sidecars() {
    use durio_protocol::supervisor::ExecutionGrant;
    use durio_protocol::terminal::DetachStage;

    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let blobs = BlobStore::new(area.clone());
    let protected = ProtectedDirs::new(home.path(), area.root());
    let sources = ModelSources::unconfigured();

    let reg = store
        .register_workspace(ws.path().to_str().unwrap())
        .unwrap();
    let grant = ExecutionGrant {
        read_write: vec![reg.root_path.clone()],
        read_only: vec![],
        home: home.path().display().to_string(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    store
        .begin_terminal(
            &crate::store::NewSession {
                id: "s-det-bkp",
                workspace_id: &reg.id,
                command: "sleep 60",
                pty: false,
                service_port: None,
            },
            &crate::store::NewInstance {
                id: "i-det-bkp",
                session_id: "s-det-bkp",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    store
        .hand_over_instance(&crate::store::NewJob {
            id: "job-det-bkp",
            grant_id: "grant-det-bkp",
            instance_id: "i-det-bkp",
            source_run_id: None,
            workspace_id: &reg.id,
            command_json: r#"{"kind":"shell","script":"sleep 60"}"#,
            cwd: &reg.root_path,
            grant: &grant,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    assert!(
        store
            .stage_job_detach(
                "job-det-bkp",
                "i-det-bkp",
                "jobs/0123456789abcdef.sock",
                &"a".repeat(64),
                1,
                "boot-test-1",
            )
            .unwrap()
    );
    assert!(
        store
            .arm_job_detach("job-det-bkp", "i-det-bkp", 1, 55555, 88888)
            .unwrap()
    );
    assert!(
        store
            .prepare_job_token_rotation("job-det-bkp", "i-det-bkp", &"b".repeat(64), "tx-pending")
            .unwrap()
    );
    assert!(
        store
            .finalize_job_reattach_live(
                "job-det-bkp",
                "i-det-bkp",
                &"b".repeat(64),
                2,
                Some(55556),
                Some(88889),
                false,
            )
            .unwrap()
    );

    // 在 jobs/ 放置私有 token 与 live-registry.json，验证完整备份绝对排除 jobs/。
    let platform = durio_platform::current();
    area.prepare_jobs_dir(&platform).unwrap();
    let tok_file = area.jobs_dir().join("0123456789abcdef.token");
    crate::detached_jobs::write_private_atomic(&tok_file, b"SECRET_DETACH_TOKEN_CANARY").unwrap();

    let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
    let backup_dir = PathBuf::from(&created.directory);
    assert!(
        !backup_dir.join("jobs").exists(),
        "jobs/ directory must never enter full backup"
    );
    assert!(
        created.excluded.iter().any(|item| item.contains("jobs/")),
        "backup excluded manifest must document jobs/: {:?}",
        created.excluded
    );
    for (path, bytes) in all_file_bytes(&backup_dir) {
        assert!(
            !contains(&bytes, "SECRET_DETACH_TOKEN_CANARY"),
            "detached token leaked into {}",
            path.display()
        );
    }

    // 导出快照中的 background_job 运行期字段必须已被清空。
    let exported_conn = rusqlite::Connection::open_with_flags(
        backup_dir.join("core.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let exported_stage: (String, Option<String>, Option<i64>, Option<i64>) = exported_conn
        .query_row(
            "SELECT detach_stage, detached_socket, supervisor_pid, reattached_at FROM background_job WHERE id = 'job-det-bkp'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(exported_stage, ("none".into(), None, None, None));
    drop(exported_conn);

    // 额外构造一份仍带运行期脱离字段的外部备份（有效 manifest SHA-256），验证导入恢复后剥离且不生成 WAL 伴随文件。
    let dirty_backup = tempfile::tempdir().unwrap();
    std::fs::copy(
        backup_dir.join("core.db"),
        dirty_backup.path().join("core.db"),
    )
    .unwrap();
    {
        let rw = rusqlite::Connection::open(dirty_backup.path().join("core.db")).unwrap();
        rw.execute(
            "UPDATE background_job
             SET detach_stage = 'armed',
                 detached_socket = 'jobs/fedcba9876543210.sock',
                 reattach_token_sha256 = ?1,
                 pending_token_sha256 = ?2,
                 token_generation = 9,
                 pending_tx_id = 'tx-dirty',
                 supervisor_pid = 4242,
                 supervisor_started_micros = 7777,
                 boot_id = 'boot-old',
                 reattached_at = 123456
             WHERE id = 'job-det-bkp'",
            rusqlite::params!["c".repeat(64), "d".repeat(64)],
        )
        .unwrap();
    }
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup_dir.join("manifest.json")).unwrap()).unwrap();
    let dirty_db_path = dirty_backup.path().join("core.db");
    manifest["coreDb"]["sha256"] = serde_json::json!(sha256(&dirty_db_path));
    manifest["coreDb"]["bytes"] =
        serde_json::json!(std::fs::metadata(&dirty_db_path).unwrap().len());
    std::fs::write(
        dirty_backup.path().join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();

    drop(store);
    let prepared =
        super::prepare_restore(&area, &blobs, dirty_backup.path(), SCHEMA_VERSION, &sources)
            .unwrap()
            .unwrap_or_else(|e| panic!("prepare_restore failed: {e:?}"));
    // 绝不在 core.db.partial 旁产生 -wal / -shm / -journal 伴随文件！
    for suffix in ["-wal", "-shm", "-journal"] {
        let sidecar = PathBuf::from(format!("{}{suffix}", prepared.partial.display()));
        assert!(
            !sidecar.exists(),
            "prepare_restore must not leave SQLite sidecar {}",
            sidecar.display()
        );
    }
    let outcome = super::commit_prepared_restore(&area, prepared, false).unwrap();
    assert!(matches!(outcome, FullBackupRestoreOutcome::Restored { .. }));

    let (restored, _) = CoreStore::open(area.clone()).unwrap();
    let job = restored
        .background_job_record("job-det-bkp")
        .unwrap()
        .unwrap();
    assert_eq!(job.detach_stage, DetachStage::None);
    assert_eq!(job.detached_socket, None);
    assert_eq!(job.reattach_token_sha256, None);
    assert_eq!(job.pending_token_sha256, None);
    assert_eq!(job.token_generation, 0);
    assert_eq!(job.pending_tx_id, None);
    assert_eq!(job.supervisor_pid, None);
    assert_eq!(job.supervisor_started_micros, None);
    assert_eq!(job.boot_id, None);
    assert_eq!(job.reattached_at, None);
}

#[test]
fn snapshot_restore_rules_pending_hook_strips_detached_runtime_fields() {
    use durio_protocol::supervisor::ExecutionGrant;
    use durio_protocol::terminal::DetachStage;

    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (mut store, _) = CoreStore::open(area.clone()).unwrap();
    let reg = store
        .register_workspace(ws.path().to_str().unwrap())
        .unwrap();
    let grant = ExecutionGrant {
        read_write: vec![reg.root_path.clone()],
        read_only: vec![],
        home: home.path().display().to_string(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    };
    store
        .begin_terminal(
            &crate::store::NewSession {
                id: "s-snap",
                workspace_id: &reg.id,
                command: "sleep 60",
                pty: false,
                service_port: None,
            },
            &crate::store::NewInstance {
                id: "i-snap",
                session_id: "s-snap",
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    store
        .hand_over_instance(&crate::store::NewJob {
            id: "job-snap",
            grant_id: "grant-snap",
            instance_id: "i-snap",
            source_run_id: None,
            workspace_id: &reg.id,
            command_json: r#"{"kind":"shell","script":"sleep 60"}"#,
            cwd: &reg.root_path,
            grant: &grant,
            access: &[],
            write_scope_json: "{}",
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
    store
        .stage_job_detach(
            "job-snap",
            "i-snap",
            "jobs/1122334455667788.sock",
            &"e".repeat(64),
            1,
            "boot-snap",
        )
        .unwrap();
    store
        .arm_job_detach("job-snap", "i-snap", 1, 7777, 9999)
        .unwrap();
    drop(store);

    // 放一份带运行期脱离字段的迁移前快照，通过 snapshot_restore 恢复后经 disable_rules_after_restore 启动钩子清理。
    std::fs::create_dir_all(area.backups_dir()).unwrap();
    let snap_name = format!("core-v{SCHEMA_VERSION}-{}.db", uuid::Uuid::now_v7());
    std::fs::copy(area.core_db(), area.backups_dir().join(&snap_name)).unwrap();

    crate::snapshot_restore::restore(&area, &snap_name, SCHEMA_VERSION).unwrap();
    let (mut reopened, _) = CoreStore::open(area.clone()).unwrap();
    disable_rules_after_restore(&area, &mut reopened).unwrap();

    let job = reopened.background_job_record("job-snap").unwrap().unwrap();
    assert_eq!(job.detach_stage, DetachStage::None);
    assert_eq!(job.detached_socket, None);
    assert_eq!(job.reattach_token_sha256, None);
    assert_eq!(job.supervisor_pid, None);
    assert_eq!(job.boot_id, None);
}

#[tokio::test]
async fn blocked_startup_refuses_restore_snapshot_and_fresh_store_when_live_registry_has_live_job()
{
    use durio_platform::Platform;

    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let credentials = Arc::new(FakeCredentials::default());

    let (backup_dir, snap_name) = {
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let (mut store, _) = CoreStore::open(area.clone()).unwrap();
        let blobs = BlobStore::new(area.clone());
        let protected = ProtectedDirs::new(home.path(), area.root());
        let reg = store
            .register_workspace(ws.path().to_str().unwrap())
            .unwrap();
        seed_finished_run_with_blobs(
            &mut store,
            &blobs,
            &reg.id,
            &reg.root_path,
            "run-blk-det",
            "recover me",
            "blk-det",
        );
        let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
        drop(store);
        std::fs::create_dir_all(area.backups_dir()).unwrap();
        let snap_name = format!("core-v{SCHEMA_VERSION}-{}.db", uuid::Uuid::now_v7());
        std::fs::copy(area.core_db(), area.backups_dir().join(&snap_name)).unwrap();
        area.exit_cleanly().unwrap();
        (PathBuf::from(created.directory), snap_name)
    };

    // 写入指向真实存活进程（当前测试进程）的 jobs/live-registry.json，并破坏 core.db 进入 BlockedStartup。
    {
        let area = AppDataArea::reacquire(data.path()).unwrap();
        let platform = durio_platform::current();
        let me = std::process::id();
        let started = platform
            .running_process(me)
            .unwrap()
            .unwrap()
            .identity
            .started_micros;
        let boot = platform.boot_id().unwrap();
        crate::detached_jobs::upsert_live_registry_entry(
            &area,
            &platform,
            crate::detached_jobs::LiveDetachedJobEntry {
                job_id: "job-live-blocked".into(),
                instance_id: "inst-live-blocked".into(),
                session_id: "sess-live-blocked".into(),
                workspace_id: "ws-live-blocked".into(),
                workspace_root: ws.path().display().to_string(),
                command: "pnpm dev".into(),
                detached_socket: "jobs/aabbccddeeff0011.sock".into(),
                supervisor_pid: me,
                supervisor_started_micros: started,
                boot_id: boot,
                armed_at: 1000,
            },
        )
        .unwrap();
    }
    std::fs::write(data.path().join("exit.marker"), "99999").unwrap();
    std::fs::write(data.path().join("core.db"), b"CORRUPT_DB_WITH_LIVE_JOB").unwrap();

    let Launched::Blocked(blocked) = start_test_host(data.path(), credentials.clone()).await else {
        panic!("damaged store must enter BlockedStartup");
    };

    // 1. BlockedStartup::restore_from_full_backup 必须因活脱离作业拒绝且零改动。
    let full_outcome = blocked.restore_from_full_backup(&backup_dir).await.unwrap();
    assert!(
        matches!(
            full_outcome,
            FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::ActiveExecutions { ref blockers }
            } if blockers.iter().any(|b| b.id == "job-live-blocked")
        ),
        "BlockedStartup full backup restore must refuse while live detached job exists: {full_outcome:?}"
    );

    // 2. BlockedStartup::restore_snapshot 必须因活脱离作业拒绝且零改动。
    let snap_err = blocked
        .restore_snapshot(&snap_name)
        .expect_err("BlockedStartup snapshot restore must refuse while live detached job exists");
    assert!(snap_err.contains("脱离后台作业"), "{snap_err}");

    // 3. BlockedStartup::create_fresh_store 必须因活脱离作业拒绝且不移旁 core.db。
    let fresh_err = blocked
        .create_fresh_store()
        .await
        .expect_err("BlockedStartup create_fresh_store must refuse while live detached job exists");
    assert!(fresh_err.contains("脱离后台作业"), "{fresh_err}");
    assert_eq!(
        std::fs::read(data.path().join("core.db")).unwrap(),
        b"CORRUPT_DB_WITH_LIVE_JOB",
        "refused create_fresh_store must leave core.db untouched"
    );
}

#[tokio::test]
async fn live_host_restore_from_full_backup_refuses_when_live_detached_job_exists() {
    use durio_platform::Platform;

    let data = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let credentials = Arc::new(FakeCredentials::default());

    let backup_dir = {
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let (mut store, _) = CoreStore::open(area.clone()).unwrap();
        let blobs = BlobStore::new(area.clone());
        let protected = ProtectedDirs::new(home.path(), area.root());
        let reg = store
            .register_workspace(ws.path().to_str().unwrap())
            .unwrap();
        seed_finished_run_with_blobs(
            &mut store,
            &blobs,
            &reg.id,
            &reg.root_path,
            "run-live-det",
            "recover me",
            "live-det",
        );
        let created = create_backup(&area, &blobs, &protected, out_dir.path(), "0.1.0").unwrap();
        drop(store);
        area.exit_cleanly().unwrap();
        PathBuf::from(created.directory)
    };

    let Launched::Ready(host) = start_test_host(data.path(), credentials).await else {
        panic!("healthy store must start Ready Host");
    };
    let platform = durio_platform::current();
    let me = std::process::id();
    let started = platform
        .running_process(me)
        .unwrap()
        .unwrap()
        .identity
        .started_micros;
    let boot = platform.boot_id().unwrap();
    let area_for_reg = host.area_for_test().clone();
    crate::detached_jobs::upsert_live_registry_entry(
        &area_for_reg,
        &platform,
        crate::detached_jobs::LiveDetachedJobEntry {
            job_id: "job-live-host-restore".into(),
            instance_id: "inst-live-host-restore".into(),
            session_id: "sess-live-host-restore".into(),
            workspace_id: "ws-live-host-restore".into(),
            workspace_root: ws.path().display().to_string(),
            command: "sleep 60".into(),
            detached_socket: "jobs/0011223344556677.sock".into(),
            supervisor_pid: me,
            supervisor_started_micros: started,
            boot_id: boot,
            armed_at: 1000,
        },
    )
    .unwrap();

    let outcome = host.restore_from_full_backup(&backup_dir).await.unwrap();
    assert!(
        matches!(
            outcome,
            FullBackupRestoreOutcome::Refused {
                reason: FullBackupRestoreRefusal::ActiveExecutions { ref blockers }
            } if blockers.iter().any(|b| b.id == "job-live-host-restore")
        ),
        "live Host::restore_from_full_backup must refuse while live detached job exists: {outcome:?}"
    );
    crate::detached_jobs::remove_live_registry_entry(&area_for_reg, "job-live-host-restore")
        .unwrap();
    host.shutdown().await;
}
