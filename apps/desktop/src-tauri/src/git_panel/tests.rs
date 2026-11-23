//! 通过宿主模块、真实核心库、真实执行监督器及 Seatbelt 验证用户可见结果。
use super::*;
use crate::git_read;
use crate::store::CoreStore;
use crate::supervisor::SupervisorLaunch;
use crate::test_support::{git::GitFixture, registered_toolchain_with_clt, supervisor_program};
use durio_protocol::app::{IsolationCheck, OpenWorkspace};
use durio_protocol::git::GitTreeStatus;
use durio_protocol::git_panel::{GitPanelExecution, GitPanelPosition};
use durio_protocol::supervisor::ExecExit;

pub(super) struct Fx {
    pub(super) repo: GitFixture,
    pub(super) workbench: Arc<Workbench>,
    hub: Arc<SupervisorHub>,
    pub(super) panel: Arc<GitPanel>,
    writes: Arc<WriteCoordinator>,
    area: Arc<crate::data_area::AppDataArea>,
    pub(super) blobs: Arc<crate::blob_store::BlobStore>,
    toolchain: Arc<Toolchain>,
    pub(super) workspace_id: String,
    _exec_area: tempfile::TempDir,
    tools: tempfile::TempDir,
}

impl Fx {
    pub(super) async fn new() -> Self {
        Self::checked(true).await
    }

    async fn checked(checked: bool) -> Self {
        Self::configured(checked, supervisor_program()).await
    }

    async fn configured(checked: bool, program: std::path::PathBuf) -> Self {
        Self::opened(checked, program, "").await
    }

    /// Workspace 是仓库内的子目录；仓库根仍是 `repo.root`。
    pub(super) async fn in_subdirectory(directory: &str) -> Self {
        Self::opened(true, supervisor_program(), directory).await
    }

    async fn opened(checked: bool, program: std::path::PathBuf, directory: &str) -> Self {
        let repo = GitFixture::new();
        let workspace = repo.root.join(directory);
        std::fs::create_dir_all(&workspace).unwrap();
        let home = repo.area.path().join("synthetic-account");
        std::fs::create_dir(&home).unwrap();
        let area = Arc::new(
            crate::data_area::AppDataArea::acquire(&repo.area.path().join("application-data"))
                .unwrap(),
        );
        let store = Arc::new(std::sync::Mutex::new(
            CoreStore::open(area.clone()).unwrap().0,
        ));
        let workbench = Arc::new(Workbench::new(
            store,
            crate::workspace::ProtectedDirs::new(&home, area.root()),
        ));
        let OpenWorkspace::Opened { view, .. } =
            workbench.open(async { Ok(Some(workspace)) }).await
        else {
            panic!("temporary Workspace must open");
        };
        let exec_area = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let toolchain = registered_toolchain_with_clt(
            tools.path(),
            &area,
            exec_area.path(),
            workbench.store(),
            "/Library/Developer/CommandLineTools".into(),
        )
        .await;
        let blobs = Arc::new(crate::blob_store::BlobStore::new(area.clone()));
        let hub = Arc::new(SupervisorHub::start(
            area.clone(),
            SupervisorLaunch {
                program,
                exec_area: exec_area.path().to_path_buf(),
            },
            home,
        ));
        if checked {
            assert_eq!(hub.self_check().await, IsolationCheck::Passed);
        }
        let writes = WriteCoordinator::new();
        let panel = GitPanel::new(
            workbench.clone(),
            hub.clone(),
            toolchain.clone(),
            blobs.clone(),
            writes.clone(),
        );
        Self {
            repo,
            workbench,
            hub,
            panel,
            writes,
            area,
            blobs,
            toolchain,
            workspace_id: view.workspace.id,
            _exec_area: exec_area,
            tools,
        }
    }

    pub(super) async fn close(&self) {
        self.hub.close();
        assert!(self.hub.wait_completion().await.problems().is_empty());
    }

    fn save_rule(&self, path: &Path) -> i64 {
        let path = path.canonicalize().unwrap();
        let store = CoreStore::lock(self.workbench.store()).unwrap();
        store.inject_failure_for_test(&format!(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             VALUES ('{}', '{}', 'write', 'synthetic', 'synthetic-approval', 0);
             INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{}', 1)
             ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1;
             PRAGMA foreign_keys = ON;",
            self.workspace_id,
            path.display(),
            self.workspace_id,
        ));
        store
            .workspace_rules(&self.workspace_id)
            .unwrap()
            .1
            .last()
            .unwrap()
            .id
    }

    async fn remove_rule(&self, rule_id: i64) {
        self.panel
            .revoke_rule(rule_id, || {
                CoreStore::lock(self.workbench.store())?
                    .remove_workspace_rule(rule_id)
                    .map_err(|error| error.to_string())
            })
            .await
            .unwrap()
            .expect("the existing rule must be removed");
    }

    pub(super) async fn perform(&self, action: GitPanelAction) -> GitPanelRecord {
        let record = self
            .panel
            .perform(&self.workspace_id, action)
            .await
            .expect("the selected Git panel action must execute");
        assert!(
            matches!(
                &record.result,
                Some(GitPanelResult {
                    execution: GitPanelExecution::Finished {
                        exit: Some(ExecExit::Code { code: 0 }),
                        ..
                    },
                    ..
                })
            ),
            "the Git panel command must succeed: {record:?}"
        );
        record
    }
}

#[tokio::test]
async fn initializing_git_preserves_existing_files_and_exposes_repository_state() {
    let fx = Fx::new().await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    fx.repo.write("已有 文件.txt", "existing user content\n");
    let record = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Init)
        .await;
    assert!(
        record.is_ok(),
        "initializing Git must succeed through the panel: {record:?}"
    );
    let record = record.unwrap();
    assert_eq!(record.workspace_id, fx.workspace_id);
    assert_eq!(record.before, None, "a non-repository has no previous HEAD");
    let result = record
        .result
        .expect("the operation result must be recorded");
    assert!(
        matches!(
            result.execution,
            GitPanelExecution::Finished {
                exit: Some(ExecExit::Code { code: 0 }),
                ..
            }
        ),
        "{result:?}"
    );
    assert!(
        matches!(result.after, GitPanelPosition::Known { position: Some(_) }),
        "{result:?}"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("已有 文件.txt")).unwrap(),
        "existing user content\n",
        "initialization preserves existing bytes"
    );
    assert!(
        matches!(
            git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap(),
            GitTreeStatus::Ready { .. }
        ),
        "the initialized repository must be visible immediately"
    );
    assert_eq!(
        CoreStore::lock(fx.workbench.store())
            .unwrap()
            .row_count_for_test("change_batch"),
        0,
        "a user panel action must not create an Agent batch"
    );
    fx.close().await;
}

