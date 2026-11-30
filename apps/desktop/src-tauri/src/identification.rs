//! 共享的 TS/JS 项目识别引擎与项目清单／包管理器单一判定来源（票 144；规格 141 §1.4、票 22 Q4）。
//!
//! 职责边界：
//! - **单一事实来源**：`PACKAGE_JSON`、`LOCKFILES`、`read_package_json`、`scan_lockfiles` 与 `manager()`
//!   只在此模块定义，由 `identification`、`turn_context` 与 `verification::plan` 共同调用；
//! - **严格只读**：只读取项目活动（未移除）Workspace 的清单、配置文件、Git 配置（经 `git2` 进程内只读，
//!   不启动 `git` 子进程）与目录扩展名统计，绝不执行任何项目脚本，也永不写入 Project Memory；
//! - **诚实边界**：非 TS/JS 生态只报告语言占比与 Git 远端，框架与包管理器明确返回「未识别」，绝不猜测；
//!   清单损坏（如非法 JSON）如实报告失败原因；目录遍历复用 `project_files::walker`（遵守忽略规则并排除
//!   `.git` 与 `node_modules`），超预算（默认 ≤ 20,000 文件、≤ 5 秒）时诚实标注截断原因。

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use durio_protocol::app::{DirectoryState, FileVersion, Workspace};
use durio_protocol::identification::{
    IdentificationIssue, IdentifiedFact, IdentifiedGitRemote, IdentifiedScript, LanguageBreakdown,
    LanguageShare, PackageManagerFact, ProjectEcosystem, ProjectIdentification, ScanTruncation,
    WorkspaceIdentification, WorkspaceIdentificationStatus,
};
use serde_json::{Map, Value};

use crate::editor::{Decoded, decode};
use crate::shared::now_millis;
use crate::store::CoreStore;
use crate::turn_context::{Found, read_in};
use crate::workspace::{Workbench, directory_state};

pub(crate) const PACKAGE_JSON: &str = "package.json";
const TSCONFIG_JSON: &str = "tsconfig.json";
const JSCONFIG_JSON: &str = "jsconfig.json";
const NVMRC: &str = ".nvmrc";
const LANGUAGE_SCAN_SOURCE: &str = "目录文件扩展名扫描";

/// 根目录的 JS 锁文件与所属包管理器（单一来源，供 `identification`、`turn_context`、`verification` 共用）。
pub(crate) const LOCKFILES: [(&str, &str); 6] = [
    ("pnpm-lock.yaml", "pnpm"),
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];

const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];

/// 已知的 TS/JS 框架依赖映射（按确定顺序去重，仅匹配精确包名，不做模糊猜测）。
const KNOWN_FRAMEWORKS: [(&str, &str); 22] = [
    ("react", "React"),
    ("next", "Next.js"),
    ("vite", "Vite"),
    ("vue", "Vue"),
    ("nuxt", "Nuxt"),
    ("svelte", "Svelte"),
    ("@sveltejs/kit", "SvelteKit"),
    ("astro", "Astro"),
    ("express", "Express"),
    ("@nestjs/core", "NestJS"),
    ("fastify", "Fastify"),
    ("electron", "Electron"),
    ("@tauri-apps/api", "Tauri"),
    ("@tauri-apps/cli", "Tauri"),
    ("solid-js", "SolidJS"),
    ("@angular/core", "Angular"),
    ("remix", "Remix"),
    ("@remix-run/react", "Remix"),
    ("hono", "Hono"),
    ("koa", "Koa"),
    ("react-native", "React Native"),
    ("expo", "Expo"),
];

/// 目录语言占比扫描的预算上限（票 23 默认值：≤ 20,000 文件、≤ 5 秒；测试可注入更小上限）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanBudget {
    pub max_files: usize,
    pub max_duration: Duration,
}

pub const DEFAULT_SCAN_BUDGET: ScanBudget = ScanBudget {
    max_files: 20_000,
    max_duration: Duration::from_secs(5),
};

