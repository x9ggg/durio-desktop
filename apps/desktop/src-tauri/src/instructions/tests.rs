//! 票 155 Seam ①：v55→v56 非空迁移、全局指令三处已知秘密防线、单源根说明文件解析（含 Verification Plan 同步停用）、
//! 按需说明文件枚举、追踪内容清理／导出边界与 FTS5 隔离。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    ContextRole, ContextState, CopyChoice, HistorySearchQuery, ModelSettings,
    RootInstructionEffectiveState, RunSelection, RunStatus, SaveGlobalInstructions,
    SaveGlobalInstructionsOutcome, SaveGlobalInstructionsRefusal, SaveModelSettings, SchemaChange,
    StoreStartup,
};
use rusqlite::Connection;

use super::{
    AGENTS, AGENTS_DISABLED_NO_FALLBACK_REASON, AGENTS_SHADOWS_CLAUDE_REASON, CLAUDE,
    GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL, GLOBAL_INSTRUCTIONS_TURN_MISSING, INSTRUCTION_BYTE_LIMIT,
    InstructionsService, SINGLE_FILE_DISABLED_REASON, estimate_tokens, resolve_root_instructions,
    validate_override_rel_path,
};
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::full_backup::{create_backup_with_sources, inspect_backup, restore_backup};
use crate::model_service::ModelSources;
use crate::model_settings::ModelConfig;
use crate::redact::Redactor;
use crate::store::{
    CommandReceipt, ContextOutcome, ContextRecord, CoreStore, MIGRATIONS, NewRun, SCHEMA_VERSION,
    StoredGlobalInstructions, TurnInput,
};
use crate::test_support::FakeCredentials;
use crate::trace_cleanup::TraceCleanup;
use crate::turn_context::{self, TargetContext};
use crate::workspace::ProtectedDirs;