#[tokio::test]
async fn the_panel_operation_retains_its_intent_result_and_raw_output_in_the_core_store() {
    let fx = Fx::new().await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    let record = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Init)
        .await
        .unwrap();
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    assert_eq!(
        records,
        vec![record.clone()],
        "panel operation history must retain the actual intent and result"
    );
    let reopened = Arc::new(Workbench::new(
        Arc::new(std::sync::Mutex::new(
            CoreStore::open(fx.area.clone()).unwrap().0,
        )),
        crate::workspace::ProtectedDirs::new(
            &fx.repo.area.path().join("synthetic-account"),
            fx.area.root(),
        ),
    ));
    let reloaded = GitPanel::new(
        reopened,
        fx.hub.clone(),
        fx.toolchain.clone(),
        fx.blobs.clone(),
        fx.writes.clone(),
    );
    assert_eq!(
        reloaded.records(&fx.workspace_id).unwrap(),
        records,
        "records survive a separate core-store connection"
    );
    assert_eq!(record.before, None);
    let result = record.result.unwrap();
    assert!(result.ended_at >= record.started_at);
    let stdout: Vec<_> = result
        .output
        .into_iter()
        .filter(|chunk| chunk.stream == durio_protocol::supervisor::OutputStream::Stdout)
        .flat_map(|chunk| chunk.data)
        .collect();
    assert!(
        String::from_utf8(stdout)
            .unwrap()
            .contains("Initialized empty Git repository")
    );
    fx.close().await;
}

#[tokio::test]
async fn an_unwritable_intent_refuses_the_command_without_creating_a_repository() {
    let fx = Fx::new().await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    fx.repo.write("user.txt", "must remain untouched\n");
    CoreStore::lock(fx.workbench.store())
        .unwrap()
        .inject_failure_for_test("PRAGMA query_only = ON;");
    let refused = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Init)
        .await;
    assert!(
        refused.is_err(),
        "an intent that cannot be saved must prevent dispatch: {refused:?}"
    );
    assert!(
        !fx.repo.root.join(".git").exists(),
        "there must be no repository side effect without an intent"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("user.txt")).unwrap(),
        "must remain untouched\n"
    );
    fx.close().await;
}

#[tokio::test]
async fn whole_file_staging_uses_literal_paths_and_preserves_other_partial_index_entries() {
    let fx = Fx::new().await;
    fx.repo.write("partial.txt", "HEAD content\n");
    fx.repo.write("neighbor.txt", "neighbor HEAD\n");
    fx.repo.commit();
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    fx.repo.write("partial.txt", "externally staged content\n");
    fx.repo.git(&["add", "--", "partial.txt"]);
    fx.repo.write("partial.txt", "remaining disk content\n");
    let index = std::fs::read(fx.repo.root.join(".git/index")).unwrap();
    for _ in 0..2 {
        assert!(matches!(
            git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap(),
            GitTreeStatus::Ready { .. }
        ));
        assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    }
    assert_eq!(
        std::fs::read(fx.repo.root.join(".git/index")).unwrap(),
        index,
        "showing and refreshing the panel must preserve an external partial index exactly"
    );
    fx.repo.write("neighbor.txt", "neighbor unstaged\n");
    for path in [
        "-leading.txt",
        "空 白.txt",
        "*.txt",
        ":(glob)*",
        "x; touch injected",
    ] {
        fx.repo.write(path, "chosen disk bytes\n");
        let record = fx
            .perform(GitPanelAction::Stage { path: path.into() })
            .await;
        assert!(
            !record.result.as_ref().unwrap().moved_files,
            "staging keeps every working file as it is"
        );
        assert_eq!(
            fx.repo.git(&["show", &format!(":{path}")]),
            "chosen disk bytes"
        );
        assert_eq!(
            record
                .before
                .as_ref()
                .and_then(|before| before.head.as_deref()),
            Some(head.as_str())
        );
        assert!(
            matches!(record.result.unwrap().after, GitPanelPosition::Known { position: Some(ref after) }
            if after.head.as_deref() == Some(head.as_str()))
        );
        assert_eq!(
            fx.repo.git(&["show", ":partial.txt"]),
            "externally staged content",
            "an explicit action on another path must not restage a partial file"
        );
        assert_eq!(
            fx.repo.git(&["show", ":neighbor.txt"]),
            "neighbor HEAD",
            "literal path selection cannot expand to neighboring files"
        );
        fx.perform(GitPanelAction::Unstage { path: path.into() })
            .await;
        assert!(
            !fx.repo
                .command_at(
                    &fx.repo.root,
                    &[
                        "--literal-pathspecs",
                        "ls-files",
                        "--error-unmatch",
                        "--",
                        path
                    ]
                )
                .status
                .success(),
            "unstaging an added path removes only its index entry"
        );
        assert_eq!(
            std::fs::read_to_string(fx.repo.root.join(path)).unwrap(),
            "chosen disk bytes\n"
        );
    }
    assert!(
        !fx.repo.root.join("injected").exists(),
        "file names must not become shell commands"
    );
    fx.perform(GitPanelAction::Stage {
        path: "partial.txt".into(),
    })
    .await;
    assert_eq!(
        fx.repo.git(&["show", ":partial.txt"]),
        "remaining disk content",
        "explicitly checking a partial file stages its complete disk version"
    );
    fx.perform(GitPanelAction::Unstage {
        path: "partial.txt".into(),
    })
    .await;
    assert_eq!(fx.repo.git(&["show", ":partial.txt"]), "HEAD content");
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("partial.txt")).unwrap(),
        "remaining disk content\n"
    );
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        CoreStore::lock(fx.workbench.store())
            .unwrap()
            .row_count_for_test("change_batch"),
        0
    );
    fx.close().await;
}