/// `package.json` 的共享只读解析结果（与 `turn_context`、`verification/plan` 共用）。
pub(crate) enum PackageJsonRead {
    Absent,
    Problem {
        version: Option<FileVersion>,
        reason: String,
    },
    Parsed {
        bytes: Vec<u8>,
        version: FileVersion,
        object: Map<String, Value>,
    },
}

/// 根目录锁文件的读取结果。
pub(crate) struct LockfileEntry {
    pub name: &'static str,
    pub manager: &'static str,
    pub outcome: LockfileOutcome,
}

pub(crate) enum LockfileOutcome {
    Present(FileVersion),
    Problem(String),
}

/// 包管理器的唯一判断结果（供项目识别、Turn 上下文项目事实与 Verification Plan 共用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Manager<'a> {
    /// `package.json#packageManager` 字段声明：规范名与字段原文。
    Declared { name: &'a str, field: &'a str },
    /// 只有一种包管理器的锁文件。
    Locked { name: &'a str, files: Vec<&'a str> },
    /// 既无有效 `packageManager` 声明，也无锁文件。
    Unidentified,
    /// 几种包管理器的锁文件并存，无法唯一确定。
    Several { files: Vec<&'a str> },
}

/// 读取并解析 `root/package.json`（只读、限制在 `root` 内且受读取上限约束）。
pub(crate) fn read_package_json(root: &Path) -> PackageJsonRead {
    match read_in(root, PACKAGE_JSON) {
        Found::Absent => PackageJsonRead::Absent,
        Found::Problem(reason) => PackageJsonRead::Problem {
            version: None,
            reason,
        },
        Found::Bytes(bytes, version) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(object)) => PackageJsonRead::Parsed {
                bytes,
                version,
                object,
            },
            Ok(_) => PackageJsonRead::Problem {
                version: Some(version),
                reason: "无法解析：不是 JSON 对象".into(),
            },
            Err(error) => PackageJsonRead::Problem {
                version: Some(version),
                reason: format!("无法解析：{error}"),
            },
        },
    }
}

/// 扫描 `root` 下的全部已知 JS 锁文件（存在则读取版本，不可读则保留失败原因）。
pub(crate) fn scan_lockfiles(root: &Path) -> Vec<LockfileEntry> {
    let mut found = Vec::new();
    for (name, manager) in LOCKFILES {
        match read_in(root, name) {
            Found::Absent => continue,
            Found::Bytes(_, version) => found.push(LockfileEntry {
                name,
                manager,
                outcome: LockfileOutcome::Present(version),
            }),
            Found::Problem(reason) => found.push(LockfileEntry {
                name,
                manager,
                outcome: LockfileOutcome::Problem(reason),
            }),
        }
    }
    found
}

/// 过滤出可正常读取的锁文件 `(文件名, 包管理器名)` 列表。
pub(crate) fn present_lockfiles(entries: &[LockfileEntry]) -> Vec<(&'static str, &'static str)> {
    entries
        .iter()
        .filter_map(|entry| match entry.outcome {
            LockfileOutcome::Present(_) => Some((entry.name, entry.manager)),
            LockfileOutcome::Problem(_) => None,
        })
        .collect()
}

/// 包管理器唯一判定：`package.json#packageManager` 优先；否则看锁文件，只有一种时采用，多种并存时不猜测。
pub(crate) fn manager<'a>(
    package: Option<&'a Map<String, Value>>,
    locks: &[(&'a str, &'a str)],
) -> Manager<'a> {
    let declared = package
        .and_then(|p| p.get("packageManager"))
        .and_then(Value::as_str);
    if let Some(field) = declared
        && let Some(name) = field.split('@').next().filter(|n| MANAGERS.contains(n))
    {
        return Manager::Declared { name, field };
    }
    let files: Vec<&str> = locks.iter().map(|(file, _)| *file).collect();
    let mut managers: Vec<&str> = locks.iter().map(|(_, manager)| *manager).collect();
    managers.sort_unstable();
    managers.dedup();
    match managers.as_slice() {
        [] => Manager::Unidentified,
        [one] => Manager::Locked { name: one, files },
        _ => Manager::Several { files },
    }
}