fn sample_binding(run_id: &str) -> durio_protocol::app::ProviderBinding {
    durio_protocol::app::ProviderBinding {
        service_id: None,
        agent_provider: "pi-sdk".into(),
        sdk_package: "@earendil-works/pi-coding-agent".into(),
        sdk_version: "1.4.0".into(),
        adapter_version: "0.1.0".into(),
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

fn sources_with_fake_credentials(creds: Arc<FakeCredentials>) -> Arc<ModelSources> {
    Arc::new(ModelSources::new(
        Box::new(|_| None),
        creds,
        "durio.test.instructions".into(),
    ))
}

/// AC1：非空 v55 核心库（含既有 `sent`、`notLoaded` 及历史 `workspace_id = NULL` 的 `turn_context` 行）
/// 前向迁移到 v56 后，原记录完整可读、`trigger_path` 为 `NULL`、`turn_context_snapshot_blob` 索引保留、
/// `PRAGMA foreign_key_check` 零异常，且新表与新 `role` 均可正常写入。
#[test]
fn migration_v55_to_v56_preserves_non_empty_turn_context_fk_integrity_and_index() {
    let data = tempfile::tempdir().unwrap();
    const {
        assert!(SCHEMA_VERSION >= 56, "ticket #155 owns schema v56");
    }
    {
        let mut conn = Connection::open(data.path().join("core.db")).unwrap();
        let tx = conn.transaction().unwrap();
        for sql in &MIGRATIONS[..55] {
            tx.execute_batch(sql).unwrap();
        }
        tx.pragma_update(None, "user_version", 55).unwrap();
        tx.execute_batch(
            "INSERT INTO project (id, created_at, name, last_opened_at) VALUES ('p1', 10, 'LegacyV55', 10);
             INSERT INTO workspace (id, project_id, root_path, registered_at) VALUES ('w1', 'p1', '/tmp/v55-ws', 10);
             UPDATE project SET active_workspace_id = 'w1' WHERE id = 'p1';
             INSERT INTO session VALUES ('s1', 'p1', 10);
             INSERT INTO task VALUES ('t1', 'p1', 'w1', 's1', 10);
             INSERT INTO agent_instance VALUES ('a1', 't1', 'pi-sdk', 10);
             INSERT INTO blob VALUES ('blob-prompt', 12, 'text/plain; charset=utf-8', 10),
                                     ('blob-agents', 20, 'text/plain; charset=utf-8', 10),
                                     ('blob-facts', 18, 'text/plain; charset=utf-8', 10);
             INSERT INTO turn (id, session_id, input, accepted_at, prompt_blob)
               VALUES ('u1', 's1', 'hello v55', 20, 'blob-prompt');
             INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                 agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                 upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
               VALUES ('r1', 't1', 'u1', 'a1', 'p1', 'w1', '/tmp/v55-ws', 'pi-sdk', 'pkg', '1.4.0',
                 '0.1.0', 'svc', 'm', 'openai-responses', 'http://x', 'http://y/r1', 'completed', 'ok', 20, 30);
             INSERT INTO turn_context (turn_id, ordinal, role, path, sha256, size, state, snapshot_blob, truncated, detail, workspace_id)
               VALUES
                 ('u1', 1, 'instructionFile', 'AGENTS.md', 'abc', 20, 'sent', 'blob-agents', 0, NULL, 'w1'),
                 ('u1', 2, 'instructionFile', 'CLAUDE.md', 'def', 15, 'notLoaded', NULL, NULL, '已有 AGENTS.md', 'w1'),
                 ('u1', 3, 'projectFacts', NULL, NULL, NULL, 'sent', 'blob-facts', 0, NULL, NULL);",
        )
        .unwrap();
        tx.commit().unwrap();
    }

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (mut store, startup) = CoreStore::open(area).unwrap();
    assert!(
        matches!(
            startup,
            StoreStartup::Ready {
                schema: SchemaChange::Upgraded {
                    from: 55,
                    to,
                    ..
                },
                ..
            } if to == SCHEMA_VERSION
        ),
        "expected v55->v{SCHEMA_VERSION} upgrade: {startup:?}"
    );

    // PRAGMA foreign_key_check 零异常 + turn_context_snapshot_blob 索引保留。
    let inspect = Connection::open(data.path().join("core.db")).unwrap();
    let fk_violations: i64 = inspect
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fk_violations, 0, "foreign_key_check must report zero rows");
    let has_index: i64 = inspect
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'index' AND name = 'turn_context_snapshot_blob' AND tbl_name = 'turn_context'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        has_index, 1,
        "turn_context_snapshot_blob index must survive rebuild"
    );

    // 原记录完整可读，既有 workspace_id（含历史 NULL）与 trigger_path == None 全部保真。
    let detail = store.run_detail("r1").unwrap().unwrap();
    let ctx = detail.turn.context.unwrap();
    assert_eq!(ctx.len(), 3);
    assert_eq!(ctx[0].role, ContextRole::InstructionFile);
    assert_eq!(ctx[0].workspace_id.as_deref(), Some("w1"));
    assert_eq!(ctx[0].path.as_deref(), Some("AGENTS.md"));
    assert!(matches!(
        &ctx[0].state,
        ContextState::Sent { snapshot, bytes: 20, truncated: false } if snapshot == "blob-agents"
    ));
    assert_eq!(ctx[0].trigger_path, None);

    assert_eq!(ctx[1].role, ContextRole::InstructionFile);
    assert_eq!(ctx[1].workspace_id.as_deref(), Some("w1"));
    assert!(matches!(
        &ctx[1].state,
        ContextState::NotLoaded { reason } if reason == "已有 AGENTS.md"
    ));
    assert_eq!(ctx[1].trigger_path, None);

    assert_eq!(ctx[2].role, ContextRole::ProjectFacts);
    assert_eq!(
        ctx[2].workspace_id, None,
        "historical NULL workspace_id must stay NULL"
    );
    assert!(matches!(
        &ctx[2].state,
        ContextState::Sent { snapshot, bytes: 18, truncated: false } if snapshot == "blob-facts"
    ));
    assert_eq!(ctx[2].trigger_path, None);

    // 迁移后的表支持全局指令、单文件覆盖及新 role + trigger_path。
    let saved = store
        .save_global_instructions("始终保持最小变更", true)
        .unwrap();
    assert_eq!(saved.content, "始终保持最小变更");
    store
        .set_workspace_instruction_override("w1", "AGENTS.md", false)
        .unwrap();
    assert_eq!(
        store
            .workspace_instruction_overrides("w1")
            .unwrap()
            .get("AGENTS.md"),
        Some(&false)
    );
}