#[tokio::test]
async fn unstaging_handles_unborn_heads_and_deletions_without_changing_working_files() {
    let fx = Fx::new().await;
    fx.repo.write("first", "first content\n");
    fx.perform(GitPanelAction::Stage {
        path: "first".into(),
    })
    .await;
    assert_eq!(fx.repo.git(&["show", ":first"]), "first content");
    fx.perform(GitPanelAction::Unstage {
        path: "first".into(),
    })
    .await;
    assert_eq!(
        fx.repo.git(&["ls-files"]),
        "",
        "an unborn branch can unstage its first file"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("first")).unwrap(),
        "first content\n"
    );
    fx.repo.commit();
    std::fs::remove_file(fx.repo.root.join("first")).unwrap();
    fx.perform(GitPanelAction::Stage {
        path: "first".into(),
    })
    .await;
    assert_eq!(fx.repo.git(&["ls-files"]), "");
    fx.perform(GitPanelAction::Unstage {
        path: "first".into(),
    })
    .await;
    assert_eq!(fx.repo.git(&["show", ":first"]), "first content");
    assert!(
        !fx.repo.root.join("first").exists(),
        "unstaging a deletion must not restore the working file"
    );
    fx.close().await;
}

#[tokio::test]
async fn staging_a_rename_updates_both_paths_without_staging_its_neighbor() {
    let fx = Fx::new().await;
    fx.repo.write("before", "the renamed content\n");
    fx.repo.write("neighbor", "neighbor original\n");
    fx.repo.commit();
    std::fs::rename(fx.repo.root.join("before"), fx.repo.root.join("after")).unwrap();
    fx.repo.write("neighbor", "neighbor still unstaged\n");
    fx.perform(GitPanelAction::Stage {
        path: "after".into(),
    })
    .await;
    assert_eq!(
        fx.repo.git(&["ls-files", "--", "before"]),
        "",
        "staging the displayed rename must remove its old index path"
    );
    assert_eq!(fx.repo.git(&["show", ":after"]), "the renamed content");
    assert_eq!(fx.repo.git(&["show", ":neighbor"]), "neighbor original");
    assert_eq!(
        fx.repo.git(&["diff", "--cached", "--name-status"]),
        "R100\tbefore\tafter"
    );
    fx.close().await;
}

#[tokio::test]
async fn unstaging_a_rename_restores_both_index_paths_and_keeps_the_working_rename() {
    let fx = Fx::new().await;
    fx.repo.write("before", "the renamed content\n");
    fx.repo.commit();
    fx.repo.git(&["mv", "--", "before", "after"]);
    fx.perform(GitPanelAction::Unstage {
        path: "after".into(),
    })
    .await;
    assert_eq!(
        fx.repo.git(&["ls-files", "--", "before"]),
        "before",
        "unstaging the displayed rename must restore its old index path"
    );
    assert_eq!(fx.repo.git(&["diff", "--cached", "--name-only"]), "");
    assert!(!fx.repo.root.join("before").exists());
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("after")).unwrap(),
        "the renamed content\n"
    );
    fx.close().await;
}

#[tokio::test]
async fn repository_filters_run_only_inside_the_boundary_and_failures_keep_raw_output_and_index() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new().await;
    fx.repo.write("guarded", "HEAD file\n");
    fx.repo.write(".gitattributes", "guarded filter=probe\n");
    fx.repo.commit();
    let private = fx.repo.area.path().join("synthetic-account/credential");
    let outside = fx.repo.area.path().join("outside-workspace");
    std::fs::write(&private, "SYNTHETIC_ACCOUNT_CONTENT").unwrap();
    std::fs::write(&outside, "outside unchanged").unwrap();
    let filter = fx.repo.root.join(".git/probe-filter");
    std::fs::write(
        &filter,
        format!(
            r#"#!/bin/sh
printf entered > inside-marker
printf 'MODE:%s:%s:%s\n' "$GIT_TERMINAL_PROMPT" "$GIT_EDITOR" "$GIT_SEQUENCE_EDITOR" >&2
if cat '{}' >&2; then exit 91; else printf 'PRIVATE_BLOCKED\n' >&2; fi
if printf changed > '{}'; then exit 92; else printf 'OUTSIDE_BLOCKED\n' >&2; fi
printf '\377' >&2
cat
"#,
            private.display(),
            outside.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&filter, std::fs::Permissions::from_mode(0o755)).unwrap();
    fx.repo
        .git(&["config", "filter.probe.clean", filter.to_str().unwrap()]);
    fx.repo.git(&["config", "filter.probe.required", "true"]);
    fx.repo.write("guarded", "new disk file\n");
    git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap();
    assert!(
        !fx.repo.root.join("inside-marker").exists(),
        "reading the panel must never run filters"
    );
    let record = fx
        .perform(GitPanelAction::Stage {
            path: "guarded".into(),
        })
        .await;
    assert!(
        fx.repo.root.join("inside-marker").exists(),
        "the real Git command must execute its configured filter"
    );
    assert_eq!(
        std::fs::read_to_string(&outside).unwrap(),
        "outside unchanged"
    );
    let output: Vec<_> = record
        .result
        .unwrap()
        .output
        .into_iter()
        .flat_map(|chunk| chunk.data)
        .collect();
    let text = String::from_utf8_lossy(&output);
    for expected in [
        "MODE:0:/usr/bin/true:/usr/bin/true",
        "PRIVATE_BLOCKED",
        "OUTSIDE_BLOCKED",
    ] {
        assert!(text.contains(expected), "missing {expected} from {text:?}");
    }
    assert!(!text.contains("SYNTHETIC_ACCOUNT_CONTENT"));
    assert!(
        output.contains(&255),
        "non-UTF8 output must be retained as original bytes"
    );
    assert_eq!(fx.repo.git(&["show", ":guarded"]), "new disk file");
    std::fs::write(
        &filter,
        "#!/bin/sh\nprintf 'FILTER_REJECTED\\n\\377' >&2\nexit 23\n",
    )
    .unwrap();
    fx.repo.write("guarded", "not staged after failure\n");
    let failure = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Stage {
                path: "guarded".into(),
            },
        )
        .await
        .unwrap();
    assert!(matches!(&failure.result.as_ref().unwrap().execution,
        GitPanelExecution::Finished { exit: Some(ExecExit::Code { code }), .. } if *code != 0));
    let result = failure.result.as_ref().unwrap();
    let bytes: Vec<_> = result
        .output
        .iter()
        .flat_map(|chunk| chunk.data.iter().copied())
        .collect();
    assert!(String::from_utf8_lossy(&bytes).contains("FILTER_REJECTED"));
    assert!(bytes.contains(&255));
    assert_eq!(
        fx.repo.git(&["show", ":guarded"]),
        "new disk file",
        "Git failure must preserve the previous index"
    );
    assert_eq!(
        fx.panel.records(&fx.workspace_id).unwrap().last(),
        Some(&failure),
        "failure and raw bytes must survive record reads"
    );
    fx.close().await;
}