/// 对项目 `project_id` 下的全部活动（未移除）Workspace 执行只读识别（默认预算：≤ 20,000 文件、≤ 5 秒）。
pub fn identify_project(
    workbench: &Workbench,
    project_id: &str,
) -> Result<ProjectIdentification, String> {
    identify_project_with(workbench, project_id, DEFAULT_SCAN_BUDGET)
}

/// 可注入扫描预算的项目识别入口（供宿主与测试共用）。
pub(crate) fn identify_project_with(
    workbench: &Workbench,
    project_id: &str,
    budget: ScanBudget,
) -> Result<ProjectIdentification, String> {
    // 读取项目与活动 Workspace 登记后立即释放核心库锁，避免阻塞期间做磁盘扫描。
    let record = {
        let store = CoreStore::lock(workbench.store())?;
        store
            .list_projects(true)
            .map_err(|error| format!("读取项目失败：{error}"))?
            .into_iter()
            .find(|record| record.project.id == project_id)
    }
    .ok_or_else(|| format!("找不到项目 {project_id}"))?;

    let workspaces = record
        .workspaces
        .into_iter()
        .map(|(workspace, recorded)| identify_registered_workspace(workspace, recorded, budget))
        .collect();

    Ok(ProjectIdentification {
        project_id: record.project.id,
        project_name: record.project.name,
        identified_at: now_millis(),
        workspaces,
    })
}

fn identify_registered_workspace(
    workspace: Workspace,
    recorded: Option<durio_platform::DirectoryIdentity>,
    budget: ScanBudget,
) -> WorkspaceIdentification {
    let label = workspace_label(&workspace.root_path);
    let identified_at = now_millis();
    let status = match directory_state(&workspace.root_path, recorded) {
        DirectoryState::Unavailable { problem } => {
            WorkspaceIdentificationStatus::Unavailable { problem }
        }
        DirectoryState::Available { .. } => {
            let started = Instant::now();
            identify_root_with_clock(
                Path::new(&workspace.root_path),
                budget,
                identified_at,
                &mut || started.elapsed(),
            )
        }
    };
    WorkspaceIdentification {
        workspace_id: workspace.id,
        root_path: workspace.root_path,
        label,
        identified_at,
        status,
    }
}

/// 对已确认存在的目录执行只读识别；`elapsed` 允许测试确定性验证时间预算上限。
pub(crate) fn identify_root_with_clock(
    root: &Path,
    budget: ScanBudget,
    identified_at: i64,
    elapsed: &mut impl FnMut() -> Duration,
) -> WorkspaceIdentificationStatus {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut issues = Vec::new();

    let package_read = read_package_json(&root);
    let package_present = !matches!(package_read, PackageJsonRead::Absent);
    let package_object = match &package_read {
        PackageJsonRead::Parsed { object, .. } => Some(object),
        PackageJsonRead::Problem { reason, .. } => {
            issues.push(IdentificationIssue {
                source_file: PACKAGE_JSON.into(),
                reason: reason.clone(),
                identified_at,
            });
            None
        }
        PackageJsonRead::Absent => None,
    };

    let lock_entries = scan_lockfiles(&root);
    for entry in &lock_entries {
        if let LockfileOutcome::Problem(reason) = &entry.outcome {
            issues.push(IdentificationIssue {
                source_file: entry.name.into(),
                reason: reason.clone(),
                identified_at,
            });
        }
    }
    let present_locks = present_lockfiles(&lock_entries);

    let (js_configs, has_js_config) = inspect_js_configs(&root, identified_at, &mut issues);
    let is_ts_js = package_present || !lock_entries.is_empty() || has_js_config;
    let ecosystem = if is_ts_js {
        ProjectEcosystem::TsJs
    } else {
        ProjectEcosystem::Other
    };

    let (package_name, scripts, frameworks, package_manager, runtime_constraints) = if is_ts_js {
        let pm = package_manager_fact(manager(package_object, &present_locks), identified_at);
        let runtime =
            extract_runtime_constraints(&root, package_object, identified_at, &mut issues);
        (
            package_object.and_then(|obj| extract_package_name(obj, identified_at)),
            package_object
                .map(|obj| extract_scripts(obj, identified_at))
                .unwrap_or_default(),
            package_object
                .map(|obj| extract_frameworks(obj, identified_at))
                .unwrap_or_default(),
            pm,
            runtime,
        )
    } else {
        (
            None,
            Vec::new(),
            Vec::new(),
            PackageManagerFact::Unidentified { identified_at },
            Vec::new(),
        )
    };

    let git_remotes = inspect_git_remotes(&root, identified_at, &mut issues);
    let languages = scan_languages_with(&root, budget, identified_at, elapsed);
    if languages.unreadable_entries > 0 {
        issues.push(IdentificationIssue {
            source_file: ".".into(),
            reason: format!(
                "语言占比扫描时有 {} 个目录项无法读取，已跳过",
                languages.unreadable_entries
            ),
            identified_at,
        });
    }

    WorkspaceIdentificationStatus::Identified {
        ecosystem,
        package_name: package_name.map(Box::new),
        scripts,
        frameworks,
        package_manager: Box::new(package_manager),
        js_configs,
        runtime_constraints,
        git_remotes,
        languages: Box::new(languages),
        issues,
    }
}