/// AC2：全局指令支持读写、启停、>32 KiB 拒绝、命中 `KnownSecrets`（含 `confirmed` 与 `pending`）拒绝，
/// 并随完整备份快照导出与恢复。
#[test]
fn global_instructions_crud_enforces_size_limit_known_secrets_and_survives_full_backup() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let backup_parent = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let creds = Arc::new(FakeCredentials::default());
    let sources = sources_with_fake_credentials(creds);
    let svc = InstructionsService::new(store.clone(), sources.clone());

    // 默认态：空正文、启用、无秘密告警。
    let initial = svc.global_instructions().unwrap();
    assert_eq!(initial.content, "");
    assert!(initial.enabled);
    assert_eq!(initial.updated_at, None);
    assert_eq!(initial.bytes, 0);
    assert_eq!(initial.max_bytes, INSTRUCTION_BYTE_LIMIT as u64);
    assert_eq!(initial.estimated_tokens, 0);
    assert!(!initial.contains_known_secret);
    assert_eq!(initial.secret_warning, None);

    // 正常保存与估算。
    let body = "所有回答先给结论再给细节。";
    let SaveGlobalInstructionsOutcome::Saved { view } =
        svc.save_global_instructions(SaveGlobalInstructions {
            content: body.to_owned(),
            enabled: true,
        })
    else {
        panic!("valid global instructions must save");
    };
    assert_eq!(view.content, body);
    assert!(view.enabled);
    assert!(view.updated_at.is_some());
    assert_eq!(view.bytes, body.len() as u64);
    assert_eq!(view.estimated_tokens, estimate_tokens(body.len()));

    // 超过 32 KiB（UTF-8）拒绝保存，旧内容保持不变。
    let oversized = "a".repeat(INSTRUCTION_BYTE_LIMIT + 1);
    assert_eq!(
        svc.save_global_instructions(SaveGlobalInstructions {
            content: oversized,
            enabled: true,
        }),
        SaveGlobalInstructionsOutcome::Refused {
            reason: SaveGlobalInstructionsRefusal::TooLarge {
                bytes: (INSTRUCTION_BYTE_LIMIT + 1) as u64,
                max_bytes: INSTRUCTION_BYTE_LIMIT as u64,
            },
        }
    );
    assert_eq!(svc.global_instructions().unwrap().content, body);

    // 命中已确认（confirmed）已知秘密时拒绝保存。
    sources.known_secrets().learn("sk-confirmed-secret-155");
    assert!(matches!(
        svc.save_global_instructions(SaveGlobalInstructions {
            content: "token=sk-confirmed-secret-155".to_owned(),
            enabled: true,
        }),
        SaveGlobalInstructionsOutcome::Refused {
            reason: SaveGlobalInstructionsRefusal::ContainsKnownSecret { .. }
        }
    ));
    assert_eq!(svc.global_instructions().unwrap().content, body);

    // 命中在途待确认（pending）设置凭证输入时同样拒绝保存。
    {
        let _pending = sources
            .known_secrets()
            .track_settings_input("sk-pending-secret-155");
        assert!(matches!(
            svc.save_global_instructions(SaveGlobalInstructions {
                content: "carry sk-pending-secret-155 here".to_owned(),
                enabled: true,
            }),
            SaveGlobalInstructionsOutcome::Refused {
                reason: SaveGlobalInstructionsRefusal::ContainsKnownSecret { .. }
            }
        ));
    }
    assert_eq!(svc.global_instructions().unwrap().content, body);

    // 完整备份包含 global_instructions：修改后再从备份恢复，全局指令回到备份时刻的值。
    let protected = ProtectedDirs::new(home.path(), area.root());
    let backup = create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        backup_parent.path(),
        "0.1.0",
        &sources,
    )
    .unwrap();
    let backup_dir = std::path::PathBuf::from(&backup.directory);
    let _ = inspect_backup(&backup_dir, &area, SCHEMA_VERSION, &sources).unwrap();

    // 改写当前核心库里的全局指令并停用，随后释放核心库再从备份恢复。
    assert!(matches!(
        svc.save_global_instructions(SaveGlobalInstructions {
            content: "已被覆盖的新指令".to_owned(),
            enabled: false,
        }),
        SaveGlobalInstructionsOutcome::Saved { .. }
    ));
    drop(svc);
    drop(store);

    let restored =
        restore_backup(&area, &blobs, &backup_dir, SCHEMA_VERSION, &sources, false).unwrap();
    assert!(matches!(
        restored,
        durio_protocol::app::FullBackupRestoreOutcome::Restored { .. }
    ));
    let (reopened, _) = CoreStore::open(area).unwrap();
    let after_restore = reopened.global_instructions().unwrap();
    assert_eq!(after_restore.content, body);
    assert!(after_restore.enabled);
}

