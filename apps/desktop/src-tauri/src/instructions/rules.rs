//! `.durio/rules/*.md` 顶层规则文件发现、安全边界校验、YAML frontmatter 解析、启动快照与按 Run 预算去重（票 156）。
//!
//! 单一事实来源（`CODING_STANDARDS.md`）：
//! - 项目页「说明文件与规则」规则清单（[`ResolvedWorkspaceRules::project_views`]）与
//! - Run 启动快照、Turn 目标附件匹配及宿主文件工具（`read`/`write`/`edit`）动态匹配（[`RunRuleTracker`]）
//!
//! 二者共同消费 [`resolve_workspace_rules`]，确保扫描范围、安全边界、解析规则、预算与估算完全一致。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_protocol::app::{ContextRole, FileVersion, RuleFileEffectiveState, RuleFileView};
use durio_protocol::control::{InjectedRule, RuleInjection};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use tokio::sync::Notify;

use super::{
    INSTRUCTION_BYTE_LIMIT, SINGLE_FILE_DISABLED_REASON, estimate_tokens, truncate_to_limit,
};
use crate::blob_store::BlobStore;
use crate::editor::version;
use crate::file_tools;
use crate::redact::{KnownSecrets, Redactor};
use crate::shared::unpoisoned;
use crate::store::{ContextOutcome, ContextRecord};
use crate::turn_context::INSTRUCTIONS_DISABLED_REASON;

/// Workspace 根下的 `.durio` 配置目录名。
pub const DURIO_DIR: &str = ".durio";
/// Workspace 根下的规则文件目录相对路径（仅扫描其顶层 `.md` 普通文件，不递归子目录）。
pub const RULES_DIR: &str = ".durio/rules";
/// 顶层 `.durio/rules/` 规则文件候选数上限（票 156）。
pub const RULE_CANDIDATE_LIMIT: usize = 64;
/// 单次 Run 动态注入规则文件的合计 UTF-8 字节预算上限（独立 32 KiB，不挤压全局指令与根说明文件）。
pub const RULE_BUDGET_LIMIT: usize = INSTRUCTION_BYTE_LIMIT;
/// 单个规则文件读取／解析前的原始字节护栏（避免大文件全量读入；高于 32 KiB 以便单条超限正文可解析后截断）。
pub const RULE_FILE_READ_LIMIT: u64 = 256 * 1024;
/// YAML frontmatter 字节上限。
pub const RULE_FRONTMATTER_MAX_BYTES: usize = 16 * 1024;
/// 单条规则文件允许声明的 `paths` 模式数量上限。
pub const RULE_MAX_PATTERNS: usize = 64;
/// 目录遍历硬上限，防止恶意大目录卡死扫描。
const MAX_RULES_DIR_ENTRIES: usize = 2_048;

/// 剩余规则注入预算不足时的统一未加载原因（票 156）。
pub const RULE_BUDGET_EXHAUSTED_REASON: &str = "剩余规则注入预算不足";
/// 超出候选文件数上限时的统一未加载原因。
pub const RULE_CANDIDATE_OVERFLOW_REASON: &str = "超过顶层规则文件候选上限（最多 64 个），未加载";
/// 规则文件命中宿主已知秘密（含 `pending` 与 `confirmed`）时的统一拒绝原因。
pub const RULE_SECRET_REFUSAL_REASON: &str = "含宿主已知的秘密，已拒绝加载";
/// 符号链接逃出目标 Workspace 时的统一拒绝原因。
pub const RULE_SYMLINK_ESCAPE_REASON: &str = "符号链接指向当前 Workspace 之外";
/// 损坏符号链接的统一拒绝原因。
pub const RULE_BROKEN_SYMLINK_REASON: &str = "符号链接目标不存在或无法解析";

/// 单条可生效的规则文件快照（Run 启动后只读常驻内存，不随磁盘外部修改变化）。
#[derive(Debug, Clone)]
pub struct ActiveRule {
    pub rel_path: String,
    pub matcher: GlobSet,
    pub body: String,
    pub version: FileVersion,
}

/// 单条顶层规则文件的解析结论。
#[derive(Debug, Clone)]
pub enum ResolvedRuleOutcome {
    /// 有效且已启用：纳入 Run 启动快照，命中 `paths` 时按需单次注入。
    Active(ActiveRule),
    /// 有效但因工作目录总开关或单文件覆盖开关停用。
    Disabled(String),
    /// 解析无效或超限（缺 frontmatter、空 `paths`、YAML 语法错误、非法 glob、空正文、超解析尺寸或超候选上限）。
    Invalid(String),
    /// 安全或读取缺口（越界 symlink、损坏 symlink、非普通文件、非 UTF-8、命中已知秘密或 I/O 失败）。
    Missing(String),
}

/// 目标 Workspace 中发现的一条规则文件记录（或目录级越界安全告警）。
#[derive(Debug, Clone)]
pub struct ResolvedRuleEntry {
    pub rel_path: String,
    pub patterns: Vec<String>,
    pub override_enabled: bool,
    pub toggleable: bool,
    pub version: Option<FileVersion>,
    pub outcome: ResolvedRuleOutcome,
    pub reason: String,
}

/// 目标 Workspace 顶层 `.durio/rules/*.md` 的统一发现与解析结果。
#[derive(Debug, Clone)]
pub struct ResolvedWorkspaceRules {
    pub items: Vec<ResolvedRuleEntry>,
    pub truncated: bool,
    pub scan_warnings: Vec<String>,
}

impl ResolvedWorkspaceRules {
    /// 供项目页「说明文件与规则」规则子区使用的只读视图列表。
    pub fn project_views(&self) -> Vec<RuleFileView> {
        self.items.iter().map(ResolvedRuleEntry::to_view).collect()
    }

    /// Run 启动前需要立即记入 `turn_context` 的未加载／缺口规则记录
    /// （无效、超限、越界 symlink、已知秘密、非 UTF-8、停用；有效且已启用的规则仅在命中时按需记账）。
    pub fn startup_unloaded_records(&self, workspace_id: Option<&str>) -> Vec<ContextRecord> {
        self.items
            .iter()
            .filter_map(|entry| {
                let outcome = match &entry.outcome {
                    ResolvedRuleOutcome::Active(_) => return None,
                    ResolvedRuleOutcome::Disabled(reason)
                    | ResolvedRuleOutcome::Invalid(reason) => {
                        ContextOutcome::NotLoaded(reason.clone())
                    }
                    ResolvedRuleOutcome::Missing(reason) => ContextOutcome::Missing(reason.clone()),
                };
                Some(ContextRecord {
                    role: ContextRole::RuleFile,
                    workspace_id: workspace_id.map(str::to_owned),
                    path: Some(entry.rel_path.clone()),
                    lines: None,
                    version: entry.version.clone(),
                    outcome,
                    trigger_path: None,
                })
            })
            .collect()
    }

    /// 提取全部有效且已启用的规则，生成 Run 只读启动快照。
    pub fn into_tracker(self, workspace_id: Option<&str>, root: &Path) -> RunRuleTracker {
        let canonical_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let rules = self
            .items
            .into_iter()
            .filter_map(|entry| match entry.outcome {
                ResolvedRuleOutcome::Active(rule) => Some(rule),
                _ => None,
            })
            .collect();
        RunRuleTracker::new(workspace_id.map(str::to_owned), canonical_root, rules)
    }
}