#[tokio::test]
async fn confirmed_discard_restores_index_or_deletes_only_the_selected_untracked_file() {
    use durio_protocol::git_panel::GitDiscardEffect;
    let fx = Fx::new().await;
    fx.repo.write("tracked", "HEAD bytes\n");
    fx.repo.commit();
    fx.repo.write("tracked", "staged bytes\n");
    fx.repo.git(&["add", "--", "tracked"]);
    fx.repo.write("tracked", "unstaged bytes to discard\n");
    let index = std::fs::read(fx.repo.root.join(".git/index")).unwrap();
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "tracked")
        .expect("the user must see a read-only description before discarding");
    assert_eq!(preview.path, "tracked");
    assert_eq!(preview.effect, GitDiscardEffect::RestoreIndex);
    assert_eq!(
        std::fs::read(fx.repo.root.join(".git/index")).unwrap(),
        index,
        "previewing or cancelling a discard cannot change the index"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("tracked")).unwrap(),
        "unstaged bytes to discard\n",
        "previewing or cancelling a discard cannot change working content"
    );
    fx.perform(GitPanelAction::Discard {
        path: preview.path,
        confirmation: preview.confirmation,
    })
    .await;
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("tracked")).unwrap(),
        "staged bytes\n",
        "discard restores the index version, including external partial staging"
    );
    assert_eq!(fx.repo.git(&["show", ":tracked"]), "staged bytes");
    assert_eq!(fx.repo.git(&["show", "HEAD:tracked"]), "HEAD bytes");
    fx.repo.write("-新 空白.txt", "untracked content\n");
    fx.repo.write("neighbor.txt", "neighbor must remain\n");
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "-新 空白.txt")
        .unwrap();
    assert_eq!(
        preview.effect,
        GitDiscardEffect::DeleteFile { renamed_from: None }
    );
    fx.perform(GitPanelAction::Discard {
        path: preview.path,
        confirmation: preview.confirmation,
    })
    .await;
    assert!(
        !fx.repo.root.join("-新 空白.txt").exists(),
        "confirmed discard removes the selected untracked file"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("neighbor.txt")).unwrap(),
        "neighbor must remain\n"
    );
    assert_eq!(fx.repo.git(&["show", ":tracked"]), "staged bytes");
    assert_eq!(
        CoreStore::lock(fx.workbench.store())
            .unwrap()
            .row_count_for_test("change_batch"),
        0
    );
    fx.close().await;
}

pub(super) fn refusal(result: Result<GitPanelRecord, String>) -> String {
    match result {
        Err(detail) => detail,
        Ok(record) => match record.result.map(|result| result.execution) {
            Some(GitPanelExecution::NotStarted { detail }) => detail,
            other => panic!("the requested operation must be refused, got {other:?}"),
        },
    }
}

#[tokio::test]
async fn execution_prechecks_refuse_unchecked_isolation_or_changed_toolchains() {
    let unchecked = Fx::checked(false).await;
    std::fs::remove_dir_all(unchecked.repo.root.join(".git")).unwrap();
    let reason = refusal(
        unchecked
            .panel
            .perform(&unchecked.workspace_id, GitPanelAction::Init)
            .await,
    );
    assert!(reason.contains("隔离自检"), "{reason}");
    assert!(!unchecked.repo.root.join(".git").exists());
    recorded_as_not_started(&unchecked, "隔离自检");
    unchecked.close().await;

    let changed = Fx::new().await;
    std::fs::remove_dir_all(changed.repo.root.join(".git")).unwrap();
    let node = changed
        .tools
        .path()
        .join("brew/Cellar/node/26.1.0/bin/node");
    std::fs::rename(&node, node.with_file_name("old-node")).unwrap();
    std::fs::write(&node, "replaced executable").unwrap();
    let reason = refusal(
        changed
            .panel
            .perform(&changed.workspace_id, GitPanelAction::Init)
            .await,
    );
    assert!(reason.contains("工具链"), "{reason}");
    assert!(!changed.repo.root.join(".git").exists());
    recorded_as_not_started(&changed, "工具链");
    changed.close().await;
}

/// 票 102：用户已发起、因环境前提没能运行的操作在「操作记录」里留一条「未启动」及原因。
fn recorded_as_not_started(fx: &Fx, reason: &str) {
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    let [record] = records.as_slice() else {
        panic!(
            "an operation refused for an unmet execution precondition is recorded once: {records:?}"
        );
    };
    assert_eq!(record.action, GitPanelAction::Init);
    match record.result.as_ref().map(|result| &result.execution) {
        Some(GitPanelExecution::NotStarted { detail }) => {
            assert!(detail.contains(reason), "{detail}")
        }
        other => panic!("the record says git did not start: {other:?}"),
    }
}

#[tokio::test]
async fn obsolete_workspace_ids_and_replaced_roots_are_not_written() {
    let fx = Fx::new().await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    assert!(
        refusal(
            fx.panel
                .perform("obsolete-workspace", GitPanelAction::Init)
                .await
        )
        .contains("Workspace")
    );
    assert!(!fx.repo.root.join(".git").exists());
    std::fs::rename(
        &fx.repo.root,
        fx.repo.area.path().join("registered-original"),
    )
    .unwrap();
    std::fs::create_dir(&fx.repo.root).unwrap();
    let reason = refusal(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Init)
            .await,
    );
    assert!(reason.contains("Workspace"), "{reason}");
    assert!(
        !fx.repo.root.join(".git").exists(),
        "a replacement directory must not receive the old Workspace action"
    );
    fx.close().await;
}