fn workspace_label(root_path: &str) -> String {
    Path::new(root_path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .unwrap_or(root_path)
        .to_owned()
}

fn package_manager_fact(detected: Manager<'_>, identified_at: i64) -> PackageManagerFact {
    match detected {
        Manager::Declared { name, field } => PackageManagerFact::Identified {
            value: name.to_owned(),
            source_file: PACKAGE_JSON.into(),
            declared: Some(field.to_owned()),
            lockfiles: Vec::new(),
            identified_at,
        },
        Manager::Locked { name, files } => {
            let lockfiles: Vec<String> = files.into_iter().map(str::to_owned).collect();
            PackageManagerFact::Identified {
                value: name.to_owned(),
                source_file: lockfiles.join("、"),
                declared: None,
                lockfiles,
                identified_at,
            }
        }
        Manager::Several { files } => {
            let lockfiles: Vec<String> = files.into_iter().map(str::to_owned).collect();
            let joined = lockfiles.join("、");
            PackageManagerFact::Ambiguous {
                reason: format!("同时存在多种包管理器的锁文件（{joined}），无法确定"),
                source_file: joined,
                lockfiles,
                identified_at,
            }
        }
        Manager::Unidentified => PackageManagerFact::Unidentified { identified_at },
    }
}

fn extract_package_name(object: &Map<String, Value>, identified_at: i64) -> Option<IdentifiedFact> {
    let value = object
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())?;
    Some(IdentifiedFact {
        value: value.to_owned(),
        source_file: PACKAGE_JSON.into(),
        identified_at,
    })
}