impl ResolvedRuleEntry {
    fn to_view(&self) -> RuleFileView {
        match &self.outcome {
            ResolvedRuleOutcome::Active(rule) => {
                let original_bytes = rule.body.len();
                let (capped, truncated) = truncate_to_limit(rule.body.clone(), RULE_BUDGET_LIMIT);
                let injected_bytes = capped.len() as u64;
                RuleFileView {
                    rel_path: self.rel_path.clone(),
                    patterns: self.patterns.clone(),
                    enabled: self.override_enabled,
                    toggleable: self.toggleable,
                    effective_state: RuleFileEffectiveState::Active,
                    reason: self.reason.clone(),
                    bytes: Some(original_bytes as u64),
                    injected_bytes: Some(injected_bytes),
                    truncated,
                    estimated_tokens: Some(estimate_tokens(capped.len())),
                }
            }
            ResolvedRuleOutcome::Disabled(_) => RuleFileView {
                rel_path: self.rel_path.clone(),
                patterns: self.patterns.clone(),
                enabled: self.override_enabled,
                toggleable: self.toggleable,
                effective_state: RuleFileEffectiveState::Disabled,
                reason: self.reason.clone(),
                bytes: self.version.as_ref().map(|v| v.size),
                injected_bytes: None,
                truncated: false,
                estimated_tokens: None,
            },
            ResolvedRuleOutcome::Invalid(_) => RuleFileView {
                rel_path: self.rel_path.clone(),
                patterns: Vec::new(),
                enabled: self.override_enabled,
                toggleable: self.toggleable,
                effective_state: RuleFileEffectiveState::Invalid,
                reason: self.reason.clone(),
                bytes: self.version.as_ref().map(|v| v.size),
                injected_bytes: None,
                truncated: false,
                estimated_tokens: None,
            },
            ResolvedRuleOutcome::Missing(_) => RuleFileView {
                rel_path: self.rel_path.clone(),
                patterns: Vec::new(),
                enabled: self.override_enabled,
                toggleable: self.toggleable,
                effective_state: RuleFileEffectiveState::Missing,
                reason: self.reason.clone(),
                bytes: self.version.as_ref().map(|v| v.size),
                injected_bytes: None,
                truncated: false,
                estimated_tokens: None,
            },
        }
    }
}

/// 检查文本是否命中已知秘密（同时覆及 `confirmed` 与 `pending`，以及可选的额外运行期脱敏器）。
pub(crate) fn contains_secret_any(
    known_secrets: &KnownSecrets,
    extra_redactor: Option<&Redactor>,
    text: &str,
) -> bool {
    if text.is_empty() {
        return false;
    }
    known_secrets.with_settings_secrets(|secrets| secrets.contains_secret(text))
        || extra_redactor.is_some_and(|redactor| redactor.contains_secret(text))
}

/// 目标 Workspace 顶层 `.durio/rules/*.md` 的**唯一发现与解析入口**（票 156）：
/// - 校验 `.durio`、`.durio/rules` 目录与每个候选文件 canonicalize 后均未逃出目标 Workspace；
/// - 仅扫描顶层 `.md` 普通文件（不递归子目录），按相对路径字典序排列并实施 64 个候选上限；
/// - 解析标准 YAML frontmatter 中的 `paths`（字符串或字符串数组，接受 `globs` 别名），校验相对路径 glob（拒 `/` 开头与 `..` 段）；
/// - 校验 UTF-8、单文件读取护栏与已知秘密（同时覆及 `confirmed` + `pending`）。
pub fn resolve_workspace_rules(
    root: &Path,
    instructions_disabled: bool,
    overrides: &BTreeMap<String, bool>,
    known_secrets: &KnownSecrets,
    extra_redactor: Option<&Redactor>,
) -> ResolvedWorkspaceRules {
    let canonical_root = match root.canonicalize() {
        Ok(real) => real,
        Err(e) => {
            return ResolvedWorkspaceRules {
                items: Vec::new(),
                truncated: false,
                scan_warnings: vec![format!("无法解析工作目录路径：{e}")],
            };
        }
    };

    let durio_dir = canonical_root.join(DURIO_DIR);
    match check_dir_in_workspace(&canonical_root, &durio_dir, DURIO_DIR) {
        DirCheck::Absent => {
            return ResolvedWorkspaceRules {
                items: Vec::new(),
                truncated: false,
                scan_warnings: Vec::new(),
            };
        }
        DirCheck::Blocked(entry) => {
            return ResolvedWorkspaceRules {
                items: vec![entry],
                truncated: false,
                scan_warnings: Vec::new(),
            };
        }
        DirCheck::Directory(_) => {}
    }

    let rules_dir = canonical_root.join(RULES_DIR);
    let real_rules_dir = match check_dir_in_workspace(&canonical_root, &rules_dir, RULES_DIR) {
        DirCheck::Absent => {
            return ResolvedWorkspaceRules {
                items: Vec::new(),
                truncated: false,
                scan_warnings: Vec::new(),
            };
        }
        DirCheck::Blocked(entry) => {
            return ResolvedWorkspaceRules {
                items: vec![entry],
                truncated: false,
                scan_warnings: Vec::new(),
            };
        }
        DirCheck::Directory(real) => real,
    };

    let read_dir = match std::fs::read_dir(&real_rules_dir) {
        Ok(entries) => entries,
        Err(e) => {
            let reason = format!("无法读取 {RULES_DIR} 目录：{e}");
            return ResolvedWorkspaceRules {
                items: vec![directory_problem_entry(RULES_DIR, reason.clone())],
                truncated: false,
                scan_warnings: vec![reason],
            };
        }
    };

    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    let mut scan_warnings = Vec::new();
    let mut dir_truncated = false;
    let mut visited = 0usize;

    for entry_res in read_dir {
        visited += 1;
        if visited > MAX_RULES_DIR_ENTRIES {
            dir_truncated = true;
            scan_warnings.push(format!(
                "{RULES_DIR} 目录项数超过扫描上限（{MAX_RULES_DIR_ENTRIES}），剩余项已跳过"
            ));
            break;
        }
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(e) => {
                if scan_warnings.len() < 16 {
                    scan_warnings.push(format!("读取 {RULES_DIR} 目录项失败：{e}"));
                }
                continue;
            }
        };
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };
        if !name.ends_with(".md") || name.len() <= ".md".len() {
            continue;
        }
        let path = entry.path();
        // 顶层子目录（即便名为 `foo.md/`）不递归、不当作规则文件。
        if let Ok(sym_meta) = std::fs::symlink_metadata(&path)
            && sym_meta.file_type().is_dir()
        {
            continue;
        }
        let rel_path = format!("{RULES_DIR}/{name}");
        candidates.push((rel_path, path));
    }

    candidates.sort_by(|a, b| a.0.cmp(&b.0));

    let overflowed = candidates.len() > RULE_CANDIDATE_LIMIT;
    let mut items = Vec::with_capacity(candidates.len());

    for (idx, (rel_path, path)) in candidates.into_iter().enumerate() {
        let override_enabled = overrides.get(&rel_path).copied().unwrap_or(true);
        if idx >= RULE_CANDIDATE_LIMIT {
            items.push(ResolvedRuleEntry {
                rel_path,
                patterns: Vec::new(),
                override_enabled,
                toggleable: false,
                version: None,
                outcome: ResolvedRuleOutcome::Invalid(RULE_CANDIDATE_OVERFLOW_REASON.to_owned()),
                reason: RULE_CANDIDATE_OVERFLOW_REASON.to_owned(),
            });
            continue;
        }
        let toggleable = crate::instructions::validate_override_rel_path(&rel_path).is_ok();
        items.push(evaluate_rule_candidate(
            &canonical_root,
            &rel_path,
            &path,
            instructions_disabled,
            override_enabled,
            toggleable,
            known_secrets,
            extra_redactor,
        ));
    }

    ResolvedWorkspaceRules {
        items,
        truncated: overflowed || dir_truncated,
        scan_warnings,
    }
}

enum DirCheck {
    Absent,
    Directory(PathBuf),
    Blocked(ResolvedRuleEntry),
}

/// 校验 `.durio` 或 `.durio/rules` 目录是否存在、未通过 symlink 逃出目标 Workspace 且为目录。
fn check_dir_in_workspace(canonical_root: &Path, path: &Path, rel_label: &str) -> DirCheck {
    let sym_meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return DirCheck::Absent,
        Err(e) => {
            return DirCheck::Blocked(directory_problem_entry(
                rel_label,
                format!("无法读取 {rel_label}：{e}"),
            ));
        }
    };
    let real = match path.canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && sym_meta.file_type().is_symlink() => {
            return DirCheck::Blocked(directory_problem_entry(
                rel_label,
                RULE_BROKEN_SYMLINK_REASON.to_owned(),
            ));
        }
        Err(e) => {
            return DirCheck::Blocked(directory_problem_entry(
                rel_label,
                format!("无法解析 {rel_label}：{e}"),
            ));
        }
    };
    if !real.starts_with(canonical_root) {
        return DirCheck::Blocked(directory_problem_entry(
            rel_label,
            RULE_SYMLINK_ESCAPE_REASON.to_owned(),
        ));
    }
    let Ok(meta) = std::fs::metadata(&real) else {
        return DirCheck::Blocked(directory_problem_entry(
            rel_label,
            format!("无法读取 {rel_label} 元数据"),
        ));
    };
    if !meta.is_dir() {
        // `.durio` 若不是目录，仅在 `.durio/rules` 无法形成时当作不存在或明确报错。
        return if rel_label == RULES_DIR {
            DirCheck::Blocked(directory_problem_entry(
                rel_label,
                format!("{rel_label} 不是目录"),
            ))
        } else {
            DirCheck::Absent
        };
    }
    DirCheck::Directory(real)
}