#[tokio::test]
async fn a_short_index_gives_the_discard_preview_the_status_read_reason() {
    let fx = Fx::new().await;
    fx.repo.write("tracked", "HEAD\n");
    fx.repo.commit();
    fx.repo.write("tracked", "unstaged\n");
    // 票 106 的原生验收：原地覆写成 17 字节的无效内容，文件仍在。
    std::fs::write(fx.repo.root.join(".git/index"), b"not a git index\n\n").unwrap();
    let GitTreeStatus::Failed { detail } = git_read::tree_status(&fx.repo.root) else {
        panic!("an invalid index must fail the status read");
    };
    let error = fx
        .panel
        .preview_discard(&fx.workspace_id, "tracked")
        .unwrap_err();
    assert!(
        !error.contains("no longer exists") && error.contains(&detail),
        "the discard preview must give the status read's reason for the same index: {error} / {detail}"
    );
    fx.close().await;
}

#[tokio::test]
async fn discard_confirmation_is_bound_to_disk_and_index_versions() {
    let fx = Fx::new().await;
    fx.repo.write("tracked", "HEAD\n");
    fx.repo.commit();
    fx.repo.write("tracked", "previewed disk\n");
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "tracked")
        .unwrap();
    fx.repo.write("tracked", "newer disk\n");
    let result = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Discard {
                path: preview.path,
                confirmation: preview.confirmation,
            },
        )
        .await;
    assert!(refusal(result).contains("变化"));
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("tracked")).unwrap(),
        "newer disk\n"
    );
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "tracked")
        .unwrap();
    fx.repo.write("tracked", "new index\n");
    fx.repo.git(&["add", "--", "tracked"]);
    fx.repo.write("tracked", "newer disk\n");
    let result = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Discard {
                path: preview.path,
                confirmation: preview.confirmation,
            },
        )
        .await;
    assert!(refusal(result).contains("变化"));
    assert_eq!(fx.repo.git(&["show", ":tracked"]), "new index");
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("tracked")).unwrap(),
        "newer disk\n"
    );
    let result = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Discard {
                path: "tracked".into(),
                confirmation: "not-confirmed".into(),
            },
        )
        .await;
    assert!(refusal(result).contains("重新确认"));
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "rejected confirmations never dispatch a Git operation"
    );
    fx.close().await;
}

#[tokio::test]
async fn untracked_symlink_discard_preserves_its_target_and_rename_loss_is_explicit() {
    use durio_protocol::git_panel::GitDiscardEffect;
    let fx = Fx::new().await;
    let outside = fx.repo.area.path().join("outside-target");
    std::fs::write(&outside, "outside bytes").unwrap();
    std::os::unix::fs::symlink(&outside, fx.repo.root.join("link")).unwrap();
    let preview = fx.panel.preview_discard(&fx.workspace_id, "link").unwrap();
    fx.perform(GitPanelAction::Discard {
        path: preview.path,
        confirmation: preview.confirmation,
    })
    .await;
    assert!(std::fs::symlink_metadata(fx.repo.root.join("link")).is_err());
    assert_eq!(std::fs::read_to_string(outside).unwrap(), "outside bytes");
    fx.repo.write("before", "rename content\n");
    fx.repo.commit();
    std::fs::rename(fx.repo.root.join("before"), fx.repo.root.join("after")).unwrap();
    let preview = fx.panel.preview_discard(&fx.workspace_id, "after").unwrap();
    assert_eq!(
        preview.effect,
        GitDiscardEffect::DeleteFile {
            renamed_from: Some("before".into())
        }
    );
    fx.perform(GitPanelAction::Discard {
        path: preview.path,
        confirmation: preview.confirmation,
    })
    .await;
    assert!(!fx.repo.root.join("after").exists());
    assert!(
        !fx.repo.root.join("before").exists(),
        "the old path remains a separately visible deletion as disclosed"
    );
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "before")
        .unwrap();
    assert_eq!(preview.effect, GitDiscardEffect::RestoreIndex);
    fx.perform(GitPanelAction::Discard {
        path: preview.path,
        confirmation: preview.confirmation,
    })
    .await;
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("before")).unwrap(),
        "rename content\n"
    );
    fx.close().await;
}

#[tokio::test]
async fn a_result_record_failure_keeps_the_intent_unknown_and_never_reports_success() {
    for database_failure in [true, false] {
        let fx = Fx::new().await;
        std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
        if database_failure {
            CoreStore::lock(fx.workbench.store()).unwrap().inject_failure_for_test(
                "CREATE TEMP TRIGGER cannot_record_git_result BEFORE UPDATE OF result_blob ON git_panel_operation BEGIN SELECT RAISE(ABORT, 'fixture result unavailable'); END;"
            );
        } else {
            fx.blobs.fail_puts_containing_for_test("\"execution\"");
        }
        let result = fx
            .panel
            .perform(&fx.workspace_id, GitPanelAction::Init)
            .await;
        let detail = result.expect_err("a missing result must never be returned as success");
        assert!(detail.contains("结果没能记下"), "{detail}");
        assert!(
            fx.repo.root.join(".git").exists(),
            "a result-write fault cannot pretend the command never happened"
        );
        let records = fx.panel.records(&fx.workspace_id).unwrap();
        assert_eq!(records.len(), 1);
        assert!(
            records[0].result.is_none(),
            "the persisted intent must remain explicitly unresolved"
        );
        fx.close().await;
    }
}

fn gated_stage(fx: &Fx) {
    use std::os::unix::fs::PermissionsExt;
    fx.repo.write("file", "original\n");
    fx.repo.write(".gitattributes", "file filter=gate\n");
    fx.repo.commit();
    fx.repo.write("file", "new working bytes\n");
    let filter = fx.repo.root.join(".git/gated-filter");
    std::fs::write(
        &filter,
        r#"#!/bin/sh
printf 'gate entered\n' >&2
printf started > gate-started
count=0
while [ "$count" -lt 500 ]; do
  if [ -e gate-release ]; then cat; exit 0; fi
  count=$((count + 1))
  /bin/sleep 0.01
done
printf 'fixture gate expired\n' >&2
exit 93
"#,
    )
    .unwrap();
    std::fs::set_permissions(&filter, std::fs::Permissions::from_mode(0o755)).unwrap();
    fx.repo
        .git(&["config", "filter.gate.clean", filter.to_str().unwrap()]);
    fx.repo.git(&["config", "filter.gate.required", "true"]);
}