fn extract_scripts(object: &Map<String, Value>, identified_at: i64) -> Vec<IdentifiedScript> {
    let Some(scripts) = object.get("scripts").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut rows: Vec<IdentifiedScript> = scripts
        .iter()
        .filter_map(|(name, value)| {
            value.as_str().map(|command| IdentifiedScript {
                name: name.clone(),
                value: command.to_owned(),
                source_file: PACKAGE_JSON.into(),
                identified_at,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

fn extract_frameworks(object: &Map<String, Value>, identified_at: i64) -> Vec<IdentifiedFact> {
    let deps = object.get("dependencies").and_then(Value::as_object);
    let dev_deps = object.get("devDependencies").and_then(Value::as_object);
    let has_dep = |pkg: &str| {
        deps.is_some_and(|map| map.contains_key(pkg))
            || dev_deps.is_some_and(|map| map.contains_key(pkg))
    };

    let mut seen = HashSet::new();
    let mut frameworks = Vec::new();
    for (pkg, framework) in KNOWN_FRAMEWORKS {
        if has_dep(pkg) && seen.insert(framework) {
            frameworks.push(IdentifiedFact {
                value: framework.to_owned(),
                source_file: PACKAGE_JSON.into(),
                identified_at,
            });
        }
    }
    frameworks
}

fn inspect_js_configs(
    root: &Path,
    identified_at: i64,
    issues: &mut Vec<IdentificationIssue>,
) -> (Vec<IdentifiedFact>, bool) {
    let mut configs = Vec::new();
    let mut any_present = false;
    for (file, label) in [
        (TSCONFIG_JSON, "TypeScript (tsconfig.json)"),
        (JSCONFIG_JSON, "JavaScript (jsconfig.json)"),
    ] {
        match read_in(root, file) {
            Found::Absent => {}
            Found::Problem(reason) => {
                any_present = true;
                issues.push(IdentificationIssue {
                    source_file: file.into(),
                    reason,
                    identified_at,
                });
            }
            Found::Bytes(bytes, _) => {
                any_present = true;
                match validate_jsonc_object(&bytes) {
                    Ok(()) => configs.push(IdentifiedFact {
                        value: label.to_owned(),
                        source_file: file.into(),
                        identified_at,
                    }),
                    Err(reason) => issues.push(IdentificationIssue {
                        source_file: file.into(),
                        reason,
                        identified_at,
                    }),
                }
            }
        }
    }
    (configs, any_present)
}

fn extract_runtime_constraints(
    root: &Path,
    package_object: Option<&Map<String, Value>>,
    identified_at: i64,
    issues: &mut Vec<IdentificationIssue>,
) -> Vec<IdentifiedFact> {
    let mut constraints = Vec::new();
    if let Some(engines) = package_object
        .and_then(|obj| obj.get("engines"))
        .and_then(Value::as_object)
    {
        let mut sorted: Vec<(&str, &str)> = engines
            .iter()
            .filter_map(|(key, value)| {
                let text = value.as_str()?.trim();
                (!text.is_empty()).then_some((key.as_str(), text))
            })
            .collect();
        sorted.sort_by(|a, b| a.0.cmp(b.0));
        for (key, value) in sorted {
            constraints.push(IdentifiedFact {
                value: format!("{key} {value}"),
                source_file: PACKAGE_JSON.into(),
                identified_at,
            });
        }
    }

    match read_in(root, NVMRC) {
        Found::Absent => {}
        Found::Problem(reason) => issues.push(IdentificationIssue {
            source_file: NVMRC.into(),
            reason,
            identified_at,
        }),
        Found::Bytes(bytes, _) => match decode(&bytes) {
            Decoded::Text(_, text) => {
                let version = text
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty() && !line.starts_with('#'));
                match version {
                    Some(version) => constraints.push(IdentifiedFact {
                        value: format!("Node {version}"),
                        source_file: NVMRC.into(),
                        identified_at,
                    }),
                    None => issues.push(IdentificationIssue {
                        source_file: NVMRC.into(),
                        reason: "文件内容为空".into(),
                        identified_at,
                    }),
                }
            }
            _ => issues.push(IdentificationIssue {
                source_file: NVMRC.into(),
                reason: "不是可读的文本文件".into(),
                identified_at,
            }),
        },
    }
    constraints
}

/// 验证 `tsconfig.json` / `jsconfig.json`（允许 JSONC 注释与尾逗号）是否为合法 JSON 对象。
fn validate_jsonc_object(bytes: &[u8]) -> Result<(), String> {
    let Decoded::Text(_, text) = decode(bytes) else {
        return Err("不是可读的文本文件".into());
    };
    let clean = strip_jsonc_comments(&text)?;
    let normalized = strip_trailing_commas(&clean);
    match serde_json::from_str::<Value>(&normalized) {
        Ok(Value::Object(_)) => Ok(()),
        Ok(_) => Err("无法解析：不是 JSON 对象".into()),
        Err(error) => Err(format!("无法解析：{error}")),
    }
}

fn strip_jsonc_comments(input: &str) -> Result<String, String> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;

    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            continue;
        }
        if c == '/' && chars.peek() == Some(&'/') {
            chars.next();
            for next in chars.by_ref() {
                if next == '\n' {
                    out.push('\n');
                    break;
                }
            }
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut closed = false;
            while let Some(next) = chars.next() {
                if next == '\n' {
                    out.push('\n');
                }
                if next == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    closed = true;
                    break;
                }
            }
            if !closed {
                return Err("无法解析：存在未闭合的块注释".into());
            }
            continue;
        }
        out.push(c);
    }
    Ok(out)
}