fn directory_problem_entry(rel_label: &str, reason: String) -> ResolvedRuleEntry {
    ResolvedRuleEntry {
        rel_path: rel_label.to_owned(),
        patterns: Vec::new(),
        override_enabled: false,
        toggleable: false,
        version: None,
        outcome: ResolvedRuleOutcome::Missing(reason.clone()),
        reason,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_rule_candidate(
    canonical_root: &Path,
    rel_path: &str,
    path: &Path,
    instructions_disabled: bool,
    override_enabled: bool,
    toggleable: bool,
    known_secrets: &KnownSecrets,
    extra_redactor: Option<&Redactor>,
) -> ResolvedRuleEntry {
    let missing = |reason: String, ver: Option<FileVersion>| ResolvedRuleEntry {
        rel_path: rel_path.to_owned(),
        patterns: Vec::new(),
        override_enabled,
        toggleable: false,
        version: ver,
        outcome: ResolvedRuleOutcome::Missing(reason.clone()),
        reason,
    };
    let invalid = |reason: String, ver: Option<FileVersion>| ResolvedRuleEntry {
        rel_path: rel_path.to_owned(),
        patterns: Vec::new(),
        override_enabled,
        toggleable: false,
        version: ver,
        outcome: ResolvedRuleOutcome::Invalid(reason.clone()),
        reason,
    };

    let real = match path.canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return missing(RULE_BROKEN_SYMLINK_REASON.to_owned(), None);
        }
        Err(e) => return missing(format!("无法读取规则文件：{e}"), None),
    };
    if !real.starts_with(canonical_root) {
        return missing(RULE_SYMLINK_ESCAPE_REASON.to_owned(), None);
    }

    let meta = match std::fs::metadata(&real) {
        Ok(meta) => meta,
        Err(e) => return missing(format!("无法读取规则文件元数据：{e}"), None),
    };
    if !meta.is_file() {
        return missing("不是普通文件".to_owned(), None);
    }
    if meta.len() > RULE_FILE_READ_LIMIT {
        return invalid(
            format!(
                "规则文件大小（{} 字节）超过解析上限（{} 字节），未加载",
                meta.len(),
                RULE_FILE_READ_LIMIT
            ),
            None,
        );
    }

    let bytes = match read_bounded(&real, RULE_FILE_READ_LIMIT) {
        Ok(bytes) => bytes,
        Err(ReadBoundedError::TooLarge) => {
            return invalid(
                format!("规则文件大小超过解析上限（{RULE_FILE_READ_LIMIT} 字节），未加载"),
                None,
            );
        }
        Err(ReadBoundedError::Io(e)) => return missing(format!("无法读取规则文件：{e}"), None),
    };
    let file_version = version(&bytes);

    if bytes.contains(&0) {
        return missing(
            "规则文件包含空字节，不是有效的 UTF-8 文本".to_owned(),
            Some(file_version),
        );
    }
    let raw_text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        Err(_) => {
            return missing(
                "规则文件不是有效的 UTF-8 文本".to_owned(),
                Some(file_version),
            );
        }
    };
    if contains_secret_any(known_secrets, extra_redactor, raw_text) {
        return missing(RULE_SECRET_REFUSAL_REASON.to_owned(), Some(file_version));
    }

    let parsed = match parse_rule_frontmatter(raw_text) {
        Ok(parsed) => parsed,
        Err(reason) => return invalid(reason, Some(file_version)),
    };
    let matcher = match compile_rule_globs(&parsed.patterns) {
        Ok(matcher) => matcher,
        Err(reason) => return invalid(reason, Some(file_version)),
    };

    if instructions_disabled {
        return ResolvedRuleEntry {
            rel_path: rel_path.to_owned(),
            patterns: parsed.patterns,
            override_enabled,
            toggleable,
            version: Some(file_version),
            outcome: ResolvedRuleOutcome::Disabled(INSTRUCTIONS_DISABLED_REASON.to_owned()),
            reason: INSTRUCTIONS_DISABLED_REASON.to_owned(),
        };
    }
    if !override_enabled {
        return ResolvedRuleEntry {
            rel_path: rel_path.to_owned(),
            patterns: parsed.patterns,
            override_enabled,
            toggleable,
            version: Some(file_version),
            outcome: ResolvedRuleOutcome::Disabled(SINGLE_FILE_DISABLED_REASON.to_owned()),
            reason: SINGLE_FILE_DISABLED_REASON.to_owned(),
        };
    }

    let truncated = parsed.body.len() > RULE_BUDGET_LIMIT;
    let reason = if truncated {
        format!(
            "命中匹配路径时单次注入；单条正文超过 {RULE_BUDGET_LIMIT} 字节上限，将按 UTF-8 字符边界截断"
        )
    } else {
        "命中匹配路径时按需单次注入".to_owned()
    };

    ResolvedRuleEntry {
        rel_path: rel_path.to_owned(),
        patterns: parsed.patterns,
        override_enabled,
        toggleable,
        version: Some(file_version.clone()),
        outcome: ResolvedRuleOutcome::Active(ActiveRule {
            rel_path: rel_path.to_owned(),
            matcher,
            body: parsed.body,
            version: file_version,
        }),
        reason,
    }
}

enum ReadBoundedError {
    TooLarge,
    Io(std::io::Error),
}

fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, ReadBoundedError> {
    let file = File::open(path).map_err(ReadBoundedError::Io)?;
    let mut buf = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(ReadBoundedError::Io)?;
    if buf.len() as u64 > limit {
        return Err(ReadBoundedError::TooLarge);
    }
    Ok(buf)
}

// —— 标准 YAML frontmatter 解析 ——

/// 成功解析的规则文件 frontmatter 与正文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRuleFrontmatter {
    pub patterns: Vec<String>,
    pub body: String,
}

/// 解析标准 YAML frontmatter（`---` 起止）：
/// - 要求顶层映射声明 `paths`（字符串或字符串数组，`globs` 作为同义别名），拒绝同时声明或重复键；
/// - 拒绝缺失／未闭合 frontmatter、空 `paths`、YAML 语法错误（Tab 缩进、未闭合引号／括号、非映射顶层行等）与空正文。
pub fn parse_rule_frontmatter(raw: &str) -> Result<ParsedRuleFrontmatter, String> {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let (frontmatter, body) = split_frontmatter(text)?;
    if frontmatter.len() > RULE_FRONTMATTER_MAX_BYTES {
        return Err(format!(
            "YAML frontmatter 超过上限（{RULE_FRONTMATTER_MAX_BYTES} 字节）"
        ));
    }
    let patterns = parse_frontmatter_yaml(frontmatter)?;
    if patterns.is_empty() {
        return Err("frontmatter 的 paths 不能为空".to_owned());
    }
    if patterns.len() > RULE_MAX_PATTERNS {
        return Err(format!(
            "规则路径模式数量（{}）超过上限（最多 {RULE_MAX_PATTERNS} 条）",
            patterns.len()
        ));
    }
    let trimmed_body = body.trim_start_matches(['\r', '\n']).to_owned();
    if trimmed_body.trim().is_empty() {
        return Err("规则正文为空，未加载".to_owned());
    }
    Ok(ParsedRuleFrontmatter {
        patterns,
        body: trimmed_body,
    })
}