async fn entered_gate(fx: &Fx) {
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while !fx.repo.root.join("gate-started").exists() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect(
        "fixture setup must observe a real running Git filter; a timeout is not behavioral RED",
    );
}

#[tokio::test]
async fn cancelling_the_caller_still_records_the_actual_supervised_operation_outcome() {
    let fx = Fx::new().await;
    gated_stage(&fx);
    let panel = fx.panel.clone();
    let id = fx.workspace_id.clone();
    let caller = tokio::spawn(async move {
        panel
            .perform(
                &id,
                GitPanelAction::Stage {
                    path: "file".into(),
                },
            )
            .await
    });
    entered_gate(&fx).await;
    assert_eq!(
        fx.panel.records(&fx.workspace_id).unwrap().len(),
        1,
        "the running command already has a durable intent"
    );
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    fx.repo.write("gate-release", "release\n");
    fx.hub.close();
    let supervision = fx.hub.wait_completion().await;
    let completion = fx.panel.wait_completion().await;
    let records = fx.panel.records(&fx.workspace_id).unwrap();
    assert!(supervision.problems().is_empty(), "{supervision:?}");
    assert!(completion.is_empty(), "{completion:?}");
    assert!(
        records[0].result.is_some(),
        "after the real supervisor has been collected, cancelling the caller must not strand its operation intent"
    );
    assert!(
        !matches!(
            records[0].result.as_ref().unwrap().execution,
            GitPanelExecution::NotStarted { .. }
        ),
        "the fixture proved that the Git filter had already run"
    );
}

#[tokio::test]
async fn unrecorded_panel_results_are_reported_before_orderly_shutdown() {
    let fx = Fx::new().await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    fx.blobs.fail_puts_containing_for_test("\"execution\"");
    assert!(
        fx.panel
            .perform(&fx.workspace_id, GitPanelAction::Init)
            .await
            .is_err()
    );
    fx.blobs
        .fail_puts_containing_for_test("__fixture_fault_has_recovered__");
    fx.repo.write("followup", "a later successful action\n");
    fx.perform(GitPanelAction::Stage {
        path: "followup".into(),
    })
    .await;
    assert!(
        fx.panel
            .records(&fx.workspace_id)
            .unwrap()
            .iter()
            .any(|record| record.result.is_none()),
        "a later success does not fill the earlier missing result"
    );
    fx.hub.close();
    let supervision = fx.hub.wait_completion().await;
    let problems = fx.panel.wait_completion().await;
    assert!(supervision.problems().is_empty());
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("结果没能记下")),
        "orderly shutdown must retain an unrecorded Git result despite a later successful action: {problems:?}"
    );
}

fn write_after_gate(fx: &Fx, outside: &Path) {
    gated_stage(fx);
    let path = fx.repo.root.join(".git/gated-filter");
    let filter = std::fs::read_to_string(&path).unwrap().replace(
        "then cat; exit 0;",
        &format!(
            "then printf changed > '{}' || exit 81; cat; exit 0;",
            outside.display()
        ),
    );
    std::fs::write(path, filter).unwrap();
}

#[tokio::test]
async fn removing_a_rule_collects_the_panel_command_before_acknowledging_revocation() {
    let fx = Fx::new().await;
    let extra = tempfile::tempdir().unwrap();
    let after = extra.path().join("after-removal");
    let rule = fx.save_rule(extra.path());
    write_after_gate(&fx, &after);
    let panel = fx.panel.clone();
    let workspace_id = fx.workspace_id.clone();
    let operation = tokio::spawn(async move {
        panel
            .perform(
                &workspace_id,
                GitPanelAction::Stage {
                    path: "file".into(),
                },
            )
            .await
    });
    entered_gate(&fx).await;
    fx.remove_rule(rule).await;
    fx.repo.write("gate-release", "release\n");
    let record = operation.await.unwrap().unwrap();
    assert!(
        !after.exists(),
        "after rule removal is acknowledged, a running filter must not retain its revoked write permission: {record:?}"
    );
    assert_eq!(fx.repo.git(&["show", ":file"]), "original");
    assert!(fx.panel.wait_completion().await.is_empty());
    fx.close().await;
}

#[tokio::test]
async fn removing_a_rule_before_the_handshake_is_rechecked_at_the_real_dispatch() {
    let gate = crate::run_manager::GatedSupervisor::new();
    let fx = Fx::configured(true, gate.program()).await;
    let extra = tempfile::tempdir().unwrap();
    let after = extra.path().join("forbidden-marker");
    let rule = fx.save_rule(extra.path());
    write_after_gate(&fx, &after);
    fx.repo.write("gate-release", "release\n");
    let panel = fx.panel.clone();
    let workspace_id = fx.workspace_id.clone();
    let operation = tokio::spawn(async move {
        panel
            .perform(
                &workspace_id,
                GitPanelAction::Stage {
                    path: "file".into(),
                },
            )
            .await
    });
    gate.started().await;
    fx.remove_rule(rule).await;
    gate.open();
    let record = operation.await.unwrap().unwrap();
    assert!(
        !after.exists(),
        "revoked permissions must not cross the dispatch boundary: {record:?}"
    );
    assert_eq!(fx.repo.git(&["show", ":file"]), "original");
    assert!(
        !succeeded(&record),
        "a required filter denied access must report its real failure: {record:?}"
    );
    fx.close().await;
}

#[tokio::test]
async fn quitting_before_the_handshake_refuses_panel_dispatch_without_git_side_effects() {
    let gate = crate::run_manager::GatedSupervisor::new();
    let fx = Fx::configured(true, gate.program()).await;
    std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
    let panel = fx.panel.clone();
    let workspace_id = fx.workspace_id.clone();
    let operation =
        tokio::spawn(async move { panel.perform(&workspace_id, GitPanelAction::Init).await });
    gate.started().await;
    fx.hub.close();
    gate.open();
    assert!(
        operation.await.unwrap().is_err(),
        "a closed host must not admit a late panel command"
    );
    assert!(!fx.repo.root.join(".git").exists());
    assert!(fx.panel.records(&fx.workspace_id).unwrap().is_empty());
    assert!(fx.panel.wait_completion().await.is_empty());
    fx.close().await;
}

