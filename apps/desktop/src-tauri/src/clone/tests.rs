//! 票 159 接缝 ① 自动化测试：
//! - 非空 v57 → v58 迁移保真、`PRAGMA foreign_key_check` 零异常、旧库逆向链与崩溃恢复（`unknown` 不盲删）；
//! - 仅 CLT `git`、零 Node 登记下的本机 `file://` 裸仓克隆与打开新项目／加入既有项目；
//! - 受控 `init.templateDir` 标记 hook 阳性对照（不加护栏触发、经本命令零触发）＋回读 `.git/config` 证明零持久化 `-c`；
//! - 含子模块仓库不自动递归检出子模块；
//! - 全部 URL／协议／凭据／裸路径／`file://` 禁区／文件夹名／`ProtectedDirs`／非空目标拒绝；
//! - 流式 stderr 跨 chunk 边界已知秘密脱敏；
//! - 取消克隆（含独立进程组顽固后代收束、`killpg == ESRCH`、取消 vs 发布双方向交错、应用退出收束）；
//! - 预存在空目录正常落位／变非空拒覆／异身份拒覆、暂存目录外部替换／外来内容／未确认收束拒盲删；
//! - 发布成功但登记失败（克隆期间目标项目被归档）保留磁盘仓库，仅重试登记（原项目恢复或改新项目）成功。

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_platform::{Identified, Platform};
use durio_protocol::app::OpenWorkspace;
use durio_protocol::clone::{
    CancelCloneOutcome, CloneGitReadiness, ClonePlacement, CloneProgressEvent, CloneRefusal,
    CloneRequest, CloneStatus, RetryCloneRegistrationOutcome, StartCloneOutcome,
};

use super::validate::{
    GIT_CLONE_GUARDRAIL_CONFIGS, build_git_clone_args, validate_clone_url, validate_folder_name,
};
use super::{CloneDeps, CloneService};
use crate::data_area::AppDataArea;
use crate::lifecycle::Lifecycle;
use crate::redact::KnownSecrets;
use crate::run_manager::UiEvent;
use crate::store::{CoreStore, NewCloneOperation, SCHEMA_VERSION};
use crate::toolchain::{Locations, LoginShell, Toolchain};
use crate::workspace::{ProtectedDirs, Workbench};

const CLT_ROOT: &str = "/Library/Developer/CommandLineTools";
const CLT_GIT: &str = "/Library/Developer/CommandLineTools/usr/bin/git";

struct CloneFixture {
    _root: tempfile::TempDir,
    root_path: PathBuf,
    home: PathBuf,
    parent_dir: PathBuf,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    workbench: Arc<Workbench>,
    toolchain: Arc<Toolchain>,
    secrets: KnownSecrets,
    _lifecycle: Arc<Lifecycle>,
    events: Arc<Mutex<Vec<CloneProgressEvent>>>,
    service: Arc<CloneService>,
}

impl CloneFixture {
    fn new() -> Self {
        Self::with_clt(PathBuf::from(CLT_ROOT))
    }

    fn with_clt(clt: PathBuf) -> Self {
        let root = tempfile::tempdir().unwrap();
        let root_path = root.path().canonicalize().unwrap();
        let data_dir = root_path.join("app-data");
        let home = root_path.join("synthetic-home");
        let parent_dir = root_path.join("projects");
        let exec_home = root_path.join("exec-home");
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&parent_dir).unwrap();
        std::fs::create_dir_all(&exec_home).unwrap();

        let area = Arc::new(AppDataArea::acquire(&data_dir).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
        let protected = ProtectedDirs::new(&home, area.root());
        let workbench = Arc::new(Workbench::new(store.clone(), protected));
        let locations = Locations {
            home: home.clone(),
            homebrew: root_path.join("no-homebrew"),
            command_line_tools: clt,
            bundled_node: root_path.join("no-node/bin/node"),
            control: vec![area.root().to_path_buf(), home.join("Library/Keychains")],
            temp_roots: vec![PathBuf::from("/private/tmp")],
            exec_home,
            login_shell: LoginShell {
                program: Err("test".into()),
                timeout: Duration::from_secs(1),
            },
        };
        let toolchain = Arc::new(Toolchain::new(store.clone(), locations));
        let secrets = area.logs().secrets.clone();
        let lifecycle = Arc::new(Lifecycle::default());
        let events: Arc<Mutex<Vec<CloneProgressEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let events_sink = events.clone();
        let service = CloneService::new(CloneDeps {
            store: store.clone(),
            workbench: workbench.clone(),
            toolchain: toolchain.clone(),
            known_secrets: secrets.clone(),
            lifecycle: lifecycle.clone(),
            notify: Arc::new(move |ev| {
                if let UiEvent::CloneProgress(progress) = ev {
                    events_sink.lock().unwrap().push(*progress);
                }
            }),
            home: home.clone(),
        });
        Self {
            _root: root,
            root_path,
            home,
            parent_dir,
            area,
            store,
            workbench,
            toolchain,
            secrets,
            _lifecycle: lifecycle,
            events,
            service,
        }
    }

    /// 创建真实本机 bare Git 仓库（含初始提交），返回其路径与 `file://` URL。
    fn create_bare_repo(&self, name: &str, files: &[(&str, &str)]) -> (PathBuf, String) {
        let bare = self.root_path.join("remotes").join(format!("{name}.git"));
        let seed = self.root_path.join("seeds").join(name);
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&seed).unwrap();
        run_git(&bare, &["init", "--bare", "-b", "main"], &self.root_path);
        run_git(&seed, &["init", "-b", "main"], &self.root_path);
        run_git(&seed, &["config", "user.name", "Fixture"], &self.root_path);
        run_git(
            &seed,
            &["config", "user.email", "fixture@example.invalid"],
            &self.root_path,
        );
        for (rel, body) in files {
            let p = seed.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(p, body).unwrap();
        }
        run_git(&seed, &["add", "."], &self.root_path);
        run_git(&seed, &["commit", "-m", "initial commit"], &self.root_path);
        run_git(
            &seed,
            &["push", bare.to_str().unwrap(), "HEAD:refs/heads/main"],
            &self.root_path,
        );
        run_git(
            &bare,
            &["symbolic-ref", "HEAD", "refs/heads/main"],
            &self.root_path,
        );
        let url = file_url(&bare);
        (bare, url)
    }

    fn write_script(&self, name: &str, body: &str) -> PathBuf {
        let script = self.root_path.join("scripts").join(name);
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn staging_entries(&self) -> Vec<String> {
        std::fs::read_dir(&self.parent_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".durio-clone-"))
            .collect()
    }
}