fn split_frontmatter(text: &str) -> Result<(&str, &str), String> {
    let (first_line, rest) = match text.find('\n') {
        Some(pos) => (&text[..pos], &text[pos + 1..]),
        None => (text, ""),
    };
    let first_clean = first_line.strip_suffix('\r').unwrap_or(first_line);
    if first_clean.trim_end_matches([' ', '\t']) != "---" {
        return Err("缺少 YAML frontmatter（须以 --- 起止）".to_owned());
    }

    let mut offset = 0usize;
    while offset < rest.len() {
        let slice = &rest[offset..];
        let (line, line_len) = match slice.find('\n') {
            Some(pos) => (&slice[..pos], pos + 1),
            None => (slice, slice.len()),
        };
        let clean = line.strip_suffix('\r').unwrap_or(line);
        if clean.trim_end_matches([' ', '\t']) == "---" {
            let fm = &rest[..offset];
            let body = &rest[offset + line_len..];
            return Ok((fm, body));
        }
        offset += line_len;
    }

    Err("YAML frontmatter 未闭合（缺少结束 ---）".to_owned())
}

fn parse_frontmatter_yaml(fm: &str) -> Result<Vec<String>, String> {
    let lines: Vec<&str> = fm
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();

    let mut seen_keys = HashSet::new();
    let mut paths_value: Option<Vec<String>> = None;
    let mut paths_key_name: Option<String> = None;

    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        check_no_tab_indent(line)?;
        let stripped = strip_yaml_comment(line)?;
        if stripped.trim().is_empty() {
            i += 1;
            continue;
        }
        let indent = leading_spaces(line);
        if indent != 0 {
            return Err(format!("YAML 语法错误：第 {} 行存在意外缩进", i + 1));
        }
        let (key, raw_val) = split_yaml_mapping_line(stripped, i + 1)?;
        if !seen_keys.insert(key.clone()) {
            return Err(format!("YAML 语法错误：重复字段 `{key}`"));
        }
        let is_paths_key = key == "paths" || key == "globs";
        if is_paths_key {
            if let Some(prev) = &paths_key_name {
                return Err(format!("frontmatter 不能同时声明 `{prev}` 与 `{key}`"));
            }
            paths_key_name = Some(key.clone());
            let (parsed, next_i) = parse_paths_value(&lines, i, raw_val)?;
            paths_value = Some(parsed);
            i = next_i;
        } else {
            i = skip_other_yaml_value(&lines, i, raw_val)?;
        }
    }

    paths_value.ok_or_else(|| "frontmatter 缺少 paths（或 globs）字段".to_owned())
}

fn check_no_tab_indent(line: &str) -> Result<(), String> {
    for ch in line.chars() {
        match ch {
            ' ' => continue,
            '\t' => return Err("YAML 语法错误：不允许使用 Tab 作为缩进".to_owned()),
            _ => break,
        }
    }
    Ok(())
}

fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

/// 剥离行尾不在引号内且前导为空白（或行首）的 YAML `#` 注释；同时拒绝未闭合引号。
fn strip_yaml_comment(line: &str) -> Result<&str, String> {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut idx = 0usize;
    while idx < bytes.len() {
        let b = bytes[idx];
        if in_single {
            if b == b'\'' {
                if idx + 1 < bytes.len() && bytes[idx + 1] == b'\'' {
                    idx += 2;
                    continue;
                }
                in_single = false;
            }
            idx += 1;
            continue;
        }
        if in_double {
            if b == b'\\' {
                if idx + 1 >= bytes.len() {
                    return Err("YAML 语法错误：双引号字符串包含不完整的转义".to_owned());
                }
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            idx += 1;
            continue;
        }
        match b {
            b'\'' if starts_yaml_quoted_scalar(bytes, idx) => in_single = true,
            b'"' if starts_yaml_quoted_scalar(bytes, idx) => in_double = true,
            b'#' if idx == 0 || bytes[idx - 1].is_ascii_whitespace() => {
                return Ok(&line[..idx]);
            }
            _ => {}
        }
        idx += 1;
    }
    if in_single || in_double {
        return Err("YAML 语法错误：字符串引号未闭合".to_owned());
    }
    Ok(line)
}

/// 仅在 YAML 词法单元起点（行首、空白或流式容器分隔符之后）进入引号标量状态，避免把普通英文撇号或无引号路径中的撇号误判为开引号。
fn starts_yaml_quoted_scalar(bytes: &[u8], idx: usize) -> bool {
    idx == 0 || matches!(bytes[idx - 1], b' ' | b'\t' | b'[' | b'{' | b',')
}

fn split_yaml_mapping_line(line: &str, line_no: usize) -> Result<(String, &str), String> {
    if line.starts_with('-') {
        return Err(format!(
            "YAML 语法错误：第 {line_no} 行顶层必须是键值映射，不能直接写列表项"
        ));
    }
    let bytes = line.as_bytes();
    let mut colon_at = None;
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b':' && (idx + 1 == bytes.len() || bytes[idx + 1].is_ascii_whitespace()) {
            colon_at = Some(idx);
            break;
        }
    }
    let Some(pos) = colon_at else {
        return Err(format!("YAML 语法错误：第 {line_no} 行缺少键值分隔符 `:`"));
    };
    let raw_key = line[..pos].trim();
    if raw_key.is_empty() {
        return Err(format!("YAML 语法错误：第 {line_no} 行字段名为空"));
    }
    let key = parse_yaml_key(raw_key, line_no)?;
    let val = line[pos + 1..].trim();
    Ok((key, val))
}

fn parse_yaml_key(raw: &str, line_no: usize) -> Result<String, String> {
    if raw.starts_with('"') || raw.starts_with('\'') {
        let parsed = parse_yaml_quoted_string(raw)?;
        if parsed.trim().is_empty() {
            return Err(format!("YAML 语法错误：第 {line_no} 行字段名为空"));
        }
        return Ok(parsed);
    }
    if raw
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Ok(raw.to_owned());
    }
    Err(format!(
        "YAML 语法错误：第 {line_no} 行字段名不合法 `{raw}`"
    ))
}

fn parse_paths_value(
    lines: &[&str],
    key_line: usize,
    raw_val: &str,
) -> Result<(Vec<String>, usize), String> {
    if raw_val.is_empty() {
        return parse_block_sequence(lines, key_line + 1);
    }
    if raw_val.starts_with('[') {
        return parse_flow_sequence(lines, key_line, raw_val);
    }
    if raw_val.starts_with('{') {
        return Err("frontmatter 的 paths 须为字符串或字符串数组，不能为对象".to_owned());
    }
    if raw_val == "|"
        || raw_val == ">"
        || raw_val.starts_with("|+")
        || raw_val.starts_with("|-")
        || raw_val.starts_with(">+")
        || raw_val.starts_with(">-")
    {
        return Err("frontmatter 的 paths 不支持多行块标量，请使用字符串或字符串数组".to_owned());
    }
    let item = parse_yaml_string_scalar(raw_val)?;
    Ok((vec![item], key_line + 1))
}

fn parse_block_sequence(lines: &[&str], start: usize) -> Result<(Vec<String>, usize), String> {
    let mut items = Vec::new();
    let mut seq_indent: Option<usize> = None;
    let mut i = start;

    while i < lines.len() {
        let line = lines[i];
        check_no_tab_indent(line)?;
        let stripped = strip_yaml_comment(line)?;
        if stripped.trim().is_empty() {
            i += 1;
            continue;
        }
        let indent = leading_spaces(line);
        let content = &stripped[indent..];

        // 回到顶层新的 mapping 键则当前块列表结束。
        if indent == 0 && !is_sequence_dash(content) {
            break;
        }
        if !is_sequence_dash(content) {
            return Err(format!(
                "YAML 语法错误：第 {} 行在 paths 列表内发现非法内容",
                i + 1
            ));
        }
        match seq_indent {
            None => seq_indent = Some(indent),
            Some(expected) if expected != indent => {
                return Err(format!("YAML 语法错误：第 {} 行列表缩进不一致", i + 1));
            }
            Some(_) => {}
        }
        let after_dash = content[1..].trim();
        if after_dash.is_empty() {
            return Err(format!("YAML 语法错误：第 {} 行列表项为空", i + 1));
        }
        if after_dash.starts_with('[')
            || after_dash.starts_with('{')
            || is_sequence_dash(after_dash)
        {
            return Err(format!(
                "frontmatter 的 paths 列表项必须是字符串（第 {} 行）",
                i + 1
            ));
        }
        items.push(parse_yaml_string_scalar(after_dash)?);
        i += 1;
    }

    if items.is_empty() {
        return Err("frontmatter 的 paths 不能为空".to_owned());
    }
    Ok((items, i))
}