fn succeeded(record: &GitPanelRecord) -> bool {
    matches!(
        record.result.as_ref().map(|result| &result.execution),
        Some(GitPanelExecution::Finished {
            exit: Some(ExecExit::Code { code: 0 }),
            ..
        })
    )
}

#[tokio::test]
async fn external_git_metadata_uses_existing_rules_without_automatically_authorizing_new_pointers()
{
    for linked in [false, true] {
        let fx = Fx::new().await;
        let external = GitFixture::new();
        let metadata = if linked {
            external.write("existing", "base\n");
            external.commit();
            std::fs::remove_dir_all(fx.repo.root.join(".git")).unwrap();
            external.git(&[
                "worktree",
                "add",
                "-b",
                "linked",
                fx.repo.root.to_str().unwrap(),
            ]);
            external.root.join(".git")
        } else {
            let metadata = external.root.join("separate");
            fx.repo
                .git(&["init", "--separate-git-dir", metadata.to_str().unwrap()]);
            metadata
        }
        .canonicalize()
        .unwrap();
        fx.repo.write("new-file", "new bytes\n");
        let action = GitPanelAction::Stage {
            path: "new-file".into(),
        };
        let denied = fx
            .panel
            .perform(&fx.workspace_id, action.clone())
            .await
            .unwrap();
        assert!(
            !succeeded(&denied),
            "external metadata is not automatic authority: {denied:?}"
        );
        assert!(fx.repo.git(&["ls-files", "--", "new-file"]).is_empty());
        fx.save_rule(&metadata);
        fx.perform(action.clone()).await;
        assert_eq!(fx.repo.git(&["show", ":new-file"]), "new bytes");
        fx.perform(GitPanelAction::Unstage {
            path: "new-file".into(),
        })
        .await;
        let pointer = fx.repo.root.join(".git");
        let old = std::fs::read_to_string(&pointer).unwrap();
        assert!(
            old.contains(metadata.to_str().unwrap()),
            "fixture must retarget the actual gitdir: {old}"
        );
        let moved = metadata.with_file_name("moved-metadata");
        std::fs::rename(&metadata, &moved).unwrap();
        std::fs::write(
            &pointer,
            old.replace(metadata.to_str().unwrap(), moved.to_str().unwrap()),
        )
        .unwrap();
        let denied = fx.panel.perform(&fx.workspace_id, action).await.unwrap();
        assert!(
            !succeeded(&denied),
            "changing .git must not widen an existing rule: {denied:?}"
        );
        assert!(fx.repo.git(&["ls-files", "--", "new-file"]).is_empty());
        fx.close().await;
    }
}

#[tokio::test]
async fn host_shutdown_reports_a_panel_result_gap_after_the_real_git_side_effect() {
    let data = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    let area = Arc::new(crate::data_area::AppDataArea::acquire(data.path()).unwrap());
    {
        let store = Arc::new(std::sync::Mutex::new(
            CoreStore::open(area.clone()).unwrap().0,
        ));
        registered_toolchain_with_clt(
            tools.path(),
            &area,
            cache.path(),
            &store,
            "/Library/Developer/CommandLineTools".into(),
        )
        .await;
    }
    let crate::host::Launched::Ready(host) = crate::host::Host::start(
        area,
        crate::gateway::GatewayLaunch::development,
        SupervisorLaunch {
            program: supervisor_program(),
            exec_area: cache.path().to_path_buf(),
        },
        crate::model_service::ModelSources::unconfigured(),
        Box::new(|_| {}),
    )
    .await
    .unwrap() else {
        panic!("the synthetic host must start")
    };
    let candidates = [
        (durio_protocol::app::ToolKind::Node, "brew/bin/node"),
        (durio_protocol::app::ToolKind::Npm, "brew/bin/npm"),
    ]
    .map(|(kind, command)| {
        host.toolchain
            .candidate_for_test(kind, &tools.path().join(command))
            .unwrap()
    });
    assert!(matches!(
        host.toolchain.register(&candidates),
        durio_protocol::app::RegisterToolchain::Registered { .. }
    ));
    let OpenWorkspace::Opened { view, .. } = host
        .workbench
        .open(async { Ok(Some(workspace.path().to_path_buf())) })
        .await
    else {
        panic!("the synthetic Workspace must open")
    };
    CoreStore::lock(host.workbench.store()).unwrap().inject_failure_for_test(
        "CREATE TEMP TRIGGER cannot_record_git_result BEFORE UPDATE OF result_blob ON git_panel_operation BEGIN SELECT RAISE(ABORT, 'fixture result unavailable'); END;"
    );
    let refused = host
        .git_panel
        .perform(&view.workspace.id, GitPanelAction::Init)
        .await
        .unwrap_err();
    assert!(
        refused.contains("结果没能记下"),
        "fixture must reach the actual result write: {refused}"
    );
    assert!(
        workspace.path().join(".git").exists(),
        "the command already changed the Workspace"
    );
    let shutdown = host.shutdown().await;
    assert!(
        shutdown
            .problems
            .iter()
            .any(|problem| problem.contains("结果没能记下")),
        "the actual host must not mark this exit clean: {shutdown:?}"
    );
}

#[tokio::test]
async fn repository_fsmonitor_programs_observe_end_of_input_for_noninteractive_panel_commands() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::new().await;
    fx.repo.write("file", "before\n");
    fx.repo.commit();
    fx.repo.write("file", "after\n");
    let hook = fx.repo.root.join(".git/fsmonitor-stdin");
    std::fs::write(
        &hook,
        r#"#!/usr/bin/perl
use strict;
use Fcntl qw(F_GETFL F_SETFL O_NONBLOCK);
my $flags = fcntl(STDIN, F_GETFL, 0);
defined($flags) or die "fixture cannot inspect stdin";
fcntl(STDIN, F_SETFL, $flags | O_NONBLOCK) or die "fixture cannot make stdin nonblocking";
my $read = sysread(STDIN, my $byte, 1);
my $state = defined($read) && $read == 0 ? "EOF" : "OPEN";
open(my $marker, ">", "fsmonitor-observed") or die "fixture cannot write its marker";
print $marker $state;
close($marker);
print STDERR "PANEL_STDIN_$state\n";
print "fixture-token\0/\0";
"#,
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    fx.repo
        .git(&["config", "core.fsmonitor", hook.to_str().unwrap()]);
    fx.repo.git(&["config", "core.fsmonitorHookVersion", "2"]);
    git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap();
    assert!(
        !fx.repo.root.join("fsmonitor-observed").exists(),
        "the readonly status must not run the configured fsmonitor"
    );
    let record = fx
        .perform(GitPanelAction::Stage {
            path: "file".into(),
        })
        .await;
    let bytes: Vec<_> = record
        .result
        .unwrap()
        .output
        .into_iter()
        .flat_map(|chunk| chunk.data)
        .collect();
    let output = String::from_utf8_lossy(&bytes);
    assert!(
        output.contains("PANEL_STDIN_EOF"),
        "a noninteractive panel command must close the input inherited by its fsmonitor: {output}"
    );
    assert!(
        !output.contains("PANEL_STDIN_OPEN"),
        "the repository program must not be left waiting for interactive input: {output}"
    );
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("fsmonitor-observed")).unwrap(),
        "EOF"
    );
    fx.close().await;
}