fn strip_trailing_commas(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' && next_non_whitespace(&chars, i + 1).is_some_and(|n| n == '}' || n == ']') {
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn next_non_whitespace(chars: &[char], mut index: usize) -> Option<char> {
    while index < chars.len() {
        if !chars[index].is_whitespace() {
            return Some(chars[index]);
        }
        index += 1;
    }
    None
}

/// 经 `git2` 直接读取仓库配置文件中的 `remote.<name>.url`（只读、不启动 `git` 进程、不受全局 `insteadOf` 改写）。
fn inspect_git_remotes(
    root: &Path,
    identified_at: i64,
    issues: &mut Vec<IdentificationIssue>,
) -> Vec<IdentifiedGitRemote> {
    let repo = match crate::git_read::discover(root) {
        Ok(Some(repo)) => repo,
        Ok(None) => return Vec::new(),
        Err(error) => {
            issues.push(IdentificationIssue {
                source_file: ".git".into(),
                reason: format!("无法读取 Git 仓库配置：{error}"),
                identified_at,
            });
            return Vec::new();
        }
    };

    let mut config_paths = vec![repo.commondir().join("config")];
    if repo.is_worktree() {
        let worktree_cfg = repo.path().join("config.worktree");
        if worktree_cfg.exists() {
            config_paths.push(worktree_cfg);
        }
    }

    let mut remotes = Vec::new();
    for config_path in config_paths {
        if !config_path.exists() {
            continue;
        }
        let source_file = display_config_source(root, &config_path);
        read_remotes_from_config(
            &config_path,
            &source_file,
            identified_at,
            &mut remotes,
            issues,
        );
    }
    remotes.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.value.cmp(&b.value)));
    remotes.dedup_by(|a, b| a.name == b.name && a.value == b.value);
    remotes
}

fn display_config_source(root: &Path, config_path: &Path) -> String {
    let real = config_path
        .canonicalize()
        .unwrap_or_else(|_| config_path.to_path_buf());
    real.strip_prefix(root)
        .map(|rel| rel.to_string_lossy().into_owned())
        .unwrap_or_else(|_| real.display().to_string())
}

fn read_remotes_from_config(
    config_path: &Path,
    source_file: &str,
    identified_at: i64,
    remotes: &mut Vec<IdentifiedGitRemote>,
    issues: &mut Vec<IdentificationIssue>,
) {
    let config = match git2::Config::open(config_path) {
        Ok(config) => config,
        Err(error) => {
            issues.push(IdentificationIssue {
                source_file: source_file.to_owned(),
                reason: format!("无法解析 Git 配置：{error}"),
                identified_at,
            });
            return;
        }
    };
    let entries = match config.entries(Some(r"^remote\..*\.url$")) {
        Ok(entries) => entries,
        Err(error) => {
            issues.push(IdentificationIssue {
                source_file: source_file.to_owned(),
                reason: format!("无法读取 Git 远端配置：{error}"),
                identified_at,
            });
            return;
        }
    };
    if let Err(error) = entries.for_each(|entry| {
        if let (Ok(key), Ok(url)) = (entry.name(), entry.value())
            && let Some(remote_name) = key
                .strip_prefix("remote.")
                .and_then(|rest| rest.strip_suffix(".url"))
        {
            let url = url.trim();
            if !remote_name.is_empty() && !url.is_empty() {
                remotes.push(IdentifiedGitRemote {
                    name: remote_name.to_owned(),
                    value: url.to_owned(),
                    source_file: source_file.to_owned(),
                    identified_at,
                });
            }
        }
    }) {
        issues.push(IdentificationIssue {
            source_file: source_file.to_owned(),
            reason: format!("读取 Git 远端条目失败：{error}"),
            identified_at,
        });
    }
}