fn is_sequence_dash(content: &str) -> bool {
    content == "-" || content.starts_with("- ")
}

fn parse_flow_sequence(
    lines: &[&str],
    start: usize,
    first_val: &str,
) -> Result<(Vec<String>, usize), String> {
    let mut combined = first_val.to_owned();
    let mut i = start;
    while !has_closing_flow_bracket(&combined)? {
        i += 1;
        if i >= lines.len() {
            return Err("YAML 语法错误：流式数组 `[` 未闭合".to_owned());
        }
        check_no_tab_indent(lines[i])?;
        let stripped = strip_yaml_comment(lines[i])?;
        combined.push(' ');
        combined.push_str(stripped.trim());
    }
    let trimmed = combined.trim();
    let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Err("YAML 语法错误：流式数组 `]` 后存在多余内容".to_owned());
    };
    let inner = inner.trim();
    if inner.is_empty() {
        return Err("frontmatter 的 paths 不能为空".to_owned());
    }
    let raw_items = split_flow_items(inner)?;
    let mut out = Vec::with_capacity(raw_items.len());
    for raw_item in raw_items {
        let item = raw_item.trim();
        if item.is_empty() {
            return Err("YAML 语法错误：流式数组包含空元素".to_owned());
        }
        if item.starts_with('[') || item.starts_with('{') {
            return Err("frontmatter 的 paths 列表项必须是字符串".to_owned());
        }
        out.push(parse_yaml_string_scalar(item)?);
    }
    Ok((out, i + 1))
}

fn has_closing_flow_bracket(text: &str) -> Result<bool, String> {
    let bytes = text.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut depth = 0i32;
    let mut idx = 0usize;
    let mut closed_at = None;
    while idx < bytes.len() {
        let b = bytes[idx];
        if in_single {
            if b == b'\'' {
                if idx + 1 < bytes.len() && bytes[idx + 1] == b'\'' {
                    idx += 2;
                    continue;
                }
                in_single = false;
            }
            idx += 1;
            continue;
        }
        if in_double {
            if b == b'\\' {
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            idx += 1;
            continue;
        }
        match b {
            b'\'' if starts_yaml_quoted_scalar(bytes, idx) => in_single = true,
            b'"' if starts_yaml_quoted_scalar(bytes, idx) => in_double = true,
            b'[' => {
                if closed_at.is_some() {
                    return Err("YAML 语法错误：流式数组 `]` 后存在多余内容".to_owned());
                }
                depth += 1;
            }
            b']' => {
                depth -= 1;
                if depth < 0 {
                    return Err("YAML 语法错误：流式数组括号不匹配".to_owned());
                }
                if depth == 0 {
                    closed_at = Some(idx);
                }
            }
            _ if closed_at.is_some() && !b.is_ascii_whitespace() => {
                return Err("YAML 语法错误：流式数组 `]` 后存在多余内容".to_owned());
            }
            _ => {}
        }
        idx += 1;
    }
    Ok(closed_at.is_some())
}

/// 在流式数组内部按逗号切分元素：忽略引号内与 glob `{a,b}` 花括号内的逗号。
fn split_flow_items(inner: &str) -> Result<Vec<String>, String> {
    let bytes = inner.as_bytes();
    let mut items = Vec::new();
    let mut start = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut brace_depth = 0i32;
    let mut idx = 0usize;

    while idx < bytes.len() {
        let b = bytes[idx];
        if in_single {
            if b == b'\'' {
                if idx + 1 < bytes.len() && bytes[idx + 1] == b'\'' {
                    idx += 2;
                    continue;
                }
                in_single = false;
            }
            idx += 1;
            continue;
        }
        if in_double {
            if b == b'\\' {
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            idx += 1;
            continue;
        }
        match b {
            b'\'' if starts_yaml_quoted_scalar(bytes, idx) => in_single = true,
            b'"' if starts_yaml_quoted_scalar(bytes, idx) => in_double = true,
            b'{' => brace_depth += 1,
            b'}' => {
                brace_depth -= 1;
                if brace_depth < 0 {
                    return Err("YAML 语法错误：流式数组中花括号不匹配".to_owned());
                }
            }
            b',' if brace_depth == 0 => {
                let piece = inner[start..idx].trim();
                if piece.is_empty() {
                    return Err("YAML 语法错误：流式数组包含空元素".to_owned());
                }
                items.push(piece.to_owned());
                start = idx + 1;
            }
            _ => {}
        }
        idx += 1;
    }
    if brace_depth != 0 {
        return Err("YAML 语法错误：流式数组中花括号未闭合".to_owned());
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        items.push(tail.to_owned());
    }
    Ok(items)
}

fn parse_yaml_string_scalar(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("frontmatter 的 paths 条目不能为空".to_owned());
    }
    if trimmed.starts_with('"') || trimmed.starts_with('\'') {
        let s = parse_yaml_quoted_string(trimmed)?;
        if s.trim().is_empty() {
            return Err("frontmatter 的 paths 条目不能为空".to_owned());
        }
        return Ok(s);
    }
    // 未加引号的 YAML 非字符串字面量（null/bool/number）拒绝作为 paths。
    if is_unquoted_non_string_yaml_literal(trimmed) {
        return Err(format!(
            "frontmatter 的 paths 须为字符串或字符串数组，不能为 `{trimmed}`"
        ));
    }
    if trimmed.contains(": ") || trimmed.ends_with(':') {
        return Err(format!(
            "YAML 语法错误：标量值 `{trimmed}` 包含非法映射分隔符"
        ));
    }
    if trimmed.starts_with(['&', '!', '%', '@', '`', ']']) {
        return Err(format!("YAML 语法错误：标量值 `{trimmed}` 语法不合法"));
    }
    Ok(trimmed.to_owned())
}

fn is_unquoted_non_string_yaml_literal(s: &str) -> bool {
    matches!(
        s,
        "null" | "Null" | "NULL" | "~" | "true" | "True" | "TRUE" | "false" | "False" | "FALSE"
    ) || s.parse::<i64>().is_ok()
        || s.parse::<f64>().is_ok()
}

fn parse_yaml_quoted_string(raw: &str) -> Result<String, String> {
    if let Some(rest) = raw.strip_prefix('\'') {
        let mut out = String::new();
        let mut chars = rest.chars().peekable();
        let mut closed = false;
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                    out.push('\'');
                } else {
                    closed = true;
                    break;
                }
            } else {
                out.push(c);
            }
        }
        if !closed {
            return Err("YAML 语法错误：单引号字符串未闭合".to_owned());
        }
        if chars.any(|c| !c.is_ascii_whitespace()) {
            return Err("YAML 语法错误：单引号字符串后存在多余字符".to_owned());
        }
        return Ok(out);
    }

    if let Some(rest) = raw.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        let mut closed = false;
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    closed = true;
                    break;
                }
                '\\' => {
                    let Some(esc) = chars.next() else {
                        return Err("YAML 语法错误：双引号字符串包含不完整的转义".to_owned());
                    };
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        '0' => out.push('\0'),
                        other => {
                            return Err(format!("YAML 语法错误：不支持的转义序列 `\\{other}`"));
                        }
                    }
                }
                other => out.push(other),
            }
        }
        if !closed {
            return Err("YAML 语法错误：双引号字符串未闭合".to_owned());
        }
        if chars.any(|c| !c.is_ascii_whitespace()) {
            return Err("YAML 语法错误：双引号字符串后存在多余字符".to_owned());
        }
        return Ok(out);
    }

    Err("YAML 语法错误：期望引号字符串".to_owned())
}