mod branches;
mod resolution;

/// 票 22／规格 US2：子目录 Workspace 的执行边界够不到上级仓库元数据，面板写操作派发后必然失败（git 128）。宿主先判不可用，
/// 在每个入口给出「打开仓库根」的引导，不登记、不派发；打开仓库根后同样的操作可用（票 96 A1 的既有做法）。
#[tokio::test]
async fn a_subdirectory_workspace_points_every_panel_write_to_the_repository_root() {
    let fx = Fx::in_subdirectory("app").await;
    let to_root = |why: &str| why.contains("打开仓库根");
    fx.repo.write("app/tracked.txt", "base\n");
    fx.repo.write("app/staged.txt", "base\n");
    fx.repo.write("app/conflict.txt", "base\n");
    fx.repo.commit();
    fx.repo.git(&["branch", "topic"]);
    fx.repo.write("app/tracked.txt", "changed\n");
    fx.repo.write("app/staged.txt", "staged\n");
    fx.repo.git(&["add", "app/staged.txt"]);
    fx.repo.write("app/new.txt", "new\n");

    let GitTreeStatus::Ready { repository, .. } =
        git_read::workspace_status(&fx.workbench, &fx.workspace_id).unwrap()
    else {
        panic!("the subdirectory is inside a readable repository");
    };
    assert!(
        repository
            .writes_unavailable
            .as_deref()
            .is_some_and(to_root),
        "file actions and CommitBox say why they are unavailable: {repository:?}"
    );
    let picker = fx.panel.branches(&fx.workspace_id).unwrap().unavailable;
    assert!(
        picker.as_deref().is_some_and(to_root),
        "BranchPicker says why: {picker:?}"
    );
    let preview = fx
        .panel
        .preview_discard(&fx.workspace_id, "tracked.txt")
        .unwrap();
    let head = fx.repo.git(&["rev-parse", "HEAD"]);
    let index = fx.repo.git(&["diff", "--cached", "--name-only"]);
    for action in [
        GitPanelAction::Stage {
            path: "tracked.txt".into(),
        },
        GitPanelAction::Stage {
            path: "new.txt".into(),
        },
        GitPanelAction::Unstage {
            path: "staged.txt".into(),
        },
        GitPanelAction::Discard {
            path: "tracked.txt".into(),
            confirmation: preview.confirmation.clone(),
        },
        GitPanelAction::Commit {
            message: "从子目录提交\n".into(),
        },
        GitPanelAction::CreateBranch {
            name: "from-here".into(),
        },
        GitPanelAction::SwitchBranch {
            name: "topic".into(),
        },
    ] {
        let reason = refusal(fx.panel.perform(&fx.workspace_id, action.clone()).await);
        assert!(to_root(&reason), "{action:?} points to the root: {reason}");
    }
    assert_eq!(fx.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(fx.repo.git(&["diff", "--cached", "--name-only"]), index);
    assert_eq!(fx.repo.git(&["branch", "--show-current"]), "main");
    assert_eq!(
        std::fs::read_to_string(fx.repo.root.join("app/tracked.txt")).unwrap(),
        "changed\n"
    );

    fx.repo.git(&["stash", "-u"]);
    fx.repo.git(&["switch", "-q", "topic"]);
    fx.repo.write("app/conflict.txt", "theirs\n");
    fx.repo.commit();
    fx.repo.git(&["switch", "-q", "main"]);
    fx.repo.write("app/conflict.txt", "ours\n");
    fx.repo.commit();
    assert!(
        !fx.repo
            .command_at(&fx.repo.root, &["merge", "topic"])
            .status
            .success()
    );
    let progress = fx.panel.in_progress(&fx.workspace_id).unwrap();
    assert!(
        progress.abort_unavailable.as_deref().is_some_and(to_root),
        "the operation bar says why aborting is unavailable: {progress:?}"
    );
    for action in [
        GitPanelAction::MarkResolved {
            path: "conflict.txt".into(),
        },
        GitPanelAction::Abort,
    ] {
        let reason = refusal(fx.panel.perform(&fx.workspace_id, action.clone()).await);
        assert!(to_root(&reason), "{action:?} points to the root: {reason}");
    }
    assert!(fx.repo.root.join(".git/MERGE_HEAD").exists());
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "nothing was recorded or dispatched"
    );

    let root = git_read::root_to_open(&fx.workbench, &fx.workspace_id).unwrap();
    let OpenWorkspace::Opened { view, .. } = fx.workbench.open(async { Ok(Some(root)) }).await
    else {
        panic!("the repository root must open");
    };
    let GitTreeStatus::Ready { repository, .. } =
        git_read::workspace_status(&fx.workbench, &view.workspace.id).unwrap()
    else {
        panic!("the repository root is readable");
    };
    assert_eq!(repository.writes_unavailable, None);
    assert_eq!(
        fx.panel
            .in_progress(&view.workspace.id)
            .unwrap()
            .abort_unavailable,
        None
    );
    let aborted = fx
        .panel
        .perform(&view.workspace.id, GitPanelAction::Abort)
        .await
        .unwrap();
    assert!(
        matches!(
            &aborted.result.as_ref().unwrap().execution,
            GitPanelExecution::Finished {
                exit: Some(ExecExit::Code { code: 0 }),
                ..
            }
        ),
        "the same abort runs from the repository root: {aborted:?}"
    );
    fx.close().await;
}