/// 沿用 `project_files::walker` 统计语言占比，遵守忽略规则并排除 `.git` 与 `node_modules`。
fn scan_languages_with(
    root: &Path,
    budget: ScanBudget,
    identified_at: i64,
    elapsed: &mut impl FnMut() -> Duration,
) -> LanguageBreakdown {
    let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut scanned_files: u64 = 0;
    let mut recognized_files: u64 = 0;
    let mut unreadable_entries: u64 = 0;
    let mut truncated = None;

    for entry in crate::project_files::walker(root, false, |_| true).build() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                unreadable_entries += 1;
                continue;
            }
        };
        if entry.depth() == 0 {
            continue;
        }
        if elapsed() >= budget.max_duration {
            truncated = Some(ScanTruncation::TimeLimit);
            break;
        }
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        if scanned_files >= budget.max_files as u64 {
            truncated = Some(ScanTruncation::FileLimit);
            break;
        }
        scanned_files += 1;
        if let Some(language) = language_of_path(entry.path()) {
            *counts.entry(language).or_insert(0) += 1;
            recognized_files += 1;
        }
    }

    let mut shares: Vec<LanguageShare> = counts
        .into_iter()
        .map(|(language, files)| LanguageShare {
            value: language.to_owned(),
            files,
            permille: share_permille(files, recognized_files),
            source_file: LANGUAGE_SCAN_SOURCE.into(),
            identified_at,
        })
        .collect();
    shares.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| a.value.cmp(&b.value)));

    LanguageBreakdown {
        scanned_files,
        recognized_files,
        languages: shares,
        truncated,
        max_files: budget.max_files as u64,
        max_duration_ms: budget.max_duration.as_millis() as u64,
        unreadable_entries,
        source_file: LANGUAGE_SCAN_SOURCE.into(),
        identified_at,
    }
}

fn share_permille(files: u64, total: u64) -> u32 {
    if total == 0 {
        return 0;
    }
    ((files.saturating_mul(1_000) + total / 2) / total).min(1_000) as u32
}

fn language_of_path(path: &Path) -> Option<&'static str> {
    let file_name = path.file_name().and_then(|name| name.to_str())?;
    if file_name.eq_ignore_ascii_case("Dockerfile") {
        return Some("Dockerfile");
    }
    if file_name == "Makefile" || file_name == "GNUmakefile" {
        return Some("Makefile");
    }
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "tsx" | "mts" | "cts" => Some("TypeScript"),
        "js" | "jsx" | "mjs" | "cjs" => Some("JavaScript"),
        "json" | "jsonc" => Some("JSON"),
        "css" | "scss" | "sass" | "less" => Some("CSS"),
        "html" | "htm" => Some("HTML"),
        "vue" => Some("Vue"),
        "svelte" => Some("Svelte"),
        "astro" => Some("Astro"),
        "rs" => Some("Rust"),
        "py" | "pyi" => Some("Python"),
        "go" => Some("Go"),
        "java" => Some("Java"),
        "kt" | "kts" => Some("Kotlin"),
        "swift" => Some("Swift"),
        "c" | "h" => Some("C"),
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Some("C++"),
        "cs" => Some("C#"),
        "rb" => Some("Ruby"),
        "php" => Some("PHP"),
        "sh" | "bash" | "zsh" => Some("Shell"),
        "sql" => Some("SQL"),
        "md" | "mdx" | "markdown" => Some("Markdown"),
        "yaml" | "yml" => Some("YAML"),
        "toml" => Some("TOML"),
        "xml" => Some("XML"),
        "graphql" | "gql" => Some("GraphQL"),
        "proto" => Some("Protocol Buffers"),
        "dart" => Some("Dart"),
        "zig" => Some("Zig"),
        "lua" => Some("Lua"),
        "r" => Some("R"),
        "scala" => Some("Scala"),
        "ex" | "exs" => Some("Elixir"),
        "dockerfile" => Some("Dockerfile"),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