/// AC3：「先保存全局指令，后登记同名凭证」三防线协同验证：
/// - 顶层「指令」面板如实告警（且告警本身不含秘密明文）；
/// - Turn 准备拒绝注入并记为 `Missing`（零明文进 Blob／提示词／Prepared.instructions）；
/// - `create_full_backup` 明确拒绝创建备份并提示修改或清空全局指令（不生成备份目录）；
/// - 模拟重启后（新 `KnownSecrets` 实例），仍通过刷新启用模型服务凭证捕获该秘密。
#[test]
fn late_registered_credential_blocks_turn_injection_warns_ui_and_refuses_full_backup() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let backup_parent = tempfile::tempdir().unwrap();
    let secret = "sk-late-registered-secret-155-xyz";

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let creds = Arc::new(FakeCredentials::default());
    let sources = sources_with_fake_credentials(creds.clone());
    let svc = InstructionsService::new(store.clone(), sources.clone());
    let model_cfg = ModelConfig::new(store.clone(), sources.clone());

    // 1. 先保存全局指令（此时宿主尚未知晓该秘密）。
    let SaveGlobalInstructionsOutcome::Saved { view } =
        svc.save_global_instructions(SaveGlobalInstructions {
            content: format!("请使用内部测试标识 {secret} 进行核对"),
            enabled: true,
        })
    else {
        panic!("saving before credential registration must succeed");
    };
    assert!(!view.contains_known_secret);

    // 2. 随后登记包含同一秘密的模型服务凭证。
    let saved_model = model_cfg.save(
        ModelSettings {
            label: "LateCredService".into(),
            base_url: "https://api.example.invalid/v1".into(),
            model_id: "gpt-test".into(),
            credential_name: "late-cred".into(),
        },
        Some(secret.to_owned()),
    );
    assert!(
        matches!(saved_model, SaveModelSettings::Saved { .. }),
        "model settings save must succeed: {saved_model:?}"
    );

    // 3. UI 视图呈现告警且绝不泄露秘密原文。
    let warned = svc.global_instructions().unwrap();
    assert!(warned.contains_known_secret);
    let warning = warned
        .secret_warning
        .as_deref()
        .expect("secret warning required");
    assert!(!warning.contains(secret));

    // 4. Turn 准备拒绝注入并记为 Missing，零明文进 Blob 与 prompt。
    let stored_global = store.lock().unwrap().global_instructions().unwrap();
    let redactor = sources.known_secrets().redactor();
    let prepared = turn_context::prepare_in_project(
        TargetContext {
            workspace_id: None,
            root: &ws_dir.path().canonicalize().unwrap(),
            instructions_disabled: false,
            global_instructions: Some(&stored_global),
            file_overrides: None,
            siblings: &[],
            known_secrets: None,
        },
        "hello",
        &[],
        &redactor,
        &blobs,
        None,
    )
    .unwrap();
    assert!(
        prepared.instructions.is_empty(),
        "secret-bearing global instructions must never enter Prepared.instructions"
    );
    assert!(!prepared.prompt_text.contains(secret));
    let global_rec = prepared
        .records
        .iter()
        .find(|r| r.role == ContextRole::GlobalInstructions)
        .expect("Missing global instructions record must be recorded");
    assert_eq!(
        global_rec.outcome,
        ContextOutcome::Missing(GLOBAL_INSTRUCTIONS_TURN_MISSING.into())
    );
    let all_blobs = crate::test_support::all_file_bytes(&data.path().join("blobs"));
    assert!(
        !all_blobs
            .iter()
            .any(|(_, bytes)| crate::test_support::contains(bytes, secret)),
        "secret plaintext must NEVER reach BlobStore"
    );

    // 5. create_full_backup 明确拒绝创建备份，目标目录保持空。
    let protected = ProtectedDirs::new(home.path(), area.root());
    let backup_err = create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        backup_parent.path(),
        "0.1.0",
        &sources,
    )
    .expect_err("full backup must be refused when global instructions contain known secret");
    assert_eq!(backup_err, GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL);
    assert_eq!(
        std::fs::read_dir(backup_parent.path()).unwrap().count(),
        0,
        "refused backup must leave zero artifacts in destination dir"
    );

    // 6. 模拟重启后的全新 ModelSources（内存中 KnownSecrets 初始为空，仅钥匙串保有已启用服务凭证）：
    //    UI 视图与完整备份仍会刷新启用凭证并拦截。
    let fresh_sources = sources_with_fake_credentials(creds);
    let fresh_svc = InstructionsService::new(store.clone(), fresh_sources.clone());
    assert!(
        fresh_svc
            .global_instructions()
            .unwrap()
            .contains_known_secret
    );
    let fresh_backup_err = create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        backup_parent.path(),
        "0.1.0",
        &fresh_sources,
    )
    .expect_err("restarted host must still prime enabled credential and refuse backup");
    assert_eq!(fresh_backup_err, GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL);
}