fn run_git(cwd: &Path, args: &[&str], clean_home: &Path) -> String {
    let mut cmd = Command::new(CLT_GIT);
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let out = cmd
        .current_dir(cwd)
        .args(args)
        .env("HOME", clean_home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", clean_home.join("empty-gitconfig"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "maintenance.auto")
        .env("GIT_CONFIG_VALUE_0", "false")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed in {}: {}",
        cwd.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn file_url(path: &Path) -> String {
    let raw = path.to_str().unwrap();
    let encoded: String = raw
        .bytes()
        .map(|b| match b {
            b' ' => "%20".to_owned(),
            _ => (b as char).to_string(),
        })
        .collect();
    format!("file://{encoded}")
}

fn dir_identity(path: &Path) -> durio_platform::DirectoryIdentity {
    let meta = std::fs::symlink_metadata(path).unwrap();
    match durio_platform::current()
        .directory_identity(path, &meta)
        .unwrap()
    {
        Identified::Directory(id) => id,
        other => panic!(
            "expected APFS/HFS identity for {}, got {other:?}",
            path.display()
        ),
    }
}

/// AC1：非空 v57 核心库升级到 v58 后旧数据完好、`PRAGMA foreign_key_check` 零异常、逆向辅助链通过，
/// 且崩溃重启能识别未收束 `clone_operation` 并标为 `unknown`、如实披露暂存目录是否存在且绝不自动盲删。
#[test]
fn v57_to_v58_migration_preserves_data_and_crash_recovery_marks_unfinished_unknown_without_blind_delete()
 {
    let fx = CloneFixture::new();
    let existing_ws_dir = fx.parent_dir.join("existing-ws");
    std::fs::create_dir(&existing_ws_dir).unwrap();
    {
        let mut store = fx.store.lock().unwrap();
        store
            .register_workspace(existing_ws_dir.to_str().unwrap())
            .unwrap();
        store
            .save_global_instructions("Keep v57 global instruction", true)
            .unwrap();
        // 模拟停在 v57 的非空核心库（撤去 v58 的 clone_operation 并重置 user_version = 57）。
        store.revert_clone_operations_for_test();
        store.inject_failure_for_test("PRAGMA user_version = 57;");
    }

    let (mut reopened, startup) = CoreStore::open(fx.area.clone()).unwrap();
    const { assert!(SCHEMA_VERSION >= 58) };
    assert_eq!(reopened.schema_version_for_test(), SCHEMA_VERSION);
    assert!(
        matches!(
            startup,
            durio_protocol::app::StoreStartup::Ready {
                schema: durio_protocol::app::SchemaChange::Upgraded {
                    from: 57,
                    to,
                    ..
                },
                ..
            } if to == SCHEMA_VERSION
        ),
        "expected v57->latest upgrade: {startup:?}"
    );
    assert_eq!(
        reopened.global_instructions().unwrap().content,
        "Keep v57 global instruction"
    );
    assert_eq!(reopened.workspaces().unwrap().len(), 1);
    assert_eq!(
        reopened.foreign_key_violations_for_test(),
        Vec::<String>::new(),
        "PRAGMA foreign_key_check must return 0 violations after v57 -> v58 migration"
    );
    assert_eq!(reopened.row_count_for_test("clone_operation"), 0);

    // 模拟崩溃前留下的三条记录：
    // 1) cloning 且暂存目录仍在磁盘（含文件）；
    // 2) pending 且暂存目录已不存在；
    // 3) published 且已落盘等待重试登记（ended_at IS NOT NULL），不得被误改为 unknown。
    let parent_id = dir_identity(&fx.parent_dir);
    let surviving_staging = fx.parent_dir.join(".durio-clone-crash-1.partial");
    std::fs::create_dir(&surviving_staging).unwrap();
    std::fs::write(surviving_staging.join("partial.txt"), "keep-for-inspection").unwrap();
    let surviving_id = dir_identity(&surviving_staging);

    let gone_staging = fx.parent_dir.join(".durio-clone-crash-2.partial");
    std::fs::create_dir(&gone_staging).unwrap();
    let gone_id = dir_identity(&gone_staging);
    std::fs::remove_dir(&gone_staging).unwrap();

    let published_target = fx.parent_dir.join("already-published");
    std::fs::create_dir(&published_target).unwrap();
    let published_id = dir_identity(&published_target);

    reopened
        .begin_clone_operation(&NewCloneOperation {
            id: "op-crash-retained",
            source_url: "https://example.invalid/org/one.git",
            parent_path: fx.parent_dir.to_str().unwrap(),
            parent_identity: parent_id,
            folder_name: "one",
            staging_path: surviving_staging.to_str().unwrap(),
            staging_identity: surviving_id,
            target_path: fx.parent_dir.join("one").to_str().unwrap(),
            placement: &ClonePlacement::NewProject,
            started_at: 100,
        })
        .unwrap();
    reopened.mark_clone_cloning("op-crash-retained").unwrap();

    reopened
        .begin_clone_operation(&NewCloneOperation {
            id: "op-crash-gone",
            source_url: "https://example.invalid/org/two.git",
            parent_path: fx.parent_dir.to_str().unwrap(),
            parent_identity: parent_id,
            folder_name: "two",
            staging_path: gone_staging.to_str().unwrap(),
            staging_identity: gone_id,
            target_path: fx.parent_dir.join("two").to_str().unwrap(),
            placement: &ClonePlacement::NewProject,
            started_at: 101,
        })
        .unwrap();

    reopened
        .begin_clone_operation(&NewCloneOperation {
            id: "op-settled-published",
            source_url: "https://example.invalid/org/three.git",
            parent_path: fx.parent_dir.to_str().unwrap(),
            parent_identity: parent_id,
            folder_name: "already-published",
            staging_path: fx
                .parent_dir
                .join(".durio-clone-3.partial")
                .to_str()
                .unwrap(),
            staging_identity: published_id,
            target_path: published_target.to_str().unwrap(),
            placement: &ClonePlacement::NewProject,
            started_at: 102,
        })
        .unwrap();
    reopened
        .mark_clone_published(
            "op-settled-published",
            published_id,
            Some(103),
            Some("等待用户重试登记"),
        )
        .unwrap();

    let store_arc = Arc::new(Mutex::new(reopened));
    let workbench = Arc::new(Workbench::new(
        store_arc.clone(),
        ProtectedDirs::new(&fx.home, fx.area.root()),
    ));
    let service = CloneService::new(CloneDeps {
        store: store_arc.clone(),
        workbench,
        toolchain: fx.toolchain.clone(),
        known_secrets: fx.secrets.clone(),
        lifecycle: Arc::new(Lifecycle::default()),
        notify: Arc::new(|_| {}),
        home: fx.home.clone(),
    });

    let reconciled = service.reconcile_unfinished().unwrap();
    assert_eq!(reconciled.len(), 2, "only the 2 unfinished ops reconciled");

    let op1 = service.operation("op-crash-retained").unwrap().unwrap();
    assert_eq!(op1.status, CloneStatus::Unknown);
    assert!(op1.ended_at.is_some());
    assert!(
        op1.staging_retained,
        "must disclose staging dir still exists"
    );
    assert!(
        surviving_staging.join("partial.txt").exists(),
        "crash recovery must NEVER auto-blind-delete staging dir"
    );
    assert!(
        op1.detail
            .as_deref()
            .is_some_and(|d| d.contains("未自动删除") && d.contains(".durio-clone-crash-1.partial")),
        "detail={:?}",
        op1.detail
    );

    let op2 = service.operation("op-crash-gone").unwrap().unwrap();
    assert_eq!(op2.status, CloneStatus::Unknown);
    assert!(op2.ended_at.is_some());
    assert!(!op2.staging_retained, "must disclose staging dir is absent");
    assert!(
        op2.detail
            .as_deref()
            .is_some_and(|d| d.contains("已不存在")),
        "detail={:?}",
        op2.detail
    );

    let op3 = service.operation("op-settled-published").unwrap().unwrap();
    assert_eq!(
        op3.status,
        CloneStatus::Published,
        "settled published record awaiting retry must stay published across restart"
    );
}

/// AC2：在仅登记 CLT `git`、未登记 Node 工具链的环境下，克隆本机 `file://` 裸仓并无缝打开为新项目与加入当前项目；
/// 缺少 CLT `git` 时明确返回工具链指引。
#[tokio::test]
async fn clt_only_without_node_clones_file_bare_repo_for_new_project_and_add_to_project() {
    // 1. 缺少 CLT 时拒绝并给出工具链指引。
    let missing_fx = CloneFixture::with_clt(PathBuf::from("/nonexistent-clt-root-159"));
    assert!(matches!(
        missing_fx.service.git_readiness(),
        CloneGitReadiness::Missing { .. }
    ));
    let refused = missing_fx
        .service
        .start(CloneRequest {
            url: "https://example.invalid/org/repo.git".into(),
            parent_dir: missing_fx.parent_dir.display().to_string(),
            folder_name: "repo".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    assert!(
        matches!(
            refused,
            StartCloneOutcome::Refused {
                reason: CloneRefusal::GitUnavailable { .. }
            }
        ),
        "missing CLT must refuse with GitUnavailable: {refused:?}"
    );

    // 2. 仅 CLT、完全未登记 Node / npm / pnpm。
    let fx = CloneFixture::new();
    let tc_view = fx.toolchain.view().unwrap();
    assert!(tc_view.tools.is_empty(), "zero Node tools registered");
    assert!(tc_view.execution.is_none(), "no Node execution basis");
    assert!(matches!(
        fx.service.git_readiness(),
        CloneGitReadiness::Ready { .. }
    ));

    let (_bare1, url1) = fx.create_bare_repo("alpha repo", &[("README.md", "# Alpha\n")]);
    let started1 = fx
        .service
        .start(CloneRequest {
            url: url1,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "alpha".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation: op1 } = started1 else {
        panic!("expected Started: {started1:?}");
    };
    let final1 = fx.service.wait_for_test(&op1.id).await.unwrap();
    assert_eq!(final1.status, CloneStatus::Registered, "{final1:?}");
    assert!(!final1.staging_retained);
    assert!(fx.staging_entries().is_empty(), "no leftover staging dirs");
    assert_eq!(
        std::fs::read_to_string(fx.parent_dir.join("alpha/README.md")).unwrap(),
        "# Alpha\n"
    );

    let current = fx.workbench.current_project().unwrap().unwrap();
    assert_eq!(current.project.id, final1.project_id.clone().unwrap());
    assert_eq!(current.workspaces.len(), 1);
    assert_eq!(
        PathBuf::from(&current.workspaces[0].workspace.root_path),
        fx.parent_dir.join("alpha")
    );

    // 3. 克隆第二个 `file://localhost/...` 裸仓并加入当前项目作为第二个工作目录。
    let (bare2, _) = fx.create_bare_repo("beta", &[("src/lib.rs", "pub fn ok() {}\n")]);
    let localhost_url = format!("file://localhost{}", bare2.to_str().unwrap());
    let started2 = fx
        .service
        .start(CloneRequest {
            url: localhost_url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "beta".into(),
            placement: ClonePlacement::AddToProject {
                project_id: current.project.id.clone(),
            },
        })
        .await;
    let StartCloneOutcome::Started { operation: op2 } = started2 else {
        panic!("expected Started: {started2:?}");
    };
    let final2 = fx.service.wait_for_test(&op2.id).await.unwrap();
    assert_eq!(final2.status, CloneStatus::Registered, "{final2:?}");
    assert_eq!(
        final2.project_id.as_deref(),
        Some(current.project.id.as_str())
    );
    assert_eq!(
        std::fs::read_to_string(fx.parent_dir.join("beta/src/lib.rs")).unwrap(),
        "pub fn ok() {}\n"
    );
    let updated_project = fx.workbench.current_project().unwrap().unwrap();
    assert_eq!(updated_project.workspaces.len(), 2);
}

/// AC3a + AC3b：受控 `init.templateDir` 注入无害标记 hook 阳性对照（不加护栏必触发、经本命令零触发），
/// 且回读克隆出仓库的 `.git/config` 证明所有临时 `-c` 选项均未持久化写入。
#[tokio::test]
async fn template_hook_positive_control_fires_unprotected_but_zero_fires_with_guardrails_and_zero_config_persisted()
 {
    let fx = CloneFixture::new();
    let (_bare, url) = fx.create_bare_repo("guarded", &[("index.txt", "hello\n")]);

    // 构造受控模板目录与无害标记 post-checkout hook。
    let tpl_dir = fx.root_path.join("controlled-template");
    let tpl_hooks = tpl_dir.join("hooks");
    std::fs::create_dir_all(&tpl_hooks).unwrap();
    let marker = fx.root_path.join("hook-fired.marker");
    let hook_path = tpl_hooks.join("post-checkout");
    std::fs::write(
        &hook_path,
        format!("#!/bin/sh\nprintf 'FIRED' > '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&hook_path, std::fs::Permissions::from_mode(0o755)).unwrap();

    // 将受控 templateDir 与 hooksPath 写入合成用户 HOME 的 .gitconfig。
    std::fs::write(
        fx.home.join(".gitconfig"),
        format!(
            "[init]\n\ttemplateDir = {}\n[core]\n\thooksPath = {}\n",
            tpl_dir.display(),
            tpl_hooks.display()
        ),
    )
    .unwrap();

    // 1. 阳性对照：不加护栏直接跑系统 git clone，证明该受控模板 hook 确实会被触发！
    //    必须清理外层继承的 `GIT_*`（例如 pre-commit hook 注入的 `GIT_INDEX_FILE`），避免污染外层仓库索引。
    let unprotected = fx.root_path.join("unprotected-clone");
    let mut positive_cmd = Command::new(CLT_GIT);
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            positive_cmd.env_remove(k);
        }
    }
    let positive = positive_cmd
        .current_dir(&fx.root_path)
        .env("HOME", &fx.home)
        .args(["clone", "--", &url, unprotected.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        positive.status.success(),
        "positive control clone failed: {}",
        String::from_utf8_lossy(&positive.stderr)
    );
    assert!(
        marker.exists(),
        "POSITIVE CONTROL FAILED: unprotected git clone must trigger template/hooksPath post-checkout hook"
    );
    std::fs::remove_file(&marker).unwrap();

    // 2. 经 durio CloneService 执行（使用完全相同的合成 HOME）：零触发！
    let started = fx
        .service
        .start(CloneRequest {
            url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "protected-clone".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };
    let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
    assert_eq!(final_op.status, CloneStatus::Registered, "{final_op:?}");
    assert!(
        !marker.exists(),
        "guarded clone MUST NOT execute template or hooksPath hook"
    );
    assert!(
        !fx.parent_dir
            .join("protected-clone/.git/hooks/post-checkout")
            .exists(),
        "init.templateDir= must prevent copying template hooks into cloned .git/hooks"
    );

    // 3. 回读目标 `.git/config`，证明全部临时 `-c` 选项均未持久化写入！
    let config_text =
        std::fs::read_to_string(fx.parent_dir.join("protected-clone/.git/config")).unwrap();
    let lower = config_text.to_ascii_lowercase();
    for forbidden in [
        "hookspath",
        "fsmonitor",
        "templatedir",
        "protocol",
        "followredirects",
        "filter",
        "sshcommand",
        "maintenance",
        "gc",
    ] {
        assert!(
            !lower.contains(forbidden),
            "temporary -c option `{forbidden}` MUST NOT persist into cloned .git/config:\n{config_text}"
        );
    }

    // 4. 同时核对固定参数顺序：全部 `-c` 严格在 `clone` 之前。
    let argv = build_git_clone_args("https://example.invalid/a/b.git", Path::new("/tmp/stage"));
    let strs: Vec<String> = argv
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let clone_pos = strs.iter().position(|a| a == "clone").unwrap();
    assert_eq!(clone_pos, GIT_CLONE_GUARDRAIL_CONFIGS.len() * 2);
    assert_eq!(
        &strs[clone_pos..],
        &[
            "clone",
            "--progress",
            "--no-recurse-submodules",
            "--",
            "https://example.invalid/a/b.git",
            "/tmp/stage"
        ]
    );
}

/// AC3c：含子模块的源仓库克隆时不自动递归检出子模块。
#[tokio::test]
async fn clone_does_not_recursively_checkout_submodules() {
    let fx = CloneFixture::new();
    let (_sub_bare, sub_url) = fx.create_bare_repo("submod", &[("secret.txt", "sub-content\n")]);

    let main_bare = fx.root_path.join("remotes/main-with-sub.git");
    let seed = fx.root_path.join("seeds/main-with-sub");
    std::fs::create_dir_all(&main_bare).unwrap();
    std::fs::create_dir_all(&seed).unwrap();
    run_git(&main_bare, &["init", "--bare", "-b", "main"], &fx.root_path);
    run_git(&seed, &["init", "-b", "main"], &fx.root_path);
    run_git(&seed, &["config", "user.name", "Fixture"], &fx.root_path);
    run_git(
        &seed,
        &["config", "user.email", "fixture@example.invalid"],
        &fx.root_path,
    );
    std::fs::write(seed.join("root.txt"), "root-ok\n").unwrap();
    run_git(
        &seed,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            &sub_url,
            "libs/submod",
        ],
        &fx.root_path,
    );
    run_git(&seed, &["add", "."], &fx.root_path);
    run_git(&seed, &["commit", "-m", "add submodule"], &fx.root_path);
    run_git(
        &seed,
        &["push", main_bare.to_str().unwrap(), "HEAD:refs/heads/main"],
        &fx.root_path,
    );
    run_git(
        &main_bare,
        &["symbolic-ref", "HEAD", "refs/heads/main"],
        &fx.root_path,
    );

    let started = fx
        .service
        .start(CloneRequest {
            url: file_url(&main_bare),
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "with-sub".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };
    let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
    assert_eq!(final_op.status, CloneStatus::Registered, "{final_op:?}");
    assert_eq!(
        std::fs::read_to_string(fx.parent_dir.join("with-sub/root.txt")).unwrap(),
        "root-ok\n"
    );
    assert!(
        !fx.parent_dir
            .join("with-sub/libs/submod/secret.txt")
            .exists(),
        "submodule must NOT be recursively checked out"
    );
    assert!(
        !fx.parent_dir.join("with-sub/libs/submod/.git").exists(),
        "submodule .git must NOT be initialized"
    );
}

/// AC3d：参数注入、内嵌口令/token、裸本地路径、非允许协议、`file://` 指向禁区、非法文件夹名、
/// `ProtectedDirs` 父/目标路径与非空目标目录均被严格拒绝，且零落库、零暂存目录残留。
#[tokio::test]
async fn url_protocol_folder_protected_dirs_and_nonempty_target_refusals() {
    let fx = CloneFixture::new();
    let protected = fx.workbench.protected();

    // 1. 合法 URL 放行检查
    for ok_url in [
        "https://github.com/org/repo.git",
        "http://localhost:8080/org/repo.git",
        "ssh://git@github.com:22/org/repo.git",
        "ssh://github.com/org/repo.git",
        "git@github.com:org/repo.git",
    ] {
        assert!(
            validate_clone_url(ok_url, protected).is_ok(),
            "expected valid URL `{ok_url}`"
        );
    }

    // 2. 拒绝清单（覆盖全部协议/注入/凭据/裸路径类别）
    let invalid_urls = [
        "--upload-pack=touch /tmp/pwn",
        "-c",
        "-https://github.com/org/repo.git",
        "https://github.com/org/my repo.git",
        "https://github.com/org/repo.git\n--evil",
        "https://github.com/org/repo\x00.git",
        "/tmp/bare-local-repo.git",
        "./relative-repo",
        "../parent-repo",
        "~/home-repo",
        "bare-repo-name",
        "file://remote-host.example/tmp/repo.git",
        "ssh://-oProxyCommand=id/org/repo.git",
        "git@-oProxyCommand=id:org/repo.git",
        "git@github.com:-evil",
    ];
    for bad in invalid_urls {
        assert!(
            validate_clone_url(bad, protected).is_err(),
            "must refuse invalid/injection URL `{bad}`"
        );
    }

    for cred_url in [
        "https://user:pass@github.com/org/repo.git",
        "https://ghp_secret_token@github.com/org/repo.git",
        "http://admin:1234@example.invalid/repo.git",
        "ssh://git:secret@github.com/org/repo.git",
        "git:secret@github.com:org/repo.git",
    ] {
        assert!(
            matches!(
                validate_clone_url(cred_url, protected),
                Err(CloneRefusal::EmbeddedCredentials { .. })
            ),
            "must refuse embedded credentials `{cred_url}`"
        );
    }

    for proto_url in [
        "git://github.com/org/repo.git",
        "ftp://example.invalid/repo.git",
        "ext::sh",
        "fd::17/repo",
        "file:/tmp/repo.git",
    ] {
        assert!(
            matches!(
                validate_clone_url(proto_url, protected),
                Err(CloneRefusal::DisallowedProtocol { .. })
            ),
            "must refuse disallowed protocol `{proto_url}`"
        );
    }

    // 3. `file://` 指向 ProtectedDirs（含 %2e%2e 穿越与指向应用数据区的符号链接）
    let keychains = fx.home.join("Library/Keychains");
    std::fs::create_dir_all(&keychains).unwrap();
    let sym_to_data = fx.root_path.join("escape-link");
    std::os::unix::fs::symlink(fx.area.root(), &sym_to_data).unwrap();
    let deep_escape = vec!["%2e%2e"; 16].join("/");
    for protected_url in [
        file_url(&fx.home),
        file_url(&keychains.join("login.keychain-db")),
        file_url(fx.area.root()),
        "file:///System/Library".to_owned(),
        format!("file://{}/%2e%2e/app-data", fx.parent_dir.display()),
        format!(
            "file://{}/{deep_escape}/System/Library",
            fx.parent_dir.display()
        ),
        file_url(&sym_to_data),
    ] {
        assert!(
            matches!(
                validate_clone_url(&protected_url, protected),
                Err(CloneRefusal::ProtectedSourcePath { .. })
            ),
            "must refuse protected file:// source `{protected_url}`"
        );
    }

    // 4. 非法目标文件夹名
    for bad_name in [
        "",
        "   ",
        ".",
        "..",
        "a/b",
        "a\\b",
        "bad\nname",
        "bad\x00name",
    ] {
        assert!(
            matches!(
                validate_folder_name(bad_name),
                Err(CloneRefusal::InvalidFolderName { .. })
            ),
            "must refuse folder name `{bad_name:?}`"
        );
    }

    // 5. ProtectedDirs 父目录拒绝
    let (_bare, valid_url) = fx.create_bare_repo("valid", &[("a.txt", "1")]);
    for protected_parent in [
        fx.home.clone(),
        PathBuf::from("/"),
        PathBuf::from("/System"),
        fx.area.root().to_path_buf(),
        keychains.clone(),
    ] {
        let res = fx
            .service
            .start(CloneRequest {
                url: valid_url.clone(),
                parent_dir: protected_parent.display().to_string(),
                folder_name: "repo".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        assert!(
            matches!(
                res,
                StartCloneOutcome::Refused {
                    reason: CloneRefusal::InvalidParentDir { .. }
                }
            ),
            "protected parent {} must be refused: {res:?}",
            protected_parent.display()
        );
    }

    // 6. 已存在非空目标目录与普通文件目标均拒绝，原内容完好无损
    let nonempty = fx.parent_dir.join("nonempty");
    std::fs::create_dir(&nonempty).unwrap();
    std::fs::write(nonempty.join("keep.txt"), "precious").unwrap();
    let res = fx
        .service
        .start(CloneRequest {
            url: valid_url.clone(),
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "nonempty".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    assert!(
        matches!(
            res,
            StartCloneOutcome::Refused {
                reason: CloneRefusal::TargetNotEmpty { .. }
            }
        ),
        "non-empty target must be refused: {res:?}"
    );
    assert_eq!(
        std::fs::read_to_string(nonempty.join("keep.txt")).unwrap(),
        "precious"
    );

    let regular_file = fx.parent_dir.join("regular-file");
    std::fs::write(&regular_file, "file").unwrap();
    let res_file = fx
        .service
        .start(CloneRequest {
            url: valid_url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "regular-file".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    assert!(matches!(
        res_file,
        StartCloneOutcome::Refused {
            reason: CloneRefusal::TargetNotDirectory { .. }
        }
    ));

    // 所有拒绝均零落库、零暂存目录残留
    assert_eq!(
        fx.store
            .lock()
            .unwrap()
            .row_count_for_test("clone_operation"),
        0
    );
    assert!(fx.staging_entries().is_empty());
}

/// AC3e：流式进度 stderr 在跨 chunk 边界（含多字节 UTF-8）上仍能准确脱敏已知秘密，绝不泄漏片段。
#[tokio::test]
async fn streaming_stderr_redacts_known_secrets_across_chunk_boundaries() {
    let fx = CloneFixture::new();
    let secret = "sk-durio-clone-secret-9876543210";
    fx.secrets.learn(secret);

    // 假 git 脚本把已知秘密切分成 3 个独立 write() 块分时输出，并穿插跨块 UTF-8 中文进度，然后非零退出。
    let script = fx.write_script(
        "chunked-secret-git.sh",
        r#"#!/bin/sh
python3 -c '
import sys, time
chunks = [
    b"Cloning \xe6\xad\xa3",
    b"\xe5\x9c\xa8\xe6\x8b\x89\xe5\x8f\x96 token=sk-durio-clone-",
    b"secret-9876",
    b"543210 end\n",
]
for c in chunks:
    sys.stderr.buffer.write(c)
    sys.stderr.buffer.flush()
    time.sleep(0.05)
sys.exit(128)
'
"#,
    );
    fx.service.test_hooks.lock().unwrap().program_override = Some(script);

    let started = fx
        .service
        .start(CloneRequest {
            url: "https://example.invalid/org/private.git".into(),
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "priv".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };
    let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
    assert_eq!(final_op.status, CloneStatus::Failed);
    assert!(!final_op.staging_retained);
    assert!(fx.staging_entries().is_empty());

    let chunks: Vec<String> = fx
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| e.chunk.clone())
        .collect();
    for chunk in &chunks {
        assert!(
            !chunk.contains("sk-durio-clone") && !chunk.contains("9876543210"),
            "chunk leaked secret fragment: {chunk:?}"
        );
    }
    let joined = chunks.concat();
    assert!(
        joined.contains("正在拉取 token=[REDACTED] end"),
        "expected redacted intact UTF-8 output, got: {joined:?}"
    );
    let detail = final_op.detail.as_deref().unwrap_or("");
    assert!(
        detail.contains("[REDACTED]") && !detail.contains("sk-durio-clone"),
        "persisted detail must also be redacted: {detail:?}"
    );
}

/// AC4a + 应用退出收束：取消克隆向独立进程组发 SIGTERM→SIGKILL、等整个进程组（含忽略 SIGTERM 的子进程）
/// 确认收束（`killpg == ESRCH`）后再仅清理独占暂存目录；应用退出 `shutdown()` 同样监督终止并收束。
#[tokio::test]
async fn cancel_and_shutdown_reap_entire_process_group_and_clean_only_staging_dir() {
    let fx = CloneFixture::new();
    let pid_file = fx.root_path.join("descendant.pid");
    let ready_file = fx.root_path.join("clone.ready");
    let sibling_file = fx.parent_dir.join("unrelated-user-file.txt");
    std::fs::write(&sibling_file, "must-survive").unwrap();

    // 假 git：在 staging 目录建 .git，再派生忽略 SIGTERM 的后代进程（同进程组），并落盘后代 PID 后休眠。
    let script = fx.write_script(
        "slow-group-git.sh",
        &format!(
            r#"#!/bin/sh
staging=""
for arg in "$@"; do staging="$arg"; done
mkdir -p "$staging/.git"
python3 -c '
import os, signal, time
signal.signal(signal.SIGTERM, signal.SIG_IGN)
with open("{}", "w") as f:
    f.write(str(os.getpid()))
time.sleep(60)
' </dev/null >/dev/null 2>&1 &
touch "{}"
sleep 60
"#,
            pid_file.display(),
            ready_file.display(),
        ),
    );
    {
        let mut hooks = fx.service.test_hooks.lock().unwrap();
        hooks.program_override = Some(script);
        hooks.stop_grace_override = Some(Duration::from_millis(80));
    }

    let started = fx
        .service
        .start(CloneRequest {
            url: "https://example.invalid/org/slow.git".into(),
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "slow-repo".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };

    // 等待脚本已建 .git 并派生出忽略 SIGTERM 的后代进程。
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while (!ready_file.exists() || !pid_file.exists()) && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let descendant_pid: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(
        durio_platform::current()
            .running_process(descendant_pid)
            .unwrap()
            .is_some(),
        "descendant must be alive before cancel"
    );

    let cancelled = fx.service.cancel(&operation.id).await;
    let CancelCloneOutcome::Cancelled { operation: op } = cancelled else {
        panic!("expected Cancelled: {cancelled:?}");
    };
    assert_eq!(op.status, CloneStatus::Cancelled);
    assert!(!op.staging_retained);
    assert!(
        durio_platform::current()
            .running_process(descendant_pid)
            .unwrap()
            .is_none(),
        "stubborn descendant in process group must be reaped before cancel completes"
    );
    assert!(fx.staging_entries().is_empty(), "staging dir cleaned");
    assert!(!fx.parent_dir.join("slow-repo").exists());
    assert_eq!(
        std::fs::read_to_string(&sibling_file).unwrap(),
        "must-survive"
    );

    // 应用退出 shutdown() 同样监督终止在途克隆并清理暂存目录。
    let _ = std::fs::remove_file(&ready_file);
    let _ = std::fs::remove_file(&pid_file);
    let started2 = fx
        .service
        .start(CloneRequest {
            url: "https://example.invalid/org/slow2.git".into(),
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "slow-repo-2".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation: op2 } = started2 else {
        panic!("expected Started: {started2:?}");
    };
    let deadline2 = tokio::time::Instant::now() + Duration::from_secs(5);
    while (!ready_file.exists() || !pid_file.exists()) && tokio::time::Instant::now() < deadline2 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let desc2: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    let problems = fx.service.shutdown().await;
    assert!(problems.is_empty(), "clean shutdown problems={problems:?}");
    assert!(
        durio_platform::current()
            .running_process(desc2)
            .unwrap()
            .is_none(),
        "shutdown must reap in-flight clone process group"
    );
    assert_eq!(
        fx.service.operation(&op2.id).unwrap().unwrap().status,
        CloneStatus::Cancelled
    );
    assert!(fx.staging_entries().is_empty());
}

/// AC4b：取消与成功双向交错：
/// - 取消先于发布点到达（即使 git 退出码 0）→ 取消胜出，零写入目标目录且清理暂存目录；
/// - 取消晚于发布点到达 → 发布胜出，取消返回 `AlreadyFinished`，绝不删除已发布仓库。
#[tokio::test]
async fn cancel_vs_success_race_both_directions_are_consistent_and_never_delete_published_repo() {
    // 方向 1：git 退出 0 且进程组收束后、进入发布点前收到取消请求 → 取消胜出，不发布、清理暂存目录。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("race-cancel-wins", &[("a.txt", "ok")]);
        let service_for_hook = fx.service.clone();
        let op_id_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let op_id_for_hook = op_id_slot.clone();
        fx.service.test_hooks.lock().unwrap().after_reaped =
            Some(Arc::new(move |_stage, _target| {
                let id = op_id_for_hook.lock().unwrap().clone().unwrap();
                if let Some(live) = service_for_hook.live.lock().unwrap().get(&id).cloned() {
                    drop(live.request_cancel(super::CancelReason::User));
                }
            }));
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "race1".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        *op_id_slot.lock().unwrap() = Some(operation.id.clone());
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Cancelled, "{final_op:?}");
        assert!(!fx.parent_dir.join("race1").exists());
        assert!(fx.staging_entries().is_empty());
    }

    // 方向 2：进入发布点后发起取消 → 发布胜出，cancel 返回 AlreadyFinished，仓库完好。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("race-publish-wins", &[("a.txt", "ok")]);
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let entered_tx = Mutex::new(Some(entered_tx));
        let release_rx = Mutex::new(release_rx);
        fx.service
            .test_hooks
            .lock()
            .unwrap()
            .after_entering_publishing = Some(Arc::new(move |_id| {
            if let Some(tx) = entered_tx.lock().unwrap().take() {
                let _ = tx.send(());
            }
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
        }));

        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "race2".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        entered_rx.await.unwrap();
        let svc = fx.service.clone();
        let cancel_id = operation.id.clone();
        let cancel_task = tokio::spawn(async move { svc.cancel(&cancel_id).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        let _ = release_tx.send(());

        let cancel_outcome = cancel_task.await.unwrap();
        assert!(
            matches!(
                cancel_outcome,
                CancelCloneOutcome::AlreadyFinished { ref operation }
                    if operation.status == CloneStatus::Registered
            ),
            "late cancel after publishing must return AlreadyFinished(Registered): {cancel_outcome:?}"
        );
        assert_eq!(
            std::fs::read_to_string(fx.parent_dir.join("race2/a.txt")).unwrap(),
            "ok",
            "published repo must NEVER be deleted by late cancel"
        );
    }
}

/// AC4c：预存在空目录正常落位；克隆期间变为非空或被外部替换时拒绝覆盖并保留原目录；
/// 暂存目录被外部替换、含外来内容或无法确认收束时拒绝盲删并如实报告。
#[tokio::test]
async fn preexisting_empty_dir_and_external_tampering_protections() {
    // 1. 预存在空目录正常落位。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("empty-ok", &[("hello.txt", "world")]);
        let target = fx.parent_dir.join("pre-empty");
        std::fs::create_dir(&target).unwrap();
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "pre-empty".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Registered, "{final_op:?}");
        assert_eq!(
            std::fs::read_to_string(target.join("hello.txt")).unwrap(),
            "world"
        );
    }

    // 2. 预存在空目录在克隆期间变为非空 → 拒绝覆盖并保留用户文件，且清理本次暂存目录。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("became-nonempty", &[("hello.txt", "world")]);
        let target = fx.parent_dir.join("pre-nonempty");
        std::fs::create_dir(&target).unwrap();
        fx.service.test_hooks.lock().unwrap().after_reaped = Some(Arc::new(|_stage, target| {
            std::fs::write(target.join("user-created.txt"), "do-not-overwrite").unwrap();
        }));
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "pre-nonempty".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Failed, "{final_op:?}");
        assert!(!final_op.staging_retained);
        assert!(fx.staging_entries().is_empty());
        assert_eq!(
            std::fs::read_to_string(target.join("user-created.txt")).unwrap(),
            "do-not-overwrite"
        );
        assert!(!target.join("hello.txt").exists());
    }

    // 3. 预存在空目录在克隆期间被替换为另一个目录（不同 DirectoryIdentity）→ 拒绝覆盖并保留替换后的目录。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("replaced-target", &[("hello.txt", "world")]);
        let target = fx.parent_dir.join("pre-replaced");
        std::fs::create_dir(&target).unwrap();
        fx.service.test_hooks.lock().unwrap().after_reaped = Some(Arc::new(|_stage, target| {
            std::fs::remove_dir(target).unwrap();
            std::fs::create_dir(target).unwrap();
        }));
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "pre-replaced".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Failed, "{final_op:?}");
        assert!(target.is_dir());
        assert!(!target.join("hello.txt").exists());
    }

    // 4. 暂存目录被外部替换（不同 DirectoryIdentity）→ 拒绝发布也拒绝盲删，如实报告 `staging_retained = true`。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("stage-swapped", &[("hello.txt", "world")]);
        let moved_backup = fx.root_path.join("moved-orig-staging");
        let moved_backup_hook = moved_backup.clone();
        fx.service.test_hooks.lock().unwrap().after_reaped =
            Some(Arc::new(move |stage, _target| {
                std::fs::rename(stage, &moved_backup_hook).unwrap();
                std::fs::create_dir(stage).unwrap();
                std::fs::write(stage.join("foreign.txt"), "hands-off").unwrap();
            }));
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "swapped".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Failed, "{final_op:?}");
        assert!(
            final_op.staging_retained,
            "swapped staging dir must be retained"
        );
        assert_eq!(
            std::fs::read_to_string(Path::new(&operation.staging_dir).join("foreign.txt")).unwrap(),
            "hands-off",
            "externally replaced staging dir MUST NOT be blindly deleted"
        );
    }

    // 5. 克隆失败且暂存目录出现无 `.git` 的意外外来文件 → 拒绝盲删并如实报告。
    {
        let fx = CloneFixture::new();
        let fail_script = fx.write_script("fail-early.sh", "#!/bin/sh\nexit 1\n");
        {
            let mut hooks = fx.service.test_hooks.lock().unwrap();
            hooks.program_override = Some(fail_script);
            hooks.after_reaped = Some(Arc::new(|stage, _target| {
                std::fs::write(stage.join("unexpected-user-note.txt"), "keep").unwrap();
            }));
        }
        let started = fx
            .service
            .start(CloneRequest {
                url: "https://example.invalid/org/fail.git".into(),
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "fail-foreign".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Failed);
        assert!(final_op.staging_retained);
        assert_eq!(
            std::fs::read_to_string(
                Path::new(&operation.staging_dir).join("unexpected-user-note.txt")
            )
            .unwrap(),
            "keep"
        );
    }

    // 6. 无法确认进程组收束 → 既不发布也不盲删暂存目录，如实报告 `staging_retained = true`。
    {
        let fx = CloneFixture::new();
        let (_bare, url) = fx.create_bare_repo("unconfirmed-reap", &[("a.txt", "1")]);
        fx.service.test_hooks.lock().unwrap().force_unconfirmed_reap = true;
        let started = fx
            .service
            .start(CloneRequest {
                url,
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: "no-reap".into(),
                placement: ClonePlacement::NewProject,
            })
            .await;
        let StartCloneOutcome::Started { operation } = started else {
            panic!("expected Started: {started:?}");
        };
        let final_op = fx.service.wait_for_test(&operation.id).await.unwrap();
        assert_eq!(final_op.status, CloneStatus::Failed);
        assert!(final_op.staging_retained);
        assert!(Path::new(&operation.staging_dir).is_dir());
        assert!(!fx.parent_dir.join("no-reap").exists());
    }
}

/// AC4d：克隆发布成功但登记失败（例如克隆期间目标项目被归档）时磁盘仓库完好保留，
/// 且仅重试登记（恢复原项目后重试，或直接改选打开为新项目）即可成功，无需重新克隆。
#[tokio::test]
async fn registration_failure_preserves_cloned_repo_and_retry_registration_succeeds() {
    let fx = CloneFixture::new();

    // 建立一个已有项目并设为当前项目。
    let seed_ws = fx.parent_dir.join("existing-project");
    std::fs::create_dir(&seed_ws).unwrap();
    let OpenWorkspace::Opened {
        project: existing_project,
        ..
    } = fx.workbench.open(async { Ok(Some(seed_ws.clone())) }).await
    else {
        panic!("open existing project failed");
    };

    // 场景 1：克隆期间目标项目被归档 → 发布成功但登记失败、仓库完好保留 → 恢复项目后仅重试登记成功。
    let (_bare1, url1) = fx.create_bare_repo("retry-add", &[("app.ts", "export const x = 1;\n")]);
    let wb_for_hook = fx.workbench.clone();
    let pid_for_hook = existing_project.id.clone();
    fx.service.test_hooks.lock().unwrap().before_registration = Some(Arc::new(move |_target| {
        wb_for_hook.archive_project(&pid_for_hook, true).unwrap();
    }));

    let started1 = fx
        .service
        .start(CloneRequest {
            url: url1,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "cloned-retry-add".into(),
            placement: ClonePlacement::AddToProject {
                project_id: existing_project.id.clone(),
            },
        })
        .await;
    let StartCloneOutcome::Started { operation: op1 } = started1 else {
        panic!("expected Started: {started1:?}");
    };
    let after_clone1 = fx.service.wait_for_test(&op1.id).await.unwrap();
    assert_eq!(
        after_clone1.status,
        CloneStatus::Published,
        "{after_clone1:?}"
    );
    assert!(after_clone1.ended_at.is_some());
    assert!(
        after_clone1
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("已归档")),
        "detail={:?}",
        after_clone1.detail
    );
    // 磁盘仓库必须 100% 完好保留！
    let cloned_path1 = fx.parent_dir.join("cloned-retry-add");
    assert_eq!(
        std::fs::read_to_string(cloned_path1.join("app.ts")).unwrap(),
        "export const x = 1;\n"
    );
    assert!(cloned_path1.join(".git").is_dir());

    // 未恢复时重试仍失败，但仓库依然完好保留。
    let retry_still_archived = fx.service.retry_registration(&op1.id, None).await;
    assert!(
        matches!(
            retry_still_archived,
            RetryCloneRegistrationOutcome::Failed { .. }
        ),
        "{retry_still_archived:?}"
    );
    assert!(cloned_path1.join("app.ts").exists());

    // 恢复目标项目后仅重试登记（零重新克隆）→ 成功加入该项目！
    fx.workbench
        .unarchive_project(&existing_project.id)
        .unwrap();
    let retry_ok = fx.service.retry_registration(&op1.id, None).await;
    let RetryCloneRegistrationOutcome::Registered {
        operation: reg1, ..
    } = retry_ok
    else {
        panic!("expected Registered after unarchive: {retry_ok:?}");
    };
    assert_eq!(reg1.status, CloneStatus::Registered);
    assert_eq!(
        reg1.project_id.as_deref(),
        Some(existing_project.id.as_str())
    );
    assert!(reg1.workspace_id.is_some());
    let project_workspaces = fx
        .workbench
        .list_project_workspaces(&existing_project.id)
        .unwrap();
    assert_eq!(project_workspaces.len(), 2);

    // 场景 2：目标项目被归档后，直接改选 `NewProject` 重试登记也一次成功。
    let (_bare2, url2) = fx.create_bare_repo("retry-new", &[("main.rs", "fn main() {}\n")]);
    let wb_for_hook2 = fx.workbench.clone();
    let pid_for_hook2 = existing_project.id.clone();
    fx.service.test_hooks.lock().unwrap().before_registration = Some(Arc::new(move |_target| {
        wb_for_hook2.archive_project(&pid_for_hook2, true).unwrap();
    }));

    let started2 = fx
        .service
        .start(CloneRequest {
            url: url2,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "cloned-retry-new".into(),
            placement: ClonePlacement::AddToProject {
                project_id: existing_project.id.clone(),
            },
        })
        .await;
    let StartCloneOutcome::Started { operation: op2 } = started2 else {
        panic!("expected Started: {started2:?}");
    };
    let after_clone2 = fx.service.wait_for_test(&op2.id).await.unwrap();
    assert_eq!(after_clone2.status, CloneStatus::Published);
    assert!(fx.parent_dir.join("cloned-retry-new/main.rs").exists());

    let retry_as_new = fx
        .service
        .retry_registration(&op2.id, Some(ClonePlacement::NewProject))
        .await;
    let RetryCloneRegistrationOutcome::Registered {
        operation: reg2, ..
    } = retry_as_new
    else {
        panic!("expected Registered as NewProject: {retry_as_new:?}");
    };
    assert_eq!(reg2.status, CloneStatus::Registered);
    assert_eq!(reg2.placement, ClonePlacement::NewProject);
    assert_ne!(
        reg2.project_id.as_deref(),
        Some(existing_project.id.as_str())
    );
}

/// 项目彻底清除会清理引用该项目的 `clone_operation` 记录，保留其他项目记录，且绝不删除磁盘上的已克隆仓库。
#[tokio::test]
async fn project_erasure_clears_referencing_clone_rows_without_touching_disk_repo() {
    use crate::store::{EraseProjectStored, ProjectErasing};

    let fx = CloneFixture::new();
    let (_bare1, url1) = fx.create_bare_repo("erase-a", &[("README.md", "keep on disk\n")]);
    let (_bare2, url2) = fx.create_bare_repo("erase-b", &[("README.md", "other project\n")]);

    let StartCloneOutcome::Started { operation: op1 } = fx
        .service
        .start(CloneRequest {
            url: url1,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "repo-a".into(),
            placement: ClonePlacement::NewProject,
        })
        .await
    else {
        panic!("start op1 failed");
    };
    let done1 = fx.service.wait_for_test(&op1.id).await.unwrap();
    assert_eq!(done1.status, CloneStatus::Registered);
    let project_a = done1.project_id.clone().unwrap();

    let StartCloneOutcome::Started { operation: op2 } = fx
        .service
        .start(CloneRequest {
            url: url2,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "repo-b".into(),
            placement: ClonePlacement::NewProject,
        })
        .await
    else {
        panic!("start op2 failed");
    };
    let done2 = fx.service.wait_for_test(&op2.id).await.unwrap();
    assert_eq!(done2.status, CloneStatus::Registered);

    // 彻底清除 project_a。
    let erased = fx
        .store
        .lock()
        .unwrap()
        .erase_project(&project_a, 1_700_000_000_000, ProjectErasing::Erase, || {
            Ok(())
        })
        .unwrap();
    assert!(
        matches!(erased, EraseProjectStored::Erased { .. }),
        "{erased:?}"
    );

    // project_a 对应的 clone_operation 记录已清理；project_b 记录完好；磁盘仓库完好无损。
    assert!(fx.service.operation(&op1.id).unwrap().is_none());
    assert!(fx.service.operation(&op2.id).unwrap().is_some());
    let disk_repo_a = fx.parent_dir.join("repo-a");
    assert_eq!(
        std::fs::read_to_string(disk_repo_a.join("README.md")).unwrap(),
        "keep on disk\n"
    );
    assert!(disk_repo_a.join(".git").is_dir());
}

/// 回归：封堵 `file://` 三类 `ProtectedDirs` 绕过（`symlink/..`、`sneaky -> sneaky.git` 隐式补全、
/// `wrapper/.git` 符号链接／`gitdir:` 指针文件／`commondir` 指针、悬空符号链接 `..` 及符号链接环）。
#[tokio::test]
async fn file_url_blocks_symlink_dotdot_implicit_dotgit_and_gitdir_pointer_bypasses() {
    let fx = CloneFixture::new();
    let protected = fx.workbench.protected();

    // 在受保护的 app-data 内创建一个真实的 bare 仓库，验证每种绕过路径都在校验边界被拦下。
    let secret_bare = fx.area.root().join("secret-protected.git");
    std::fs::create_dir_all(&secret_bare).unwrap();
    run_git(
        &secret_bare,
        &["init", "--bare", "-b", "main"],
        &fx.root_path,
    );
    let seed = fx.root_path.join("secret-seed");
    std::fs::create_dir_all(&seed).unwrap();
    run_git(&seed, &["init", "-b", "main"], &fx.root_path);
    run_git(&seed, &["config", "user.name", "Fixture"], &fx.root_path);
    run_git(
        &seed,
        &["config", "user.email", "fixture@example.invalid"],
        &fx.root_path,
    );
    std::fs::write(seed.join("secret.txt"), "top-secret\n").unwrap();
    run_git(&seed, &["add", "."], &fx.root_path);
    run_git(&seed, &["commit", "-m", "secret"], &fx.root_path);
    run_git(
        &seed,
        &[
            "push",
            secret_bare.to_str().unwrap(),
            "HEAD:refs/heads/main",
        ],
        &fx.root_path,
    );

    let safe = fx.root_path.join("safe-sources");
    std::fs::create_dir_all(&safe).unwrap();

    // (a) `<safe>/link -> <app_data>/secret-protected.git/objects`，再经 `link/..` 与 `link/%2e%2e` 跳回受保护仓库。
    let link_objects = safe.join("link-objects");
    std::os::unix::fs::symlink(secret_bare.join("objects"), &link_objects).unwrap();
    let dotdot_url = format!("{}/..", file_url(&link_objects));
    let encoded_dotdot_url = format!("{}/%2e%2e", file_url(&link_objects));

    // (b) `<safe>/sneaky` 不存在，但 `<safe>/sneaky.git` 指向受保护仓库（Git `enter_repo` 隐式追加 `.git`）。
    std::os::unix::fs::symlink(&secret_bare, safe.join("sneaky.git")).unwrap();
    let implicit_dotgit_url = file_url(&safe.join("sneaky"));

    // (c1) 普通目录 `<safe>/wrapper-sym` 下 `.git` 是指向受保护仓库的符号链接。
    let wrapper_sym = safe.join("wrapper-sym");
    std::fs::create_dir_all(&wrapper_sym).unwrap();
    std::os::unix::fs::symlink(&secret_bare, wrapper_sym.join(".git")).unwrap();

    // (c2) 普通目录 `<safe>/wrapper-abs-ptr` 下 `.git` 是绝对路径 `gitdir:` 指针文件。
    let wrapper_abs_ptr = safe.join("wrapper-abs-ptr");
    std::fs::create_dir_all(&wrapper_abs_ptr).unwrap();
    std::fs::write(
        wrapper_abs_ptr.join(".git"),
        format!("gitdir: {}\n", secret_bare.display()),
    )
    .unwrap();

    // (c3) 普通目录 `<safe>/wrapper-rel-ptr` 下 `.git` 是相对路径 `gitdir:` 指针文件。
    let wrapper_rel_ptr = safe.join("wrapper-rel-ptr");
    std::fs::create_dir_all(&wrapper_rel_ptr).unwrap();
    std::fs::write(
        wrapper_rel_ptr.join(".git"),
        "gitdir: ../../app-data/secret-protected.git\n",
    )
    .unwrap();

    // (c4) 伪装 worktree 目录 `<safe>/wrapper-commondir/.git/commondir` 指向受保护仓库。
    let wrapper_common = safe.join("wrapper-commondir");
    std::fs::create_dir_all(wrapper_common.join(".git")).unwrap();
    std::fs::write(
        wrapper_common.join(".git/commondir"),
        format!("{}\n", secret_bare.display()),
    )
    .unwrap();

    // (d) 悬空符号链接指向系统禁区下的不存在子项，再 `..` 回到 `/System/Library`。
    let dangling = safe.join("dangling-sys");
    std::os::unix::fs::symlink("/System/Library/does-not-exist-durio", &dangling).unwrap();
    let dangling_dotdot_url = format!("{}/..", file_url(&dangling));

    for (label, bypass_url) in [
        ("symlink/..", dotdot_url),
        ("symlink/%2e%2e", encoded_dotdot_url),
        ("implicit .git fallback", implicit_dotgit_url),
        ("wrapper/.git symlink", file_url(&wrapper_sym)),
        ("wrapper/.git abs gitdir", file_url(&wrapper_abs_ptr)),
        ("wrapper/.git rel gitdir", file_url(&wrapper_rel_ptr)),
        ("wrapper/.git commondir", file_url(&wrapper_common)),
        ("dangling symlink/..", dangling_dotdot_url),
    ] {
        assert!(
            matches!(
                validate_clone_url(&bypass_url, protected),
                Err(CloneRefusal::ProtectedSourcePath { .. })
            ),
            "validate_clone_url must refuse {label}: `{bypass_url}`"
        );
        let outcome = fx
            .service
            .start(CloneRequest {
                url: bypass_url.clone(),
                parent_dir: fx.parent_dir.display().to_string(),
                folder_name: format!("out-{}", label.replace(['/', ' ', '.', '%'], "-")),
                placement: ClonePlacement::NewProject,
            })
            .await;
        assert!(
            matches!(
                outcome,
                StartCloneOutcome::Refused {
                    reason: CloneRefusal::ProtectedSourcePath { .. }
                }
            ),
            "start() must refuse {label}: `{bypass_url}`, got {outcome:?}"
        );
    }

    // (e) 符号链接环不会死循环，而是被直接拒绝。
    let loop_a = safe.join("loop-a");
    let loop_b = safe.join("loop-b");
    std::os::unix::fs::symlink(&loop_b, &loop_a).unwrap();
    std::os::unix::fs::symlink(&loop_a, &loop_b).unwrap();
    assert!(matches!(
        validate_clone_url(&file_url(&loop_a), protected),
        Err(CloneRefusal::InvalidUrl { .. })
    ));
}

/// 回归：`shutdown()` 在 `start()` 刚通过准入、尚处于 Phase 1 阶段（`tokio::spawn` 尚未运行）时到达，
/// 仍必须无条件等待该克隆完成收束、清理暂存目录，并记录「应用退出」取消原因而非「用户已取消」。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutdown_awaits_admitted_clone_during_startup_and_records_shutdown_reason() {
    let fx = CloneFixture::new();
    let (_bare, url) = fx.create_bare_repo("shutdown-race", &[("a.txt", "hello\n")]);

    let svc_for_hook = fx.service.clone();
    let shutdown_handle_slot: Arc<Mutex<Option<tokio::task::JoinHandle<Vec<String>>>>> =
        Arc::new(Mutex::new(None));
    let slot_for_hook = shutdown_handle_slot.clone();

    fx.service.test_hooks.lock().unwrap().before_phase1 = Some(Arc::new(move |_op_id| {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel::<()>();
        let svc = svc_for_hook.clone();
        let handle = tokio::runtime::Handle::current().spawn(async move {
            let fut = svc.shutdown();
            let _ = entered_tx.send(());
            fut.await
        });
        *slot_for_hook.lock().unwrap() = Some(handle);
        // 等到 `shutdown()` 任务至少开始调度（进入 `request_cancel(CancelReason::Shutdown)`）。
        let _ = entered_rx.recv_timeout(Duration::from_secs(2));
        std::thread::sleep(Duration::from_millis(30));
    }));

    let started = fx
        .service
        .start(CloneRequest {
            url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "shutdown-race-out".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };

    let shutdown_handle = shutdown_handle_slot
        .lock()
        .unwrap()
        .take()
        .expect("before_phase1 must have spawned shutdown");
    let warnings = shutdown_handle.await.unwrap();
    assert!(
        warnings.is_empty(),
        "unexpected shutdown warnings: {warnings:?}"
    );

    // `shutdown()` 返回时该克隆必须已完全落定，暂存目录已清理、目标目录未写入、详情如实标注应用退出。
    let final_op = fx.service.operation(&operation.id).unwrap().unwrap();
    assert_eq!(final_op.status, CloneStatus::Cancelled, "{final_op:?}");
    assert!(final_op.ended_at.is_some());
    assert!(!final_op.staging_retained);
    assert!(
        final_op
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("应用退出")),
        "expected shutdown cancellation detail, got {:?}",
        final_op.detail
    );
    assert!(fx.staging_entries().is_empty());
    assert!(!fx.parent_dir.join("shutdown-race-out").exists());
}

/// 回归：同一 `operation_id` 的并发 `retry_registration` 被串行守卫拦截返回 `NotEligible`，
/// 绝不双并发撞入 Workbench，且发出的每个 `CloneProgressEvent` 状态与携带的 `operation.status` 一致。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_retry_registration_is_serialized_and_never_emits_contradictory_event() {
    let fx = CloneFixture::new();

    let seed_ws = fx.parent_dir.join("retry-race-proj");
    std::fs::create_dir(&seed_ws).unwrap();
    let OpenWorkspace::Opened { project, .. } =
        fx.workbench.open(async { Ok(Some(seed_ws.clone())) }).await
    else {
        panic!("open project failed");
    };

    let (_bare, url) = fx.create_bare_repo("retry-race", &[("lib.rs", "pub fn ok() {}\n")]);
    let wb_hook = fx.workbench.clone();
    let pid_hook = project.id.clone();
    fx.service.test_hooks.lock().unwrap().before_registration = Some(Arc::new(move |_| {
        wb_hook.archive_project(&pid_hook, true).unwrap();
    }));

    let StartCloneOutcome::Started { operation: op } = fx
        .service
        .start(CloneRequest {
            url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "retry-race-cloned".into(),
            placement: ClonePlacement::AddToProject {
                project_id: project.id.clone(),
            },
        })
        .await
    else {
        panic!("start failed");
    };
    let settled = fx.service.wait_for_test(&op.id).await.unwrap();
    assert_eq!(settled.status, CloneStatus::Published);

    // 恢复项目，准备并发重试登记。
    fx.workbench.unarchive_project(&project.id).unwrap();
    fx.service.test_hooks.lock().unwrap().before_registration = None;

    let svc_for_hook = fx.service.clone();
    let second_outcome: Arc<Mutex<Option<RetryCloneRegistrationOutcome>>> =
        Arc::new(Mutex::new(None));
    let second_slot = second_outcome.clone();
    fx.service.test_hooks.lock().unwrap().on_retry_entered = Some(Arc::new(move |op_id| {
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let svc = svc_for_hook.clone();
        let id = op_id.to_owned();
        let slot = second_slot.clone();
        tokio::runtime::Handle::current().spawn(async move {
            let res = svc.retry_registration(&id, None).await;
            *slot.lock().unwrap() = Some(res);
            let _ = done_tx.send(());
        });
        done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("concurrent retry must return immediately as NotEligible");
    }));

    let first = fx.service.retry_registration(&op.id, None).await;
    assert!(
        matches!(first, RetryCloneRegistrationOutcome::Registered { .. }),
        "first retry must succeed: {first:?}"
    );
    let second = second_outcome.lock().unwrap().take().unwrap();
    assert!(
        matches!(second, RetryCloneRegistrationOutcome::NotEligible { .. }),
        "second concurrent retry must be refused as NotEligible: {second:?}"
    );

    // 核对所有流式事件不存在 `event.status != event.operation.status` 的自相矛盾状态。
    let all_events = fx.events.lock().unwrap();
    for ev in all_events.iter() {
        if let Some(ev_op) = &ev.operation {
            assert_eq!(
                ev.status, ev_op.status,
                "contradictory CloneProgressEvent: {ev:?}"
            );
        }
    }
}

/// 回归（S3.2 / 票 159）：取消真实多进程 `file://` 克隆（真实 `git` 派生 `git-upload-pack` 及同进程组子进程，
/// 协作响应 `SIGTERM` 退出，避免被忽略信号掩盖 macOS 瞬时 `EPERM` 窗口），断言完全收束并清理暂存目录、零残留。
#[tokio::test]
async fn cancel_real_multiprocess_file_clone_cleans_staging_without_eperm_retention() {
    let fx = CloneFixture::new();
    let (_bare, url) = fx.create_bare_repo(
        "slow-multiprocess",
        &[
            ("README.md", "# Multi-process file:// clone\n"),
            ("src/main.rs", "fn main() {}\n"),
        ],
    );

    let ready_file = fx.root_path.join("upload-pack.ready");
    let hook_pid_file = fx.root_path.join("upload-pack-hook.pid");
    let child_pid_file = fx.root_path.join("upload-pack-child.pid");
    // 经真实 `git-upload-pack` 的 `uploadpack.packObjectsHook` 挂住打包阶段，在同进程组内派生协作退出的子进程：
    // 取消时 `git` -> `git-upload-pack` -> hook -> child 整棵真实进程树均收到 `SIGTERM` 并协作退出。
    let hook_script = fx.write_script(
        "slow-pack-objects-hook.sh",
        &format!(
            r#"#!/bin/sh
echo $$ > "{}"
sleep 60 </dev/null >/dev/null 2>&1 &
child=$!
echo "$child" > "{}"
touch "{}"
wait "$child"
"#,
            hook_pid_file.display(),
            child_pid_file.display(),
            ready_file.display(),
        ),
    );
    std::fs::write(
        fx.home.join(".gitconfig"),
        format!(
            "[uploadpack]\n\tpackObjectsHook = {}\n",
            hook_script.display()
        ),
    )
    .unwrap();

    let started = fx
        .service
        .start(CloneRequest {
            url,
            parent_dir: fx.parent_dir.display().to_string(),
            folder_name: "slow-multiprocess-out".into(),
            placement: ClonePlacement::NewProject,
        })
        .await;
    let StartCloneOutcome::Started { operation } = started else {
        panic!("expected Started: {started:?}");
    };

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while (!ready_file.exists() || !hook_pid_file.exists() || !child_pid_file.exists())
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        ready_file.exists(),
        "real git-upload-pack must invoke packObjectsHook in the same process group"
    );

    let hook_pid: u32 = std::fs::read_to_string(&hook_pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let child_pid: u32 = std::fs::read_to_string(&child_pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let platform = durio_platform::current();
    let hook_proc = platform
        .running_process(hook_pid)
        .unwrap()
        .expect("upload-pack hook must be running before cancel");
    let child_proc = platform
        .running_process(child_pid)
        .unwrap()
        .expect("upload-pack child must be running before cancel");
    assert_eq!(
        hook_proc.group, child_proc.group,
        "git-upload-pack hook and its child must share the clone process group"
    );

    let cancelled = fx.service.cancel(&operation.id).await;
    let CancelCloneOutcome::Cancelled { operation: op } = cancelled else {
        panic!("expected Cancelled: {cancelled:?}");
    };
    assert_eq!(op.status, CloneStatus::Cancelled, "{op:?}");
    assert!(
        !op.staging_retained,
        "cancelled real multi-process file:// clone must not retain staging dir: {:?}",
        op.detail
    );
    assert!(
        fx.staging_entries().is_empty(),
        "parent dir must have zero .durio-clone-*.partial dirs, found: {:?}",
        fx.staging_entries()
    );
    assert!(
        !fx.parent_dir.join("slow-multiprocess-out").exists(),
        "final target dir must not exist after cancel"
    );
    assert!(
        platform.running_process(hook_pid).unwrap().is_none(),
        "upload-pack hook must be gone after cancel"
    );
    assert!(
        platform.running_process(child_pid).unwrap().is_none(),
        "upload-pack child must be gone after cancel"
    );
}

/// 回归（S3.2 / 票 159）：`stop_group` 返回 `Unconfirmed(PermissionDenied)` 后，在自有组长退出确认后
/// 须在 `REAP_CONFIRM_WAIT` 窗口内轮询只读复核 `confirm_owned_group`：子进程瞬时收尾消失则收束，
/// 超时仍无法核实则严格失败闭合为 `Unconfirmed`。
#[tokio::test(start_paused = true)]
async fn confirm_owned_group_after_exit_polls_transient_eperm_and_fails_closed_on_timeout() {
    use std::cell::Cell;
    use std::io;

    use durio_platform::{
        AccessFailure, ExitCause, GroupSignal, GroupStop, ProcessIdentity, RunningProcess,
        SystemLocation,
    };

    struct PostExitPlatform {
        leader_exited: bool,
        denied_polls_remaining: Cell<u32>,
    }

    impl Platform for PostExitPlatform {
        fn child_exited(&self, pid: u32) -> io::Result<bool> {
            assert_eq!(pid, 42);
            Ok(self.leader_exited)
        }
        fn process_group_members(&self, _group: u32) -> io::Result<Vec<u32>> {
            Ok(vec![])
        }
        fn process_group_alive(&self, _leader: u32) -> io::Result<bool> {
            let remaining = self.denied_polls_remaining.get();
            if remaining > 0 {
                self.denied_polls_remaining.set(remaining - 1);
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            } else {
                Ok(false)
            }
        }
        fn running_process(&self, _: u32) -> io::Result<Option<RunningProcess>> {
            Ok(None)
        }
        fn exited_member(&self, _: u32, _: u32) -> io::Result<Option<ProcessIdentity>> {
            Ok(None)
        }
        fn signal_process_group(&self, _: u32, _: GroupSignal) -> io::Result<bool> {
            unreachable!("read-only confirmation must never send signals")
        }
        fn signal_process(&self, _: u32, _: GroupSignal) -> io::Result<bool> {
            unreachable!("read-only confirmation must never send signals")
        }
        fn node_executable(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn create_private_dir(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn exclude_from_backup(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn own_process_group(&self, _: &mut tokio::process::Command) {
            unreachable!()
        }
        fn own_session(&self, _: &mut tokio::process::Command, _: bool, _: std::os::fd::OwnedFd) {
            unreachable!()
        }
        fn session_members(&self, _: u32) -> io::Result<Vec<u32>> {
            unreachable!()
        }
        fn listening_sockets(&self, _: u32) -> io::Result<Vec<std::net::SocketAddr>> {
            unreachable!()
        }
        fn open_terminal(&self, _: u16, _: u16) -> io::Result<durio_platform::Terminal> {
            unreachable!()
        }
        fn resize_terminal(
            &self,
            _: std::os::fd::BorrowedFd<'_>,
            _: u16,
            _: u16,
        ) -> io::Result<()> {
            unreachable!()
        }
        fn exit_cause(&self, _: std::process::ExitStatus) -> ExitCause {
            unreachable!()
        }
        fn wait_child_exited(&self, _: u32) -> io::Result<()> {
            unreachable!()
        }
        fn user_home(&self) -> io::Result<PathBuf> {
            unreachable!()
        }
        fn login_shell(&self) -> io::Result<PathBuf> {
            unreachable!()
        }
        fn user_id(&self) -> u32 {
            unreachable!()
        }
        fn credential_store(&self, _: &Path) -> PathBuf {
            unreachable!()
        }
        fn system_location(&self, _: &Path) -> Option<SystemLocation> {
            unreachable!()
        }
        fn access_failure(&self, _: &io::Error) -> AccessFailure {
            unreachable!()
        }
        fn directory_identity(&self, _: &Path, _: &std::fs::Metadata) -> io::Result<Identified> {
            unreachable!()
        }
        fn open_externally(&self, _: &Path, _: bool) -> io::Result<()> {
            unreachable!()
        }
        fn rename_exclusive(&self, _: &Path, _: &Path) -> io::Result<()> {
            unreachable!()
        }
        fn move_to_trash(&self, _: &Path) -> io::Result<()> {
            unreachable!()
        }
    }

    let denied = |forced| GroupStop::Unconfirmed {
        kind: io::ErrorKind::PermissionDenied,
        detail: "无法查看进程组成员：Operation not permitted (os error 1)".into(),
        forced,
    };

    // 1. 瞬时 EPERM 在 REAP_CONFIRM_WAIT 内消散（前 3 次拒绝，第 4 次 ESRCH）→ 收束并保留 forced 标志。
    for forced in [false, true] {
        let transient = PostExitPlatform {
            leader_exited: true,
            denied_polls_remaining: Cell::new(3),
        };
        let started = tokio::time::Instant::now();
        let confirmed = super::confirm_owned_group_after_exit(
            &transient,
            42,
            denied(forced),
            Duration::from_millis(50),
        )
        .await;
        assert_eq!(confirmed, GroupStop::Collected { forced });
        assert_eq!(started.elapsed(), super::REAP_CONFIRM_POLL * 3);
    }

    // 2. 持续 EPERM 超过 REAP_CONFIRM_WAIT → 严格失败闭合为 Unconfirmed。
    let persistent = PostExitPlatform {
        leader_exited: true,
        denied_polls_remaining: Cell::new(u32::MAX),
    };
    let started = tokio::time::Instant::now();
    let unconfirmed = super::confirm_owned_group_after_exit(
        &persistent,
        42,
        denied(false),
        Duration::from_millis(50),
    )
    .await;
    assert_eq!(unconfirmed, denied(false));
    assert_eq!(started.elapsed(), super::REAP_CONFIRM_WAIT);

    // 3. 组长在 kill_wait 内未退出 → 严格失败闭合为 Unconfirmed，不进入已退出复核。
    let still_running = PostExitPlatform {
        leader_exited: false,
        denied_polls_remaining: Cell::new(0),
    };
    let started = tokio::time::Instant::now();
    let unconfirmed_leader = super::confirm_owned_group_after_exit(
        &still_running,
        42,
        denied(true),
        Duration::from_millis(25),
    )
    .await;
    assert_eq!(unconfirmed_leader, denied(true));
    assert_eq!(started.elapsed(), Duration::from_millis(25));
}