/// 跳过并语法校验非 `paths`/`globs` 的其他顶层 YAML 元数据字段（如 `description`）。
fn skip_other_yaml_value(lines: &[&str], key_line: usize, raw_val: &str) -> Result<usize, String> {
    if !raw_val.is_empty() {
        if raw_val.starts_with('[') {
            let mut combined = raw_val.to_owned();
            let mut i = key_line;
            while !has_closing_flow_bracket(&combined)? {
                i += 1;
                if i >= lines.len() {
                    return Err("YAML 语法错误：流式数组 `[` 未闭合".to_owned());
                }
                check_no_tab_indent(lines[i])?;
                let stripped = strip_yaml_comment(lines[i])?;
                combined.push(' ');
                combined.push_str(stripped.trim());
            }
            return Ok(i + 1);
        }
        if raw_val.starts_with('{') {
            let mut combined = raw_val.to_owned();
            let mut i = key_line;
            while !has_closing_flow_brace(&combined)? {
                i += 1;
                if i >= lines.len() {
                    return Err("YAML 语法错误：流式对象 `{` 未闭合".to_owned());
                }
                check_no_tab_indent(lines[i])?;
                let stripped = strip_yaml_comment(lines[i])?;
                combined.push(' ');
                combined.push_str(stripped.trim());
            }
            return Ok(i + 1);
        }
        if raw_val.starts_with('"') || raw_val.starts_with('\'') {
            let _ = parse_yaml_quoted_string(raw_val)?;
            return Ok(key_line + 1);
        }
        if raw_val == "|"
            || raw_val == ">"
            || raw_val.starts_with("|+")
            || raw_val.starts_with("|-")
            || raw_val.starts_with(">+")
            || raw_val.starts_with(">-")
        {
            let mut i = key_line + 1;
            while i < lines.len() {
                let line = lines[i];
                if line.trim().is_empty() {
                    i += 1;
                    continue;
                }
                check_no_tab_indent(line)?;
                if leading_spaces(line) == 0 {
                    break;
                }
                i += 1;
            }
            return Ok(i);
        }
        return Ok(key_line + 1);
    }

    // 值为空：消费后续缩进块或 0 缩进列表项，直至下一个顶层键。
    let mut i = key_line + 1;
    while i < lines.len() {
        let line = lines[i];
        check_no_tab_indent(line)?;
        let stripped = strip_yaml_comment(line)?;
        if stripped.trim().is_empty() {
            i += 1;
            continue;
        }
        let indent = leading_spaces(line);
        if indent == 0 && !is_sequence_dash(stripped) {
            break;
        }
        i += 1;
    }
    Ok(i)
}

fn has_closing_flow_brace(text: &str) -> Result<bool, String> {
    let bytes = text.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut depth = 0i32;
    let mut idx = 0usize;
    let mut closed_at = None;
    while idx < bytes.len() {
        let b = bytes[idx];
        if in_single {
            if b == b'\'' {
                if idx + 1 < bytes.len() && bytes[idx + 1] == b'\'' {
                    idx += 2;
                    continue;
                }
                in_single = false;
            }
            idx += 1;
            continue;
        }
        if in_double {
            if b == b'\\' {
                idx += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            idx += 1;
            continue;
        }
        match b {
            b'\'' if starts_yaml_quoted_scalar(bytes, idx) => in_single = true,
            b'"' if starts_yaml_quoted_scalar(bytes, idx) => in_double = true,
            b'{' => {
                if closed_at.is_some() {
                    return Err("YAML 语法错误：流式对象 `}` 后存在多余内容".to_owned());
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth < 0 {
                    return Err("YAML 语法错误：流式对象花括号不匹配".to_owned());
                }
                if depth == 0 {
                    closed_at = Some(idx);
                }
            }
            _ if closed_at.is_some() && !b.is_ascii_whitespace() => {
                return Err("YAML 语法错误：流式对象 `}` 后存在多余内容".to_owned());
            }
            _ => {}
        }
        idx += 1;
    }
    Ok(closed_at.is_some())
}

// —— Workspace 相对路径 glob 校验与编译 ——

/// 校验每条模式为相对目标 Workspace 根的合法 glob（拒绝 `/` 开头、`\` 与 `..` 路径段）并编译为 [`GlobSet`]。
pub fn compile_rule_globs(patterns: &[String]) -> Result<GlobSet, String> {
    if patterns.is_empty() {
        return Err("frontmatter 的 paths 不能为空".to_owned());
    }
    let mut builder = GlobSetBuilder::new();
    for raw in patterns {
        validate_rule_glob(raw)?;
        let glob = GlobBuilder::new(raw)
            .literal_separator(true)
            .build()
            .map_err(|e| format!("规则路径包含非法 glob 模式（{raw}）：{e}"))?;
        builder.add(glob);
    }
    builder
        .build()
        .map_err(|e| format!("编译规则路径模式失败：{e}"))
}

fn validate_rule_glob(pattern: &str) -> Result<(), String> {
    if pattern.trim().is_empty() {
        return Err("规则路径模式不能为空".to_owned());
    }
    if pattern.contains('\0') || pattern.chars().any(char::is_control) {
        return Err(format!("规则路径模式包含控制字符：{pattern}"));
    }
    if has_leading_slash(pattern) {
        return Err(format!("规则路径模式不允许以 / 开头：{pattern}"));
    }
    if pattern.contains('\\') {
        return Err(format!("规则路径模式不允许包含反斜杠：{pattern}"));
    }
    if has_parent_dir_segment(pattern) {
        return Err(format!("规则路径模式不允许包含 .. 越界路径段：{pattern}"));
    }
    Ok(())
}

fn has_leading_slash(pattern: &str) -> bool {
    if pattern.starts_with('/') {
        return true;
    }
    if !pattern.starts_with('{') {
        return false;
    }
    let mut depth = 0usize;
    for (idx, ch) in pattern.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let inner = &pattern[1..idx];
                    return inner
                        .split(['{', '}', ','])
                        .any(|part| part.trim().starts_with('/'));
                }
            }
            _ => {}
        }
    }
    false
}

fn has_parent_dir_segment(pattern: &str) -> bool {
    pattern
        .split('/')
        .any(|seg| seg == ".." || seg.split(['{', '}', ',']).any(|part| part.trim() == ".."))
}

// —— 转义定界块格式化 ——

/// 将规则内容包装为转义定界的 `<durio-rule path="...">...</durio-rule>` 块（供 Turn 附件启动上下文注入使用；
/// Gateway 侧对工具结果使用完全一致的格式与转义规则）。
pub fn format_rule_block(rel_path: &str, content: &str) -> String {
    let escaped_path = escape_xml_attr(rel_path);
    let escaped_body = escape_rule_tags(content);
    format!("<durio-rule path=\"{escaped_path}\">\n{escaped_body}\n</durio-rule>")
}

fn escape_xml_attr(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// 转义正文中的 `<durio-rule` 与 `</durio-rule`（大小写不敏感）以及 `</project_instructions`，
/// 防止规则正文伪造或逃出定界标签，同时不破坏常规 Markdown／代码片段中的 `<` 与 `&`。
fn escape_rule_tags(content: &str) -> String {
    let lower = content.to_ascii_lowercase();
    let bytes = content.as_bytes();
    let lower_bytes = lower.as_bytes();
    let mut out = String::with_capacity(content.len());
    let mut cursor = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' && is_boundary_tag_at(lower_bytes, i) {
            out.push_str(&content[cursor..i]);
            out.push_str("&lt;");
            cursor = i + 1;
        }
        i += 1;
    }
    out.push_str(&content[cursor..]);
    out
}