/// AC4（接缝 ①）：单源根说明文件解析在项目页、`turn_context` 与 Verification Plan 三处行为完全一致：
/// - `AGENTS.md` 与 `CLAUDE.md` 并存时，仅单文件关闭 `AGENTS.md` 绝不静默回退到 `CLAUDE.md`，
///   Verification Plan 亦不再读取两者；
/// - 全局指令与根说明文件各自独立 32 KiB 预算；关闭工作目录总开关时全局指令照常生效；
/// - 按需说明文件枚举根 `README.md` 与子目录说明文件并跳过 `.git`/`node_modules`。
#[test]
fn single_source_root_resolver_syncs_project_page_turn_context_and_verification_plan() {
    let data = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let ws_root = ws_dir.path().canonicalize().unwrap();
    std::fs::write(
        ws_root.join("package.json"),
        r#"{"name":"app","scripts":{"test":"vitest","verify-agents":"echo a","verify-claude":"echo c"}}"#,
    )
    .unwrap();
    std::fs::write(ws_root.join("pnpm-lock.yaml"), "lockfileVersion: 9\n").unwrap();
    std::fs::write(
        ws_root.join(AGENTS),
        "运行 `pnpm run verify-agents` 检查。\n",
    )
    .unwrap();
    std::fs::write(
        ws_root.join(CLAUDE),
        "运行 `pnpm run verify-claude` 检查。\n",
    )
    .unwrap();
    std::fs::write(ws_root.join("README.md"), "# Project README\n").unwrap();
    std::fs::create_dir_all(ws_root.join("packages/sub")).unwrap();
    std::fs::write(ws_root.join("packages/sub/AGENTS.md"), "sub rules\n").unwrap();
    std::fs::create_dir_all(ws_root.join("node_modules/pkg")).unwrap();
    std::fs::write(ws_root.join("node_modules/pkg/AGENTS.md"), "ignored dep\n").unwrap();

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let store = Arc::new(Mutex::new(CoreStore::open(area).unwrap().0));
    let ws = store
        .lock()
        .unwrap()
        .register_workspace(ws_root.to_str().unwrap())
        .unwrap();
    let sources = sources_with_fake_credentials(Arc::new(FakeCredentials::default()));
    let svc = InstructionsService::new(store.clone(), sources);
    let redactor = Redactor::default();

    // 1. 默认态：AGENTS.md 生效，CLAUDE.md 被存在优先覆盖。
    let view = svc.workspace_instructions(&ws.id).unwrap();
    assert_eq!(view.root_files.len(), 2);
    assert_eq!(view.root_files[0].rel_path, AGENTS);
    assert_eq!(
        view.root_files[0].effective_state,
        RootInstructionEffectiveState::WillLoad
    );
    assert_eq!(view.root_files[1].rel_path, CLAUDE);
    assert_eq!(
        view.root_files[1].effective_state,
        RootInstructionEffectiveState::NotLoaded
    );
    assert_eq!(view.root_files[1].reason, AGENTS_SHADOWS_CLAUDE_REASON);
    // 按需说明文件包含根 README.md 与子目录 AGENTS.md，排除 node_modules。
    let on_demand_paths: Vec<&str> = view
        .on_demand_files
        .iter()
        .map(|f| f.rel_path.as_str())
        .collect();
    assert_eq!(on_demand_paths, ["README.md", "packages/sub/AGENTS.md"]);

    let plan_default = crate::verification::discover_with_options(
        &ws_root,
        &[],
        None,
        &redactor,
        true,
        &BTreeMap::new(),
    );
    assert!(
        plan_default.iter().any(|i| i.key == "script:verify-agents"),
        "default plan must include verify-agents from AGENTS.md: {plan_default:?}"
    );
    assert!(
        !plan_default.iter().any(|i| i.key == "script:verify-claude"),
        "default plan must not include verify-claude when AGENTS.md exists: {plan_default:?}"
    );

    // 2. 单文件停用 AGENTS.md：不回退至 CLAUDE.md，且三处结论完全一致。
    let after_disable = svc
        .set_instruction_file_enabled(&ws.id, AGENTS, false)
        .unwrap();
    assert_eq!(after_disable.root_files[0].rel_path, AGENTS);
    assert!(!after_disable.root_files[0].enabled);
    assert_eq!(
        after_disable.root_files[0].effective_state,
        RootInstructionEffectiveState::NotLoaded
    );
    assert_eq!(
        after_disable.root_files[0].reason,
        SINGLE_FILE_DISABLED_REASON
    );
    assert_eq!(after_disable.root_files[1].rel_path, CLAUDE);
    assert!(after_disable.root_files[1].enabled);
    assert_eq!(
        after_disable.root_files[1].effective_state,
        RootInstructionEffectiveState::NotLoaded
    );
    assert_eq!(
        after_disable.root_files[1].reason,
        AGENTS_DISABLED_NO_FALLBACK_REASON
    );

    let overrides = store
        .lock()
        .unwrap()
        .workspace_instruction_overrides(&ws.id)
        .unwrap();
    assert_eq!(
        resolve_root_instructions(&ws_root, false, &overrides, &redactor).active_for_verification(),
        None
    );
    let plan_disabled = crate::verification::discover_with_options(
        &ws_root,
        &[],
        None,
        &redactor,
        true,
        &overrides,
    );
    assert!(
        !plan_disabled
            .iter()
            .any(|i| i.key == "script:verify-agents"),
        "disabled AGENTS.md must not leak into Verification Plan: {plan_disabled:?}"
    );
    assert!(
        !plan_disabled
            .iter()
            .any(|i| i.key == "script:verify-claude"),
        "must not fall back to CLAUDE.md in Verification Plan: {plan_disabled:?}"
    );

    let prepared = turn_context::prepare_in_project(
        TargetContext {
            workspace_id: Some(&ws.id),
            root: &ws_root,
            instructions_disabled: false,
            global_instructions: None,
            file_overrides: Some(&overrides),
            siblings: &[],
            known_secrets: None,
        },
        "check",
        &[],
        &redactor,
        &blobs,
        None,
    )
    .unwrap();
    assert!(prepared.instructions.is_empty());
    let instr_records: Vec<_> = prepared
        .records
        .iter()
        .filter(|r| r.role == ContextRole::InstructionFile)
        .collect();
    assert_eq!(instr_records.len(), 2);
    assert_eq!(
        instr_records[0].outcome,
        ContextOutcome::NotLoaded(SINGLE_FILE_DISABLED_REASON.into())
    );
    assert_eq!(
        instr_records[1].outcome,
        ContextOutcome::NotLoaded(AGENTS_DISABLED_NO_FALLBACK_REASON.into())
    );

    // 3. 全局指令与根说明文件各自独立 32 KiB 预算；全局指令始终先于根说明文件，关闭工作目录总开关仍照常注入。
    let full_global = StoredGlobalInstructions {
        content: "G".repeat(INSTRUCTION_BYTE_LIMIT),
        enabled: true,
        updated_at: Some(1),
    };
    std::fs::write(
        ws_root.join(AGENTS),
        "A".repeat(INSTRUCTION_BYTE_LIMIT + 512),
    )
    .unwrap();
    let prepared_both = turn_context::prepare_in_project(
        TargetContext {
            workspace_id: Some(&ws.id),
            root: &ws_root,
            instructions_disabled: false,
            global_instructions: Some(&full_global),
            file_overrides: None,
            siblings: &[],
            known_secrets: None,
        },
        "budget check",
        &[],
        &redactor,
        &blobs,
        None,
    )
    .unwrap();
    assert_eq!(prepared_both.instructions.len(), 2);
    assert_eq!(
        prepared_both.instructions[0].content.len(),
        INSTRUCTION_BYTE_LIMIT
    );
    assert_eq!(
        prepared_both.instructions[1].content.len(),
        INSTRUCTION_BYTE_LIMIT
    );

    // 工作目录总开关关闭时跳过项目说明但保留全局指令。
    let prepared_master_off = turn_context::prepare_in_project(
        TargetContext {
            workspace_id: Some(&ws.id),
            root: &ws_root,
            instructions_disabled: true,
            global_instructions: Some(&full_global),
            file_overrides: None,
            siblings: &[],
            known_secrets: None,
        },
        "master off check",
        &[],
        &redactor,
        &blobs,
        None,
    )
    .unwrap();
    assert_eq!(prepared_master_off.instructions.len(), 1);
    assert_eq!(
        prepared_master_off.instructions[0].path,
        super::GLOBAL_INSTRUCTIONS_VIRTUAL_PATH
    );

    // 空或停用的全局指令绝不注入空块。
    for ignored in [
        StoredGlobalInstructions {
            content: "   \n\t ".into(),
            enabled: true,
            updated_at: Some(2),
        },
        StoredGlobalInstructions {
            content: "已停用的全局指令".into(),
            enabled: false,
            updated_at: Some(3),
        },
    ] {
        let p = turn_context::prepare_in_project(
            TargetContext {
                workspace_id: Some(&ws.id),
                root: &ws_root,
                instructions_disabled: true,
                global_instructions: Some(&ignored),
                file_overrides: None,
                siblings: &[],
                known_secrets: None,
            },
            "no global",
            &[],
            &redactor,
            &blobs,
            None,
        )
        .unwrap();
        assert!(
            p.instructions.is_empty(),
            "disabled or blank global instructions must not inject"
        );
    }

    // 边界路径校验：拒绝越界、首尾空白、空规则名或非允许相对路径。
    assert!(validate_override_rel_path("../AGENTS.md").is_err());
    assert!(validate_override_rel_path("/etc/passwd").is_err());
    assert!(validate_override_rel_path("src/main.rs").is_err());
    assert!(validate_override_rel_path(" AGENTS.md ").is_err());
    assert!(validate_override_rel_path(".durio/rules/.md").is_err());
    assert!(validate_override_rel_path(".durio/rules/ts.md").is_ok());

    // 悬空 AGENTS.md 符号链接记为 Missing，绝不静默回退到 CLAUDE.md。
    let dangling_dir = tempfile::tempdir().unwrap();
    let dangling_root = dangling_dir.path().canonicalize().unwrap();
    std::os::unix::fs::symlink(
        dangling_root.join("missing-target.md"),
        dangling_root.join(AGENTS),
    )
    .unwrap();
    std::fs::write(dangling_root.join(CLAUDE), "fallback must not load").unwrap();
    let dangling_resolved =
        resolve_root_instructions(&dangling_root, false, &BTreeMap::new(), &redactor);
    assert_eq!(dangling_resolved.active_for_verification(), None);
    assert!(matches!(
        dangling_resolved.files[0].outcome,
        super::ResolvedRootOutcome::Missing(_)
    ));
    assert!(matches!(
        dangling_resolved.files[1].outcome,
        super::ResolvedRootOutcome::NotLoaded(_)
    ));
}

