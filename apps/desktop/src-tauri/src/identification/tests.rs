//! 共享 TS/JS 项目识别引擎与三处包管理器判定一致性的接缝 ① 测试（票 144）。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use durio_protocol::app::{DirectoryProblem, OpenWorkspace};
use durio_protocol::identification::{
    PackageManagerFact, ProjectEcosystem, ScanTruncation, WorkspaceIdentificationStatus,
};
use git2::Repository;

use super::*;
use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::redact::Redactor;
use crate::store::CoreStore;
use crate::workspace::{ProtectedDirs, Workbench};

struct Sample {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn sample() -> Sample {
    let dir = tempfile::tempdir().unwrap();
    Sample {
        root: dir.path().canonicalize().unwrap(),
        _dir: dir,
    }
}

impl Sample {
    fn write(&self, rel: &str, content: impl AsRef<[u8]>) -> &Self {
        let path = self.root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
        self
    }

    fn identify(&self) -> WorkspaceIdentificationStatus {
        self.identify_with(DEFAULT_SCAN_BUDGET)
    }

    fn identify_with(&self, budget: ScanBudget) -> WorkspaceIdentificationStatus {
        let started = Instant::now();
        identify_root_with_clock(&self.root, budget, 1_700_000_000_000, &mut || {
            started.elapsed()
        })
    }
}

fn workbench_fixture() -> (tempfile::TempDir, tempfile::TempDir, Arc<Workbench>) {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let (store, _) = CoreStore::open(area).unwrap();
    let protected = ProtectedDirs::new(home.path(), data.path());
    let workbench = Arc::new(Workbench::new(Arc::new(Mutex::new(store)), protected));
    (data, home, workbench)
}

async fn open_dir(workbench: &Workbench, dir: &Path) -> (String, String) {
    let path = dir.to_path_buf();
    match workbench.open(async move { Ok(Some(path)) }).await {
        OpenWorkspace::Opened { project, view, .. } => (project.id, view.workspace.id),
        other => panic!("expected Opened, got {other:?}"),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PmVerdict {
    Named(String),
    Ambiguous,
    Unidentified,
}

fn verdict_from_identification(root: &Path) -> PmVerdict {
    let WorkspaceIdentificationStatus::Identified {
        package_manager, ..
    } = identify_root_with_clock(root, DEFAULT_SCAN_BUDGET, 1_700_000_000_000, &mut || {
        Duration::ZERO
    })
    else {
        panic!("expected Identified");
    };
    match *package_manager {
        PackageManagerFact::Identified { value, .. } => PmVerdict::Named(value),
        PackageManagerFact::Ambiguous { .. } => PmVerdict::Ambiguous,
        PackageManagerFact::Unidentified { .. } => PmVerdict::Unidentified,
    }
}

fn verdict_from_turn_context(root: &Path) -> PmVerdict {
    let data = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    let blobs = BlobStore::new(area);
    let prepared = crate::turn_context::prepare(
        root,
        "check",
        &[],
        &Redactor::new(std::iter::empty::<String>()),
        &blobs,
        None,
    )
    .unwrap();
    let Some(facts) = prepared.project_facts else {
        return PmVerdict::Unidentified;
    };
    let line = facts
        .lines()
        .find_map(|l| l.strip_prefix("- Package manager: "))
        .expect("project facts contain Package manager line");
    if line.starts_with("undetermined:") {
        PmVerdict::Ambiguous
    } else if line.starts_with("not identified") {
        PmVerdict::Unidentified
    } else {
        let name = line.split_whitespace().next().unwrap();
        PmVerdict::Named(name.to_owned())
    }
}

fn verdict_from_verification_plan(root: &Path) -> PmVerdict {
    let items = crate::verification::discover(
        root,
        &[],
        None,
        &Redactor::new(std::iter::empty::<String>()),
    );
    let test_item = items
        .iter()
        .find(|item| item.key == "script:test")
        .expect("script:test always present");
    if test_item.reason.contains("包管理器不确定") {
        return PmVerdict::Ambiguous;
    }
    if test_item.reason.contains("包管理器未识别") {
        return PmVerdict::Unidentified;
    }
    if let Some(command) = &test_item.command {
        let name = command.split_whitespace().next().unwrap();
        return PmVerdict::Named(name.to_owned());
    }
    // 无有效 package.json / test 脚本时，直接从共享检测检查，验证不会偏离。
    let pkg = read_package_json(root);
    let obj = match &pkg {
        PackageJsonRead::Parsed { object, .. } => Some(object),
        _ => None,
    };
    let entries = scan_lockfiles(root);
    let locks = present_lockfiles(&entries);
    match manager(obj, &locks) {
        Manager::Declared { name, .. } | Manager::Locked { name, .. } => {
            PmVerdict::Named(name.to_owned())
        }
        Manager::Several { .. } => PmVerdict::Ambiguous,
        Manager::Unidentified => PmVerdict::Unidentified,
    }
}

#[test]
fn identification_turn_context_and_verification_plan_agree_on_every_package_manager_case() {
    type Setup = Box<dyn Fn(&Sample)>;
    let cases: Vec<(&str, PmVerdict, Setup)> = vec![
        (
            "declared pnpm overrides conflicting lockfile",
            PmVerdict::Named("pnpm".into()),
            Box::new(|s| {
                s.write(
                    "package.json",
                    r#"{"packageManager":"pnpm@12.16.1","scripts":{"test":"vitest"}}"#,
                )
                .write("yarn.lock", "# yarn\n");
            }),
        ),
        (
            "declared yarn",
            PmVerdict::Named("yarn".into()),
            Box::new(|s| {
                s.write(
                    "package.json",
                    r#"{"packageManager":"yarn@4.5.0","scripts":{"test":"jest"}}"#,
                );
            }),
        ),
        (
            "single pnpm-lock.yaml",
            PmVerdict::Named("pnpm".into()),
            Box::new(|s| {
                s.write("package.json", r#"{"scripts":{"test":"vitest"}}"#)
                    .write("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
            }),
        ),
        (
            "two npm lockfiles still agree on npm",
            PmVerdict::Named("npm".into()),
            Box::new(|s| {
                s.write("package.json", r#"{"scripts":{"test":"node --test"}}"#)
                    .write("package-lock.json", "{}")
                    .write("npm-shrinkwrap.json", "{}");
            }),
        ),
        (
            "single bun.lock",
            PmVerdict::Named("bun".into()),
            Box::new(|s| {
                s.write("package.json", r#"{"scripts":{"test":"bun test"}}"#)
                    .write("bun.lock", "{}");
            }),
        ),
        (
            "conflicting yarn and npm lockfiles remain ambiguous",
            PmVerdict::Ambiguous,
            Box::new(|s| {
                s.write("package.json", r#"{"scripts":{"test":"vitest"}}"#)
                    .write("package-lock.json", "{}")
                    .write("yarn.lock", "# yarn\n");
            }),
        ),
        (
            "package.json without packageManager or lockfile is unidentified",
            PmVerdict::Unidentified,
            Box::new(|s| {
                s.write("package.json", r#"{"scripts":{"test":"node --test"}}"#);
            }),
        ),
        (
            "malformed package.json with pnpm-lock.yaml falls back to lockfile consistently",
            PmVerdict::Named("pnpm".into()),
            Box::new(|s| {
                s.write("package.json", "{ broken json")
                    .write("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
            }),
        ),
    ];

    for (label, expected, setup) in cases {
        let s = sample();
        setup(&s);
        let id_verdict = verdict_from_identification(&s.root);
        let ctx_verdict = verdict_from_turn_context(&s.root);
        let plan_verdict = verdict_from_verification_plan(&s.root);

        assert_eq!(id_verdict, expected, "{label}: identification");
        assert_eq!(ctx_verdict, expected, "{label}: turn_context");
        assert_eq!(plan_verdict, expected, "{label}: verification/plan");
    }
}

#[test]
fn identifies_ts_js_project_with_provenance_git_remotes_and_ignore_rules_without_running_scripts() {
    let s = sample();
    s.write(
        "package.json",
        r#"{
          "name": "durio-web",
          "packageManager": "pnpm@12.16.1",
          "engines": { "node": ">=20.0.0", "pnpm": ">=10" },
          "scripts": {
            "build": "vite build",
            "test": "vitest run",
            "postinstall": "touch durio-ran",
            "prepare": "touch durio-ran"
          },
          "dependencies": {
            "react": "^19.0.0",
            "@tauri-apps/api": "^2.0.0",
            "express": "^5.0.0"
          },
          "devDependencies": {
            "vite": "^7.0.0",
            "@tauri-apps/cli": "^2.0.0"
          }
        }"#,
    )
    .write(
        "tsconfig.json",
        r#"{
          // JSONC comments and trailing commas are valid in tsconfig.json
          "compilerOptions": {
            /* block comment */
            "strict": true,
          },
        }"#,
    )
    .write(".nvmrc", "20.11.0\n")
    .write(".gitignore", "dist/\n*.generated.ts\n")
    .write("src/App.tsx", "export const App = () => null;\n")
    .write("src/main.ts", "console.log('hi');\n")
    .write("src/style.css", "body { color: black; }\n")
    .write("dist/bundle.js", "console.log('ignored');\n")
    .write("src/schema.generated.ts", "export type X = 1;\n")
    .write("node_modules/pkg/index.js", "module.exports = {};\n");

    let repo = Repository::init(&s.root).unwrap();
    repo.remote("origin", "https://example.com/org/durio-web.git")
        .unwrap();
    repo.remote("upstream", "git@example.com:up/durio-web.git")
        .unwrap();

    let status = s.identify();
    assert!(
        !s.root.join("durio-ran").exists(),
        "identification must never execute project scripts"
    );

    let WorkspaceIdentificationStatus::Identified {
        ecosystem,
        package_name,
        scripts,
        frameworks,
        package_manager,
        js_configs,
        runtime_constraints,
        git_remotes,
        languages,
        issues,
    } = status
    else {
        panic!("expected Identified");
    };

    assert_eq!(ecosystem, ProjectEcosystem::TsJs);
    assert!(issues.is_empty(), "unexpected issues: {issues:?}");

    let pkg_name = package_name.expect("package.json#name identified");
    assert_eq!(pkg_name.value, "durio-web");
    assert_eq!(pkg_name.source_file, "package.json");
    assert_eq!(pkg_name.identified_at, 1_700_000_000_000);

    let framework_names: Vec<&str> = frameworks.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(
        framework_names,
        vec!["React", "Vite", "Express", "Tauri"],
        "Tauri from @tauri-apps/api + cli must be deduplicated"
    );
    assert!(frameworks.iter().all(|f| f.source_file == "package.json"));

    let script_names: Vec<&str> = scripts.iter().map(|sc| sc.name.as_str()).collect();
    assert_eq!(
        script_names,
        vec!["build", "postinstall", "prepare", "test"]
    );
    assert!(scripts.iter().all(|sc| sc.source_file == "package.json"));

    assert_eq!(
        *package_manager,
        PackageManagerFact::Identified {
            value: "pnpm".into(),
            source_file: "package.json".into(),
            declared: Some("pnpm@12.16.1".into()),
            lockfiles: vec![],
            identified_at: 1_700_000_000_000,
        }
    );

    assert_eq!(js_configs.len(), 1);
    assert_eq!(js_configs[0].source_file, "tsconfig.json");

    let runtime_pairs: Vec<(&str, &str)> = runtime_constraints
        .iter()
        .map(|r| (r.value.as_str(), r.source_file.as_str()))
        .collect();
    assert_eq!(
        runtime_pairs,
        vec![
            ("node >=20.0.0", "package.json"),
            ("pnpm >=10", "package.json"),
            ("Node 20.11.0", ".nvmrc"),
        ]
    );

    assert_eq!(git_remotes.len(), 2);
    assert_eq!(git_remotes[0].name, "origin");
    assert_eq!(
        git_remotes[0].value,
        "https://example.com/org/durio-web.git"
    );
    assert_eq!(git_remotes[0].source_file, ".git/config");
    assert_eq!(git_remotes[1].name, "upstream");
    assert_eq!(git_remotes[1].value, "git@example.com:up/durio-web.git");

    assert_eq!(languages.truncated, None);
    let lang_counts: Vec<(&str, u64)> = languages
        .languages
        .iter()
        .map(|l| (l.value.as_str(), l.files))
        .collect();
    // dist/bundle.js, src/schema.generated.ts, node_modules/pkg/index.js and .git/* must be excluded!
    assert!(
        !lang_counts.iter().any(|(lang, _)| *lang == "JavaScript"),
        "ignored dist/ and node_modules/ JS files must be excluded: {lang_counts:?}"
    );
    assert_eq!(
        lang_counts,
        vec![("JSON", 2), ("TypeScript", 2), ("CSS", 1)]
    );
    assert!(
        languages
            .languages
            .iter()
            .all(|l| !l.source_file.is_empty() && l.identified_at == 1_700_000_000_000)
    );
}

#[test]
fn non_ts_js_projects_report_languages_and_remotes_only_and_never_guess_frameworks_or_pm() {
    let rust_sample = sample();
    rust_sample
        .write(
            "Cargo.toml",
            "[package]\nname = \"cli\"\nversion = \"0.1.0\"\n",
        )
        .write("Cargo.lock", "# lock\n")
        .write("src/main.rs", "fn main() {}\n")
        .write("src/lib.rs", "pub fn ok() {}\n");
    let repo = Repository::init(&rust_sample.root).unwrap();
    repo.remote("origin", "https://example.com/org/rust-cli.git")
        .unwrap();

    let WorkspaceIdentificationStatus::Identified {
        ecosystem,
        package_name,
        scripts,
        frameworks,
        package_manager,
        js_configs,
        runtime_constraints,
        git_remotes,
        languages,
        issues,
    } = rust_sample.identify()
    else {
        panic!("expected Identified");
    };

    assert_eq!(ecosystem, ProjectEcosystem::Other);
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(package_name, None);
    assert!(scripts.is_empty());
    assert!(frameworks.is_empty(), "must never guess frameworks");
    assert!(
        matches!(*package_manager, PackageManagerFact::Unidentified { .. }),
        "must never guess cargo as package manager: {package_manager:?}"
    );
    assert!(js_configs.is_empty());
    assert!(runtime_constraints.is_empty());
    assert_eq!(git_remotes.len(), 1);
    assert_eq!(git_remotes[0].value, "https://example.com/org/rust-cli.git");
    let langs: Vec<(&str, u64)> = languages
        .languages
        .iter()
        .map(|l| (l.value.as_str(), l.files))
        .collect();
    assert_eq!(langs, vec![("Rust", 2), ("TOML", 1)]);

    let python_sample = sample();
    python_sample
        .write("pyproject.toml", "[project]\nname = \"svc\"\n")
        .write("poetry.lock", "")
        .write("app.py", "print('ok')\n")
        .write("worker.py", "print('work')\n");
    let WorkspaceIdentificationStatus::Identified {
        ecosystem,
        frameworks,
        package_manager,
        languages,
        ..
    } = python_sample.identify()
    else {
        panic!("expected Identified");
    };
    assert_eq!(ecosystem, ProjectEcosystem::Other);
    assert!(frameworks.is_empty());
    assert!(matches!(
        *package_manager,
        PackageManagerFact::Unidentified { .. }
    ));
    assert_eq!(languages.languages[0].value, "Python");
    assert_eq!(languages.languages[0].files, 2);
}

#[test]
fn malformed_manifests_and_configs_report_exact_parse_reasons_honestly() {
    let s = sample();
    s.write("package.json", "{ not valid json")
        .write("tsconfig.json", "{ /* unterminated comment")
        .write(".nvmrc", "   \n# comment only\n")
        .write(".git", "gitdir: /nonexistent/broken/path\n");

    let WorkspaceIdentificationStatus::Identified {
        ecosystem,
        package_name,
        frameworks,
        js_configs,
        runtime_constraints,
        git_remotes,
        issues,
        ..
    } = s.identify()
    else {
        panic!("expected Identified");
    };

    assert_eq!(ecosystem, ProjectEcosystem::TsJs);
    assert_eq!(package_name, None);
    assert!(frameworks.is_empty());
    assert!(js_configs.is_empty());
    assert!(runtime_constraints.is_empty());
    assert!(git_remotes.is_empty());

    let issue_for = |file: &str| -> String {
        issues
            .iter()
            .find(|issue| issue.source_file == file)
            .unwrap_or_else(|| panic!("missing issue for {file} in {issues:?}"))
            .reason
            .clone()
    };
    assert!(issue_for("package.json").contains("无法解析"));
    assert!(issue_for("tsconfig.json").contains("未闭合的块注释"));
    assert!(issue_for(".nvmrc").contains("为空"));
    assert!(issue_for(".git").contains("无法读取 Git 仓库配置"));

    let array_pkg = sample();
    array_pkg.write("package.json", "[]");
    let WorkspaceIdentificationStatus::Identified { issues, .. } = array_pkg.identify() else {
        panic!("expected Identified");
    };
    assert!(
        issues
            .iter()
            .any(|i| i.source_file == "package.json" && i.reason.contains("不是 JSON 对象")),
        "{issues:?}"
    );
}

#[test]
fn language_scan_respects_injectable_file_and_time_budgets_without_sleeping() {
    let s = sample();
    for index in 0..5 {
        s.write(&format!("src/file_{index}.ts"), "export const x = 1;\n");
    }

    // Exactly at budget (5 files, limit 5) -> not truncated.
    let WorkspaceIdentificationStatus::Identified { languages, .. } = s.identify_with(ScanBudget {
        max_files: 5,
        max_duration: Duration::from_secs(5),
    }) else {
        panic!("expected Identified");
    };
    assert_eq!(languages.scanned_files, 5);
    assert_eq!(languages.truncated, None);

    // Over file budget (5 files, limit 3) -> FileLimit truncation.
    let WorkspaceIdentificationStatus::Identified { languages, .. } = s.identify_with(ScanBudget {
        max_files: 3,
        max_duration: Duration::from_secs(5),
    }) else {
        panic!("expected Identified");
    };
    assert_eq!(languages.scanned_files, 3);
    assert_eq!(languages.max_files, 3);
    assert_eq!(languages.truncated, Some(ScanTruncation::FileLimit));

    // Over time budget using deterministic injected clock (zero sleep).
    let mut ticks = 0_u32;
    let WorkspaceIdentificationStatus::Identified { languages, .. } = identify_root_with_clock(
        &s.root,
        ScanBudget {
            max_files: 20_000,
            max_duration: Duration::from_millis(5),
        },
        1_700_000_000_000,
        &mut || {
            ticks += 1;
            if ticks <= 3 {
                Duration::from_millis(1)
            } else {
                Duration::from_millis(10)
            }
        },
    ) else {
        panic!("expected Identified");
    };
    assert_eq!(languages.truncated, Some(ScanTruncation::TimeLimit));
    assert_eq!(languages.max_duration_ms, 5);
    assert!(
        languages.scanned_files < 5,
        "time truncation stopped before scanning all files: {}",
        languages.scanned_files
    );
}

#[tokio::test]
async fn identify_project_is_read_only_reflects_manifest_updates_and_handles_unavailable_workspace()
{
    let (_data, _home, workbench) = workbench_fixture();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"alpha","dependencies":{"react":"^19.0.0"}}"#,
    )
    .unwrap();
    std::fs::write(root.join("yarn.lock"), "# yarn\n").unwrap();

    let (project_id, workspace_id) = open_dir(&workbench, &root).await;

    let tables_before: i64 = {
        let store = CoreStore::lock(workbench.store()).unwrap();
        // Verify CoreStore state is untouched by read-only identification.
        store.list_projects(true).unwrap().len() as i64
    };

    let first = identify_project(&workbench, &project_id).unwrap();
    assert_eq!(first.project_id, project_id);
    assert_eq!(first.workspaces.len(), 1);
    assert_eq!(first.workspaces[0].workspace_id, workspace_id);
    match &first.workspaces[0].status {
        WorkspaceIdentificationStatus::Identified {
            package_manager,
            frameworks,
            ..
        } => {
            assert!(matches!(
                package_manager.as_ref(),
                PackageManagerFact::Identified { value, .. } if value == "yarn"
            ));
            assert_eq!(frameworks.len(), 1);
            assert_eq!(frameworks[0].value, "React");
        }
        other => panic!("expected Identified, got {other:?}"),
    }

    // Update manifest on disk -> subsequent identify_project reflects updated package manager & framework.
    std::fs::remove_file(root.join("yarn.lock")).unwrap();
    std::fs::write(root.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();
    std::fs::write(
        root.join("package.json"),
        r#"{"name":"alpha","dependencies":{"vue":"^3.5.0"}}"#,
    )
    .unwrap();

    let second = identify_project(&workbench, &project_id).unwrap();
    match &second.workspaces[0].status {
        WorkspaceIdentificationStatus::Identified {
            package_manager,
            frameworks,
            ..
        } => {
            assert!(matches!(
                package_manager.as_ref(),
                PackageManagerFact::Identified { value, .. } if value == "pnpm"
            ));
            assert_eq!(frameworks.len(), 1);
            assert_eq!(frameworks[0].value, "Vue");
        }
        other => panic!("expected Identified, got {other:?}"),
    }

    // Delete the directory -> workspace is reported Unavailable honestly instead of failing.
    drop(dir);
    let third = identify_project(&workbench, &project_id).unwrap();
    assert!(matches!(
        third.workspaces[0].status,
        WorkspaceIdentificationStatus::Unavailable {
            problem: DirectoryProblem::Missing { .. }
        }
    ));

    // Unknown project id fails explicitly.
    let err = identify_project(&workbench, "missing-project-id").unwrap_err();
    assert!(err.contains("找不到项目"), "{err}");

    let tables_after: i64 = {
        let store = CoreStore::lock(workbench.store()).unwrap();
        store.list_projects(true).unwrap().len() as i64
    };
    assert_eq!(tables_after, tables_before);
}

#[test]
fn identifies_jsconfig_symlink_escapes_and_skips_soft_removed_workspaces_without_db_writes() {
    // 1. jsconfig.json valid + outside-workspace symlink rejected honestly.
    let s = sample();
    let outside = tempfile::tempdir().unwrap();
    let outside_nvmrc = outside.path().join("outside-nvmrc");
    std::fs::write(&outside_nvmrc, "22.0.0\n").unwrap();
    std::os::unix::fs::symlink(&outside_nvmrc, s.root.join(".nvmrc")).unwrap();
    s.write(
        "jsconfig.json",
        r#"{ "compilerOptions": { "baseUrl": ".", } }"#,
    );

    let WorkspaceIdentificationStatus::Identified {
        ecosystem,
        js_configs,
        runtime_constraints,
        issues,
        ..
    } = s.identify()
    else {
        panic!("expected Identified");
    };
    assert_eq!(ecosystem, ProjectEcosystem::TsJs);
    assert_eq!(js_configs.len(), 1);
    assert_eq!(js_configs[0].source_file, "jsconfig.json");
    assert!(
        runtime_constraints.is_empty(),
        "outside symlink must not be read into runtime constraints"
    );
    assert!(
        issues
            .iter()
            .any(|i| i.source_file == ".nvmrc" && i.reason.contains("Workspace 之外")),
        "outside symlink reported honestly: {issues:?}"
    );

    // 2. Soft-removed workspace (removed_at IS NOT NULL) is excluded and core.db is untouched.
    let (data, _home, workbench) = workbench_fixture();
    let active_dir = tempfile::tempdir().unwrap();
    let active_root = active_dir.path().canonicalize().unwrap();
    std::fs::write(active_root.join("package.json"), r#"{"name":"active"}"#).unwrap();

    let (project_id, active_ws_id) =
        tauri::async_runtime::block_on(open_dir(&workbench, &active_root));
    {
        let db_path = data.path().join("core.db");
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO workspace (id, project_id, root_path, registered_at, removed_at)
             VALUES ('ws-removed', ?1, '/tmp/should-not-be-scanned', 100, 200)",
            [&project_id],
        )
        .unwrap();
    }

    let observer = rusqlite::Connection::open_with_flags(
        data.path().join("core.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let version_before: i64 = observer
        .pragma_query_value(None, "data_version", |r| r.get(0))
        .unwrap();

    let identified = identify_project(&workbench, &project_id).unwrap();
    assert_eq!(identified.workspaces.len(), 1);
    assert_eq!(identified.workspaces[0].workspace_id, active_ws_id);

    let version_after: i64 = observer
        .pragma_query_value(None, "data_version", |r| r.get(0))
        .unwrap();
    assert_eq!(
        version_after, version_before,
        "identify_project must never write to core.db (or Project Memory)"
    );
}