fn is_boundary_tag_at(lower_bytes: &[u8], lt_pos: usize) -> bool {
    let mut p = lt_pos + 1;
    if p < lower_bytes.len() && lower_bytes[p] == b'/' {
        p += 1;
    }
    while p < lower_bytes.len() && lower_bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    for tag in [b"durio-rule".as_slice(), b"project_instructions".as_slice()] {
        if lower_bytes[p..].starts_with(tag) {
            let after = p + tag.len();
            if after == lower_bytes.len()
                || !matches!(lower_bytes[after], b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-')
            {
                return true;
            }
        }
    }
    false
}

// —— Run 级只读快照、独立 32 KiB 预算、并发去重与两段式预留／结算 ——

/// 启动阶段 Turn 目标 Workspace 附件命中的规则结果。
#[derive(Debug, Clone)]
pub struct StartupRuleMatch {
    pub rel_path: String,
    pub trigger_path: String,
    pub content: String,
    pub truncated: bool,
    pub version: FileVersion,
}

/// 命中规则但因预算不足或运行期复核命中秘密而未能注入的记录。
#[derive(Debug, Clone)]
pub struct SkippedRuleMatch {
    pub rel_path: String,
    pub trigger_path: String,
    pub version: FileVersion,
    pub reason: String,
    pub is_missing: bool,
}

#[derive(Debug, Default)]
pub struct StartupRuleMatches {
    pub sent: Vec<StartupRuleMatch>,
    pub skipped: Vec<SkippedRuleMatch>,
}

/// 动态文件工具调用尝试预留匹配规则的结果。
pub enum ReserveAttempt {
    /// 另一个在途 ToolCall 正持有重叠规则或所需预算的未决预留，应等待其结算后重试。
    Wait,
    /// 路径不在目标 Workspace 内或没有新的待注入／待记账规则。
    NoMatch,
    /// 已为该 `call_id` 登记预留，携结构化 [`RuleInjection`] 随 `ToolExecFinished` 交给 Gateway。
    Reserved(RuleInjection),
}

/// Gateway 回报 `delivered == true` 后待落盘的规则上下文记录（尚未落 Blob）。
#[derive(Debug, Clone)]
pub struct SettledRuleRecords {
    pub workspace_id: Option<String>,
    pub sent: Vec<StartupRuleMatch>,
    pub skipped: Vec<SkippedRuleMatch>,
}

impl SettledRuleRecords {
    pub fn is_empty(&self) -> bool {
        self.sent.is_empty() && self.skipped.is_empty()
    }

    /// 先落盘每个 `Sent` 规则快照到 `BlobStore`，再生成供 `CoreStore::append_run_rule_context` 写入的 `ContextRecord` 列表。
    pub fn save_blobs(self, blobs: &BlobStore) -> Result<Vec<ContextRecord>, String> {
        let mut records = Vec::with_capacity(self.sent.len() + self.skipped.len());
        for item in self.sent {
            let snapshot = blobs
                .put(item.content.as_bytes(), "text/plain; charset=utf-8")
                .map_err(|e| format!("规则上下文快照保存失败：{e}"))?;
            records.push(ContextRecord {
                role: ContextRole::RuleFile,
                workspace_id: self.workspace_id.clone(),
                path: Some(item.rel_path),
                lines: None,
                version: Some(item.version),
                outcome: ContextOutcome::Sent {
                    snapshot,
                    truncated: item.truncated,
                },
                trigger_path: Some(item.trigger_path),
            });
        }
        for item in self.skipped {
            let outcome = if item.is_missing {
                ContextOutcome::Missing(item.reason)
            } else {
                ContextOutcome::NotLoaded(item.reason)
            };
            records.push(ContextRecord {
                role: ContextRole::RuleFile,
                workspace_id: self.workspace_id.clone(),
                path: Some(item.rel_path),
                lines: None,
                version: Some(item.version),
                outcome,
                trigger_path: Some(item.trigger_path),
            });
        }
        Ok(records)
    }
}

struct PendingRuleCall {
    reserved_bytes: usize,
    sent: Vec<StartupRuleMatch>,
    skipped: Vec<SkippedRuleMatch>,
}

struct TrackerState {
    remaining_budget: usize,
    sent: HashSet<String>,
    terminal_unloaded: HashSet<String>,
    reserved_rules: HashMap<String, String>,
    pending: HashMap<String, PendingRuleCall>,
}

/// 单个 Run 共享的规则快照、独立 32 KiB 预算与去重状态机（覆盖 Turn 附件与并发 `read`/`write`/`edit`）。
pub struct RunRuleTracker {
    workspace_id: Option<String>,
    canonical_root: PathBuf,
    /// 启动快照：按相对路径字典序排列的全部已启用有效规则。
    rules: Vec<ActiveRule>,
    state: Mutex<TrackerState>,
    settled: Arc<Notify>,
}

impl RunRuleTracker {
    pub fn new(
        workspace_id: Option<String>,
        canonical_root: PathBuf,
        rules: Vec<ActiveRule>,
    ) -> Self {
        Self {
            workspace_id,
            canonical_root,
            rules,
            state: Mutex::new(TrackerState {
                remaining_budget: RULE_BUDGET_LIMIT,
                sent: HashSet::new(),
                terminal_unloaded: HashSet::new(),
                reserved_rules: HashMap::new(),
                pending: HashMap::new(),
            }),
            settled: Arc::new(Notify::new()),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn settled_notify(&self) -> Arc<Notify> {
        self.settled.clone()
    }

    #[cfg(test)]
    pub fn remaining_budget(&self) -> usize {
        unpoisoned(&self.state).remaining_budget
    }

    /// Turn 启动时匹配目标 Workspace 附件（优先级最高；同批次多条命中规则按相对路径字典序处理）。
    /// 调用方必须仅传入归属**目标 Workspace**的规范化相对路径（兄弟 Workspace 附件绝不传入）。
    pub fn match_startup_attachments(
        &self,
        target_rel_paths: &[String],
        known_secrets: &KnownSecrets,
        redactor: &Redactor,
    ) -> StartupRuleMatches {
        if self.rules.is_empty() || target_rel_paths.is_empty() {
            return StartupRuleMatches::default();
        }
        let mut state = unpoisoned(&self.state);
        let mut out = StartupRuleMatches::default();

        for rule in &self.rules {
            let Some(trigger) = target_rel_paths
                .iter()
                .find(|rel| rule.matcher.is_match(rel.as_str()))
            else {
                continue;
            };
            if state.sent.contains(&rule.rel_path)
                || state.terminal_unloaded.contains(&rule.rel_path)
            {
                continue;
            }
            let safe_trigger = redactor.redact(trigger);
            if contains_secret_any(known_secrets, Some(redactor), &rule.body) {
                state.terminal_unloaded.insert(rule.rel_path.clone());
                out.skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    version: rule.version.clone(),
                    reason: RULE_SECRET_REFUSAL_REASON.to_owned(),
                    is_missing: true,
                });
                continue;
            }
            let (capped, truncated) = truncate_to_limit(rule.body.clone(), RULE_BUDGET_LIMIT);
            if capped.len() <= state.remaining_budget {
                state.remaining_budget -= capped.len();
                state.sent.insert(rule.rel_path.clone());
                out.sent.push(StartupRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    content: capped,
                    truncated,
                    version: rule.version.clone(),
                });
            } else {
                state.terminal_unloaded.insert(rule.rel_path.clone());
                out.skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    version: rule.version.clone(),
                    reason: RULE_BUDGET_EXHAUSTED_REASON.to_owned(),
                    is_missing: false,
                });
            }
        }
        out
    }

    /// 将文件工具操作的路径解析为目标 Workspace 相对路径；不在目标 Workspace 内（如兄弟 Workspace 或越界 symlink）返回 `None`。
    pub fn target_rel_path(&self, raw_path: &str) -> Option<String> {
        let path = Path::new(raw_path);
        let real = path
            .canonicalize()
            .ok()
            .or_else(|| file_tools::real_location(path))?;
        let rel = real.strip_prefix(&self.canonical_root).ok()?;
        if rel.as_os_str().is_empty() {
            return None;
        }
        Some(rel.to_string_lossy().replace('\\', "/"))
    }

    /// 尝试为一次成功完成的文件工具最后一步（`read`/`write`/`edit`）预留新命中的规则。
    /// 若与其他在途调用存在规则重叠或预算竞争，返回 [`ReserveAttempt::Wait`] 供调用方等待其结算。
    pub fn try_reserve_for_file_op(
        &self,
        call_id: &str,
        raw_path: &str,
        known_secrets: &KnownSecrets,
        redactor: &Redactor,
    ) -> ReserveAttempt {
        if self.rules.is_empty() {
            return ReserveAttempt::NoMatch;
        }
        let Some(trigger_rel) = self.target_rel_path(raw_path) else {
            return ReserveAttempt::NoMatch;
        };
        let matched: Vec<&ActiveRule> = self
            .rules
            .iter()
            .filter(|rule| rule.matcher.is_match(&trigger_rel))
            .collect();
        if matched.is_empty() {
            return ReserveAttempt::NoMatch;
        }

        let mut state = unpoisoned(&self.state);
        // 已有另一在途调用预留了同一条命中规则：等待其确认或释放，防止并发重复或假释放漏注。
        if matched
            .iter()
            .any(|rule| state.reserved_rules.contains_key(&rule.rel_path))
        {
            return ReserveAttempt::Wait;
        }

        let eligible: Vec<&ActiveRule> = matched
            .into_iter()
            .filter(|rule| {
                !state.sent.contains(&rule.rel_path)
                    && !state.terminal_unloaded.contains(&rule.rel_path)
            })
            .collect();
        if eligible.is_empty() {
            return ReserveAttempt::NoMatch;
        }

        // 若有其他在途调用占用了预算，且本批存在放不下当前剩余预算的规则：等其结算（若失败释放预算则本批可装下）。
        let other_reserved_bytes: usize = state.pending.values().map(|p| p.reserved_bytes).sum();
        if other_reserved_bytes > 0 {
            let mut probe_budget = state.remaining_budget;
            let mut needs_wait = false;
            for rule in &eligible {
                if contains_secret_any(known_secrets, Some(redactor), &rule.body) {
                    continue;
                }
                let (capped, _) = truncate_to_limit(rule.body.clone(), RULE_BUDGET_LIMIT);
                if capped.len() <= probe_budget {
                    probe_budget -= capped.len();
                } else {
                    needs_wait = true;
                    break;
                }
            }
            if needs_wait {
                return ReserveAttempt::Wait;
            }
        }

        let safe_trigger = redactor.redact(&trigger_rel);
        let mut reserved_bytes = 0usize;
        let mut sent = Vec::new();
        let mut skipped = Vec::new();
        let mut injected = Vec::new();

        for rule in eligible {
            if contains_secret_any(known_secrets, Some(redactor), &rule.body) {
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), call_id.to_owned());
                skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger.clone(),
                    version: rule.version.clone(),
                    reason: RULE_SECRET_REFUSAL_REASON.to_owned(),
                    is_missing: true,
                });
                continue;
            }
            let (capped, truncated) = truncate_to_limit(rule.body.clone(), RULE_BUDGET_LIMIT);
            if capped.len() <= state.remaining_budget {
                state.remaining_budget -= capped.len();
                reserved_bytes += capped.len();
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), call_id.to_owned());
                injected.push(InjectedRule {
                    path: rule.rel_path.clone(),
                    trigger_path: safe_trigger.clone(),
                    content: capped.clone(),
                });
                sent.push(StartupRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger.clone(),
                    content: capped,
                    truncated,
                    version: rule.version.clone(),
                });
            } else {
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), call_id.to_owned());
                skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger.clone(),
                    version: rule.version.clone(),
                    reason: RULE_BUDGET_EXHAUSTED_REASON.to_owned(),
                    is_missing: false,
                });
            }
        }

        if sent.is_empty() && skipped.is_empty() {
            return ReserveAttempt::NoMatch;
        }

        state.pending.insert(
            call_id.to_owned(),
            PendingRuleCall {
                reserved_bytes,
                sent,
                skipped,
            },
        );
        ReserveAttempt::Reserved(RuleInjection { rules: injected })
    }

    /// 为一次运行中追问（`HostFrame::FollowUp`）的目标 Workspace 附件做两阶段规则预留（票 173）：
    /// - 沿用本 Run 启动冻结快照、同一 32 KiB 预算与去重集合；
    /// - 仅预留尚未发送且未被其他在途调用预留的规则；`FollowUpAdopted` 后经 `settle(reservation_id, true)` 锁定落盘，
    ///   若追问未消化／被取消／发送失败则 `settle(reservation_id, false)` 完整退还预算。
    pub fn reserve_for_followup(
        &self,
        reservation_id: &str,
        target_rel_paths: &[String],
        known_secrets: &KnownSecrets,
        redactor: &Redactor,
    ) -> Vec<durio_protocol::control::PreparedRule> {
        if self.rules.is_empty() || target_rel_paths.is_empty() {
            return Vec::new();
        }
        let mut state = unpoisoned(&self.state);
        let mut reserved_bytes = 0usize;
        let mut sent = Vec::new();
        let mut skipped = Vec::new();
        let mut wire_rules = Vec::new();

        for rule in &self.rules {
            let Some(trigger) = target_rel_paths
                .iter()
                .find(|rel| rule.matcher.is_match(rel.as_str()))
            else {
                continue;
            };
            if state.sent.contains(&rule.rel_path)
                || state.terminal_unloaded.contains(&rule.rel_path)
                || state.reserved_rules.contains_key(&rule.rel_path)
            {
                continue;
            }
            let safe_trigger = redactor.redact(trigger);
            if contains_secret_any(known_secrets, Some(redactor), &rule.body) {
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), reservation_id.to_owned());
                skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    version: rule.version.clone(),
                    reason: RULE_SECRET_REFUSAL_REASON.to_owned(),
                    is_missing: true,
                });
                continue;
            }
            let (capped, truncated) = truncate_to_limit(rule.body.clone(), RULE_BUDGET_LIMIT);
            if capped.len() <= state.remaining_budget {
                state.remaining_budget -= capped.len();
                reserved_bytes += capped.len();
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), reservation_id.to_owned());
                wire_rules.push(durio_protocol::control::PreparedRule {
                    path: rule.rel_path.clone(),
                    trigger_path: safe_trigger.clone(),
                    content: capped.clone(),
                });
                sent.push(StartupRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    content: capped,
                    truncated,
                    version: rule.version.clone(),
                });
            } else {
                state
                    .reserved_rules
                    .insert(rule.rel_path.clone(), reservation_id.to_owned());
                skipped.push(SkippedRuleMatch {
                    rel_path: rule.rel_path.clone(),
                    trigger_path: safe_trigger,
                    version: rule.version.clone(),
                    reason: RULE_BUDGET_EXHAUSTED_REASON.to_owned(),
                    is_missing: false,
                });
            }
        }

        if !sent.is_empty() || !skipped.is_empty() {
            state.pending.insert(
                reservation_id.to_owned(),
                PendingRuleCall {
                    reserved_bytes,
                    sent,
                    skipped,
                },
            );
        }
        wire_rules
    }

    /// 结算一次工具调用的规则预留：
    /// - `delivered == true`：锁定已交付规则与预算消耗，返回待落盘 `turn_context` 的记录；
    /// - `delivered == false`：完整释放规则预留与预算占用，不产生任何 `turn_context` 记录。
    pub fn settle(&self, call_id: &str, delivered: bool) -> SettledRuleRecords {
        let settled = {
            let mut state = unpoisoned(&self.state);
            let Some(pending) = state.pending.remove(call_id) else {
                return SettledRuleRecords {
                    workspace_id: self.workspace_id.clone(),
                    sent: Vec::new(),
                    skipped: Vec::new(),
                };
            };
            state
                .reserved_rules
                .retain(|_, owner| owner.as_str() != call_id);
            if !delivered {
                state.remaining_budget += pending.reserved_bytes;
                SettledRuleRecords {
                    workspace_id: self.workspace_id.clone(),
                    sent: Vec::new(),
                    skipped: Vec::new(),
                }
            } else {
                for item in &pending.sent {
                    state.sent.insert(item.rel_path.clone());
                }
                for item in &pending.skipped {
                    state.terminal_unloaded.insert(item.rel_path.clone());
                }
                SettledRuleRecords {
                    workspace_id: self.workspace_id.clone(),
                    sent: pending.sent,
                    skipped: pending.skipped,
                }
            }
        };
        self.settled.notify_waiters();
        settled
    }

    /// Run 结束或控制通道断开时释放所有尚未确认交付的预留，并唤醒全部等待者。
    pub fn release_all(&self) {
        {
            let mut state = unpoisoned(&self.state);
            let refunded: usize = state.pending.drain().map(|(_, p)| p.reserved_bytes).sum();
            state.remaining_budget += refunded;
            state.reserved_rules.clear();
        }
        self.settled.notify_waiters();
    }
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