/// AC5（接缝 ①）：追踪内容清理清空 `turn_context.trigger_path = NULL`、绝不将 `globalInstructions`/`ruleFile`
/// 归入用户附件；Trace 导出对 `trigger_path` 保持脱敏与清理边界；全局指令与规则正文／路径绝不入 FTS5。
#[test]
fn cleanup_export_and_fts_respect_global_instructions_rule_file_and_trigger_path_boundaries() {
    let data = tempfile::tempdir().unwrap();
    let ws_dir = tempfile::tempdir().unwrap();
    let export_before = tempfile::tempdir().unwrap();
    let export_after = tempfile::tempdir().unwrap();
    let ws_root = ws_dir.path().canonicalize().unwrap();

    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));

    let ws = store
        .lock()
        .unwrap()
        .register_workspace(ws_root.to_str().unwrap())
        .unwrap();
    store
        .lock()
        .unwrap()
        .save_global_instructions("GlobalOnlyFtsGuardNeedle155", true)
        .unwrap();

    let prompt_blob = blobs
        .put(b"visible user prompt", "text/plain; charset=utf-8")
        .unwrap();
    let global_blob = blobs
        .put(b"GlobalOnlyFtsGuardNeedle155", "text/plain; charset=utf-8")
        .unwrap();
    let rule_blob = blobs
        .put(b"RuleOnlyFtsGuardNeedle155", "text/plain; charset=utf-8")
        .unwrap();
    let shared_att_blob = blobs
        .put(b"shared attachment bytes", "text/plain; charset=utf-8")
        .unwrap();

    let secret_in_trigger = "sk-trigger-secret-155";
    let trigger_path = format!("src/{secret_in_trigger}/handler.ts");

    let context_r1 = [
        ContextRecord {
            role: ContextRole::GlobalInstructions,
            workspace_id: None,
            path: None,
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: global_blob.clone(),
                truncated: false,
            },
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::RuleFile,
            workspace_id: Some(ws.id.clone()),
            path: Some(".durio/rules/api.md".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: rule_blob.clone(),
                truncated: false,
            },
            trigger_path: Some(trigger_path.clone()),
        },
        ContextRecord {
            role: ContextRole::Attachment,
            workspace_id: Some(ws.id.clone()),
            path: Some("src/shared.ts".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: shared_att_blob.clone(),
                truncated: false,
            },
            trigger_path: None,
        },
    ];
    let context_r2 = [
        ContextRecord {
            role: ContextRole::GlobalInstructions,
            workspace_id: None,
            path: None,
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: global_blob.clone(),
                truncated: false,
            },
            trigger_path: None,
        },
        ContextRecord {
            role: ContextRole::RuleFile,
            workspace_id: Some(ws.id.clone()),
            path: Some(".durio/rules/api.md".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: rule_blob.clone(),
                truncated: false,
            },
            trigger_path: Some("src/other.ts".into()),
        },
        ContextRecord {
            role: ContextRole::Attachment,
            workspace_id: Some(ws.id.clone()),
            path: Some("src/shared.ts".into()),
            lines: None,
            version: None,
            outcome: ContextOutcome::Sent {
                snapshot: shared_att_blob.clone(),
                truncated: false,
            },
            trigger_path: None,
        },
    ];

    {
        let mut s = store.lock().unwrap();
        for (run_id, key, ctx) in [
            ("run-1", "k1", &context_r1[..]),
            ("run-2", "k2", &context_r2[..]),
        ] {
            s.accept_run_once(
                NewRun {
                    run_id,
                    workspace_id: &ws.id,
                    input: "normal turn input",
                    binding: &sample_binding(run_id),
                },
                &TurnInput {
                    prompt: Some(&prompt_blob),
                    context: ctx,
                    ..TurnInput::default()
                },
                &CommandReceipt {
                    scope: "startRun",
                    key,
                    content_sha256: key,
                },
            )
            .unwrap();
            s.finish_run(run_id, &RunStatus::Completed, Some("done"))
                .unwrap();
        }
    }

    // 1. FTS5 绝不索引全局指令、规则正文或触发路径。
    for forbidden in [
        "GlobalOnlyFtsGuardNeedle155",
        "RuleOnlyFtsGuardNeedle155",
        ".durio/rules/api.md",
        secret_in_trigger,
    ] {
        let res = store
            .lock()
            .unwrap()
            .search_history(&HistorySearchQuery {
                query: forbidden.into(),
                ..Default::default()
            })
            .unwrap();
        assert!(
            res.hits.is_empty(),
            "FTS5 must never index global instructions or rules ({forbidden}): {:?}",
            res.hits
        );
    }

    // 2. Trace 导出（未清理前）：trigger_path 纳入脱敏扫描，命中已知秘密时导出直接拒绝且不留目录。
    let redactor = Redactor::new([secret_in_trigger.to_owned()]);
    let app = crate::trace_export::Application {
        identifier: "dev.durio.test".into(),
        version: "0.1.0".into(),
    };
    let sel_r1 = RunSelection::Runs {
        run_ids: vec!["run-1".into()],
    };
    let snap_before = store.lock().unwrap().trace_snapshot().unwrap();
    let refused_before = crate::trace_export::export(
        &snap_before,
        &blobs,
        &redactor,
        crate::trace_export::ExportRequest {
            area: &area,
            scanned: "test",
            scope: crate::store::RunScope::Workspace(&ws.id),
            selection: &sel_r1,
            destination: export_before.path(),
            application: &app,
        },
    )
    .expect_err("export must refuse uncleaned run whose trigger_path carries a known secret");
    assert!(
        !refused_before.contains(secret_in_trigger),
        "refusal message must not leak secret: {refused_before}"
    );
    assert_eq!(
        std::fs::read_dir(export_before.path()).unwrap().count(),
        0,
        "refused trace export must leave zero directories"
    );

    // 3. 追踪内容清理（仅清理 run-1）：shared_attachments 只报用户附件，绝不计入 globalInstructions/ruleFile。
    let cleanup = TraceCleanup::new(store.clone(), blobs.clone(), area.clone());
    let cleaned = cleanup
        .clean(
            &ws.id,
            &sel_r1,
            &CopyChoice {
                shown: vec![],
                delete: vec![],
            },
        )
        .unwrap();
    assert_eq!(cleaned.shared_attachments.len(), 1);
    assert_eq!(
        cleaned.shared_attachments[0].path.as_deref(),
        Some("src/shared.ts")
    );

    // 清理后 run-1 的 trigger_path 为 NULL，run-2 不受影响。
    let d1 = store.lock().unwrap().run_detail("run-1").unwrap().unwrap();
    for item in d1.turn.context.unwrap() {
        assert_eq!(
            item.trigger_path, None,
            "content cleanup must clear turn_context.trigger_path"
        );
    }
    let d2 = store.lock().unwrap().run_detail("run-2").unwrap().unwrap();
    assert_eq!(
        d2.turn.context.unwrap()[1].trigger_path.as_deref(),
        Some("src/other.ts")
    );

    // 4. 清理后再次导出 run-1：trigger_path 已被置空且不再触发扫描拦截，turn_contexts.jsonl 中 trigger_path 为 null。
    let snap_after = store.lock().unwrap().trace_snapshot().unwrap();
    let exported_after = crate::trace_export::export(
        &snap_after,
        &blobs,
        &redactor,
        crate::trace_export::ExportRequest {
            area: &area,
            scanned: "test",
            scope: crate::store::RunScope::Workspace(&ws.id),
            selection: &sel_r1,
            destination: export_after.path(),
            application: &app,
        },
    )
    .unwrap();
    let tc_after = std::fs::read_to_string(
        std::path::Path::new(&exported_after.directory).join("turn_contexts.jsonl"),
    )
    .unwrap();
    for line in tc_after.lines() {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(
            v["trigger_path"].is_null(),
            "cleared run export must null trigger_path: {line}"
        );
    }
}

/// 票 155 防线 ③ fail-closed 回归：
/// - 冷启动 `ModelSources` 且全局指令非空时，若已启用模型服务的钥匙串凭证不可读（如 `CredentialFailure::Denied`），
///   `create_full_backup` 必须 fail-closed 拒绝创建备份，绝不留备份目录；
/// - 模型服务已停用或已撤权（不读取凭证）时允许创建备份；
/// - 全局指令为空时即便钥匙串拒绝读取也允许创建备份。
#[test]
fn full_backup_fails_closed_when_enabled_credential_unverifiable_for_non_empty_global_instructions()
{
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = Arc::new(BlobStore::new(area.clone()));
    let protected = ProtectedDirs::new(home.path(), area.root());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));

    // 配置一个启用的模型服务，并让冷启动的 FakeCredentials 对其返回 Denied。
    store
        .lock()
        .unwrap()
        .save_model_settings(&ModelSettings {
            label: "LockedService".into(),
            base_url: "https://api.example.invalid/v1".into(),
            model_id: "gpt-test".into(),
            credential_name: "locked-cred".into(),
        })
        .unwrap();
    let denied_creds = Arc::new(FakeCredentials::default());
    denied_creds.set(
        "durio.test.instructions",
        "locked-cred",
        Err(durio_platform::CredentialFailure::Denied { code: -25293 }),
    );

    // 1. 全局指令为空时：即便钥匙串拒绝读取，也允许创建完整备份。
    let out_empty = tempfile::tempdir().unwrap();
    let cold_empty = sources_with_fake_credentials(denied_creds.clone());
    create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        out_empty.path(),
        "0.1.0",
        &cold_empty,
    )
    .expect("backup must succeed when global instructions are empty");

    // 2. 写入非空全局指令后，冷启动 ModelSources 遇到已启用服务凭证不可读必须 fail-closed 拒绝且零产物。
    store
        .lock()
        .unwrap()
        .save_global_instructions("非空全局指令内容", true)
        .unwrap();
    let out_denied = tempfile::tempdir().unwrap();
    let cold_denied = sources_with_fake_credentials(denied_creds.clone());
    let err = create_backup_with_sources(
        &area,
        &blobs,
        &protected,
        out_denied.path(),
        "0.1.0",
        &cold_denied,
    )
    .expect_err("backup must fail closed when enabled credential cannot be verified");
    assert!(
        err.contains("无法核对当前模型服务的凭证"),
        "expected fail-closed refusal message: {err}"
    );
    assert_eq!(
        std::fs::read_dir(out_denied.path()).unwrap().count(),
        0,
        "fail-closed backup refusal must leave zero artifacts"
    );

    // 3. 模型服务处于停用或撤权状态时（明确不读取其凭证），完整备份可正常创建。
    for change in [
        durio_protocol::app::ModelServiceChange::Disable,
        durio_protocol::app::ModelServiceChange::Revoke,
    ] {
        store
            .lock()
            .unwrap()
            .change_model_service(change)
            .unwrap()
            .unwrap();
        let out_withheld = tempfile::tempdir().unwrap();
        let cold_withheld = sources_with_fake_credentials(denied_creds.clone());
        create_backup_with_sources(
            &area,
            &blobs,
            &protected,
            out_withheld.path(),
            "0.1.0",
            &cold_withheld,
        )
        .expect("backup must succeed when model service is disabled or revoked");
    }
}
