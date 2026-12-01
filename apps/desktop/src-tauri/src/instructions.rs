//! 全局指令、Workspace 说明文件统一解析入口与项目页只读清单（票 155）。
//!
//! - 全局指令：应用顶层单行持久化记录，独立 32 KiB 预算，严格先于目标 Workspace 根说明文件注入，
//!   即使目标 Workspace 关闭说明文件总开关也照常生效，且在保存、Turn 准备与完整备份三处均受已知秘密防线保护。
//! - 统一根说明文件解析：项目页「说明文件与规则」清单、`turn_context` 准备与 `verification::plan` 材料读取
//!   共用 [`resolve_root_instructions`]，严格执行票 22 存在优先规则（`AGENTS.md` 优先于 `CLAUDE.md`；
//!   并存时若 `AGENTS.md` 被单文件开关停用，绝不静默回退到 `CLAUDE.md`，且 Verification Plan 同步不读取）。
//! - 按需说明文件：只读枚举 Workspace 根 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`，不自动注入。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    DirectoryState, FileVersion, GlobalInstructionsSummary, GlobalInstructionsView,
    OnDemandInstructionFile, RootInstructionEffectiveState, RootInstructionFileView,
    SaveGlobalInstructions, SaveGlobalInstructionsOutcome, SaveGlobalInstructionsRefusal,
    WorkspaceInstructionsView,
};

use crate::model_service::ModelSources;
use crate::redact::Redactor;
use crate::store::{
    CoreStore, RunTargetLookup, StoredGlobalInstructions, global_instructions_on,
    model_settings_on, workspace_label,
};
use crate::turn_context::{Found, INSTRUCTIONS_DISABLED_REASON, read_in, text_of};

pub mod rules;
pub use rules::{
    RULE_BUDGET_LIMIT, RULE_CANDIDATE_LIMIT, ReserveAttempt, RunRuleTracker, format_rule_block,
    resolve_workspace_rules,
};

/// 单份说明文件与全局指令各自独立的 UTF-8 注入上限（32 KiB；票 23、票 155）。
pub const INSTRUCTION_BYTE_LIMIT: usize = 32 * 1024;
/// 全局指令发往 Provider `InstructionText` 时使用的虚拟路径标识。
pub const GLOBAL_INSTRUCTIONS_VIRTUAL_PATH: &str = "durio:global-instructions";
/// 根说明文件优先级 1。
pub const AGENTS: &str = "AGENTS.md";
/// 根说明文件优先级 2（仅在 `AGENTS.md` 不存在时生效）。
pub const CLAUDE: &str = "CLAUDE.md";
/// 根 README 文件名（按需说明文件）。
pub const README: &str = "README.md";

/// 单文件开关停用时的统一未加载原因。
pub const SINGLE_FILE_DISABLED_REASON: &str = "已按单文件开关停用";
/// 根目录已有 `AGENTS.md` 且正常生效时 `CLAUDE.md` 的未加载原因。
pub const AGENTS_SHADOWS_CLAUDE_REASON: &str = "Workspace 根目录已有 AGENTS.md，按优先级不加载";
/// 根目录已有 `AGENTS.md` 但被单文件开关停用时 `CLAUDE.md` 的未加载原因（不静默回退）。
pub const AGENTS_DISABLED_NO_FALLBACK_REASON: &str =
    "Workspace 根目录已有 AGENTS.md（已按单文件开关停用），按优先级不回退加载 CLAUDE.md";
/// 根目录已有 `AGENTS.md` 且无法读取时 `CLAUDE.md` 的未加载原因（不静默回退）。
pub const AGENTS_MISSING_NO_FALLBACK_REASON: &str = "AGENTS.md 存在但没能读取，不改用 CLAUDE.md";

/// 全局指令命中已知秘密时在顶层「指令」面板与项目页展示的处理告警。
pub const GLOBAL_INSTRUCTIONS_SECRET_WARNING: &str = "已保存的全局指令命中当前已知的秘密：发送新 Turn 时将拒绝注入并记为缺失，完整备份也会被拒绝；请修改或清空全局指令。";
/// 全局指令在 Turn 准备阶段复核命中已知秘密时的 `Missing` 原因。
pub const GLOBAL_INSTRUCTIONS_TURN_MISSING: &str =
    "全局指令含宿主已知的秘密，已拒绝注入（请前往应用顶层「指令」面板修改或清空）";
/// 完整备份前核查发现全局指令命中已知秘密时的明确拒绝文案。
pub const GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL: &str = "已保存的全局指令包含宿主当前已知的秘密，已拒绝创建完整备份；请前往应用顶层「指令」面板修改或清空全局指令后再试。";
/// 全局指令保存边界命中已知秘密时的拒绝文案。
pub const GLOBAL_INSTRUCTIONS_SAVE_SECRET_REFUSAL: &str =
    "全局指令正文包含宿主当前已知的秘密，已拒绝保存；请移除敏感凭证后再试。";

const MAX_ON_DEMAND_WALK_ENTRIES: usize = 20_000;
const MAX_ON_DEMAND_FILES: usize = 200;

/// 单源 `≈` token 估算公式：按 UTF-8 字节数 `ceil(bytes / 4)` 估算，
/// 保证全局指令编辑器、项目页预览与 Trace 实际注入估算三处口径完全一致。
pub const fn estimate_tokens(bytes: usize) -> u64 {
    bytes.div_ceil(4) as u64
}

/// 不超过注入上限的前缀（落在 UTF-8 字符边界上），以及是否发生截断。
pub fn truncate_to_limit(mut text: String, limit: usize) -> (String, bool) {
    if text.len() <= limit {
        return (text, false);
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    (text, true)
}

/// 目标 Workspace 单个根说明文件（`AGENTS.md` 或 `CLAUDE.md`）的统一解析结论。
#[derive(Debug, Clone)]
pub struct ResolvedRootFile {
    pub rel_path: &'static str,
    pub load_order: u32,
    pub present: bool,
    pub override_enabled: bool,
    pub version: Option<FileVersion>,
    pub outcome: ResolvedRootOutcome,
    /// 面向项目页管理视图展示的说明（优先级、停用、覆盖或读取失败原因）。
    pub reason: String,
}

/// 单个根说明文件的解析结果。
#[derive(Debug, Clone)]
pub enum ResolvedRootOutcome {
    Load {
        text: String,
        original_bytes: usize,
        truncated: bool,
    },
    NotLoaded(String),
    Absent,
    Missing(String),
}

/// 目标 Workspace 根说明文件的统一解析结果（按存在优先顺序包含 `AGENTS.md` 与 `CLAUDE.md`）。
#[derive(Debug, Clone)]
pub struct ResolvedRootInstructions {
    pub files: Vec<ResolvedRootFile>,
}

impl ResolvedRootInstructions {
    /// 供 Verification Plan 材料读取使用的生效根说明文件路径；
    /// 当总开关关闭、单文件停用、`AGENTS.md` 不可读或两者均不存在时为 `None`（杜绝旁路泄漏）。
    pub fn active_for_verification(&self) -> Option<&'static str> {
        self.files.iter().find_map(|file| match file.outcome {
            ResolvedRootOutcome::Load { .. } => Some(file.rel_path),
            _ => None,
        })
    }

    /// 供项目页「说明文件与规则」只读清单使用的根说明文件视图。
    pub fn project_views(&self) -> Vec<RootInstructionFileView> {
        self.files
            .iter()
            .map(|file| {
                let (effective_state, bytes, injected_bytes, truncated, estimated_tokens) =
                    match &file.outcome {
                        ResolvedRootOutcome::Load {
                            text,
                            original_bytes,
                            truncated,
                        } => (
                            RootInstructionEffectiveState::WillLoad,
                            Some(*original_bytes as u64),
                            Some(text.len() as u64),
                            *truncated,
                            Some(estimate_tokens(text.len())),
                        ),
                        ResolvedRootOutcome::NotLoaded(_) => (
                            RootInstructionEffectiveState::NotLoaded,
                            file.version.as_ref().map(|v| v.size),
                            None,
                            false,
                            None,
                        ),
                        ResolvedRootOutcome::Absent => (
                            RootInstructionEffectiveState::Absent,
                            None,
                            None,
                            false,
                            None,
                        ),
                        ResolvedRootOutcome::Missing(_) => (
                            RootInstructionEffectiveState::Missing,
                            file.version.as_ref().map(|v| v.size),
                            None,
                            false,
                            None,
                        ),
                    };
                RootInstructionFileView {
                    rel_path: file.rel_path.to_owned(),
                    load_order: file.load_order,
                    present: file.present,
                    enabled: file.override_enabled,
                    effective_state,
                    reason: file.reason.clone(),
                    bytes,
                    injected_bytes,
                    truncated,
                    estimated_tokens,
                }
            })
            .collect()
    }
}

/// 目标 Workspace 根说明文件的**唯一解析入口**（票 155）：
/// 由项目页只读清单查询、`turn_context` 准备与 `verification::plan` 材料读取三处共同使用。
///
/// 规则：
/// - 工作目录总开关关闭（`instructions_disabled == true`）：不加载任何根说明文件；
/// - 工作目录总开关开启：严格执行票 22 存在优先——
///   - `AGENTS.md` 存在时：若单文件开关停用，记 `AGENTS.md` 为 `NotLoaded(已按单文件开关停用)`，
///     且若 `CLAUDE.md` 同时存在，**绝不回退到 `CLAUDE.md`**，同样记为 `NotLoaded` 并标明不回退原因；
///   - `AGENTS.md` 存在但不可读／命中秘密时：记 `AGENTS.md` 为 `Missing`，且 `CLAUDE.md` 不回退；
///   - 仅当 `AGENTS.md` 不存在时，才按 `CLAUDE.md` 的单文件开关与可读性决定是否加载。
pub fn resolve_root_instructions(
    root: &Path,
    instructions_disabled: bool,
    overrides: &BTreeMap<String, bool>,
    redactor: &Redactor,
) -> ResolvedRootInstructions {
    let agents_enabled = overrides.get(AGENTS).copied().unwrap_or(true);
    let claude_enabled = overrides.get(CLAUDE).copied().unwrap_or(true);

    if instructions_disabled {
        return ResolvedRootInstructions {
            files: vec![
                probe_master_disabled(root, AGENTS, 1, agents_enabled),
                probe_master_disabled(root, CLAUDE, 2, claude_enabled),
            ],
        };
    }

    let agents_found = read_in(root, AGENTS);
    if matches!(agents_found, Found::Absent) {
        let agents_file = ResolvedRootFile {
            rel_path: AGENTS,
            load_order: 1,
            present: false,
            override_enabled: agents_enabled,
            version: None,
            outcome: ResolvedRootOutcome::Absent,
            reason: "工作目录根下未发现 AGENTS.md，按优先级检查 CLAUDE.md".to_owned(),
        };
        let claude_file = evaluate_candidate(
            root,
            CLAUDE,
            2,
            claude_enabled,
            read_in(root, CLAUDE),
            redactor,
            "备用根说明文件（无 AGENTS.md 时生效）",
            "工作目录根下未发现 CLAUDE.md",
        );
        return ResolvedRootInstructions {
            files: vec![agents_file, claude_file],
        };
    }

    // AGENTS.md 存在（可读或存在读取问题）：严格遵守存在优先，绝不回退加载 CLAUDE.md。
    let agents_file = evaluate_candidate(
        root,
        AGENTS,
        1,
        agents_enabled,
        agents_found,
        redactor,
        "首选根说明文件（优先于 CLAUDE.md）",
        "工作目录根下未发现 AGENTS.md",
    );
    let claude_shadow_reason = match &agents_file.outcome {
        ResolvedRootOutcome::Load { .. } => {
            if claude_enabled {
                AGENTS_SHADOWS_CLAUDE_REASON.to_owned()
            } else {
                format!("{SINGLE_FILE_DISABLED_REASON}；且{AGENTS_SHADOWS_CLAUDE_REASON}")
            }
        }
        ResolvedRootOutcome::NotLoaded(_) => {
            if claude_enabled {
                AGENTS_DISABLED_NO_FALLBACK_REASON.to_owned()
            } else {
                format!("{SINGLE_FILE_DISABLED_REASON}；且{AGENTS_DISABLED_NO_FALLBACK_REASON}")
            }
        }
        ResolvedRootOutcome::Missing(_) => {
            if claude_enabled {
                AGENTS_MISSING_NO_FALLBACK_REASON.to_owned()
            } else {
                format!("{SINGLE_FILE_DISABLED_REASON}；且{AGENTS_MISSING_NO_FALLBACK_REASON}")
            }
        }
        ResolvedRootOutcome::Absent => unreachable!("AGENTS.md 已确认存在"),
    };
    let claude_file = match read_in(root, CLAUDE) {
        Found::Absent => ResolvedRootFile {
            rel_path: CLAUDE,
            load_order: 2,
            present: false,
            override_enabled: claude_enabled,
            version: None,
            outcome: ResolvedRootOutcome::Absent,
            reason: "工作目录根下未发现 CLAUDE.md".to_owned(),
        },
        Found::Bytes(_, v) => ResolvedRootFile {
            rel_path: CLAUDE,
            load_order: 2,
            present: true,
            override_enabled: claude_enabled,
            version: Some(v),
            outcome: ResolvedRootOutcome::NotLoaded(claude_shadow_reason.clone()),
            reason: claude_shadow_reason,
        },
        Found::Problem(_) => ResolvedRootFile {
            rel_path: CLAUDE,
            load_order: 2,
            present: true,
            override_enabled: claude_enabled,
            version: None,
            outcome: ResolvedRootOutcome::NotLoaded(claude_shadow_reason.clone()),
            reason: claude_shadow_reason,
        },
    };
    ResolvedRootInstructions {
        files: vec![agents_file, claude_file],
    }
}

fn probe_master_disabled(
    root: &Path,
    rel_path: &'static str,
    load_order: u32,
    override_enabled: bool,
) -> ResolvedRootFile {
    match read_in(root, rel_path) {
        Found::Absent => ResolvedRootFile {
            rel_path,
            load_order,
            present: false,
            override_enabled,
            version: None,
            outcome: ResolvedRootOutcome::Absent,
            reason: format!("工作目录根下未发现 {rel_path}（且已关闭工作目录说明文件总开关）"),
        },
        Found::Bytes(_, v) => ResolvedRootFile {
            rel_path,
            load_order,
            present: true,
            override_enabled,
            version: Some(v),
            outcome: ResolvedRootOutcome::NotLoaded(INSTRUCTIONS_DISABLED_REASON.to_owned()),
            reason: INSTRUCTIONS_DISABLED_REASON.to_owned(),
        },
        Found::Problem(_) => ResolvedRootFile {
            rel_path,
            load_order,
            present: true,
            override_enabled,
            version: None,
            outcome: ResolvedRootOutcome::NotLoaded(INSTRUCTIONS_DISABLED_REASON.to_owned()),
            reason: INSTRUCTIONS_DISABLED_REASON.to_owned(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_candidate(
    _root: &Path,
    rel_path: &'static str,
    load_order: u32,
    override_enabled: bool,
    found: Found,
    redactor: &Redactor,
    active_label: &str,
    absent_label: &str,
) -> ResolvedRootFile {
    match found {
        Found::Absent => ResolvedRootFile {
            rel_path,
            load_order,
            present: false,
            override_enabled,
            version: None,
            outcome: ResolvedRootOutcome::Absent,
            reason: absent_label.to_owned(),
        },
        Found::Problem(problem) => {
            if !override_enabled {
                ResolvedRootFile {
                    rel_path,
                    load_order,
                    present: true,
                    override_enabled,
                    version: None,
                    outcome: ResolvedRootOutcome::NotLoaded(SINGLE_FILE_DISABLED_REASON.to_owned()),
                    reason: SINGLE_FILE_DISABLED_REASON.to_owned(),
                }
            } else {
                ResolvedRootFile {
                    rel_path,
                    load_order,
                    present: true,
                    override_enabled,
                    version: None,
                    outcome: ResolvedRootOutcome::Missing(problem.clone()),
                    reason: problem,
                }
            }
        }
        Found::Bytes(bytes, v) => {
            if !override_enabled {
                return ResolvedRootFile {
                    rel_path,
                    load_order,
                    present: true,
                    override_enabled,
                    version: Some(v),
                    outcome: ResolvedRootOutcome::NotLoaded(SINGLE_FILE_DISABLED_REASON.to_owned()),
                    reason: SINGLE_FILE_DISABLED_REASON.to_owned(),
                };
            }
            match text_of(&bytes, redactor) {
                Ok(text) => {
                    let original_bytes = text.len();
                    let (text, truncated) = truncate_to_limit(text, INSTRUCTION_BYTE_LIMIT);
                    let reason = if truncated {
                        format!(
                            "{active_label}；超过 {INSTRUCTION_BYTE_LIMIT} 字节上限，将截断注入"
                        )
                    } else {
                        active_label.to_owned()
                    };
                    ResolvedRootFile {
                        rel_path,
                        load_order,
                        present: true,
                        override_enabled,
                        version: Some(v),
                        outcome: ResolvedRootOutcome::Load {
                            text,
                            original_bytes,
                            truncated,
                        },
                        reason,
                    }
                }
                Err(problem) => ResolvedRootFile {
                    rel_path,
                    load_order,
                    present: true,
                    override_enabled,
                    version: Some(v),
                    outcome: ResolvedRootOutcome::Missing(problem.clone()),
                    reason: problem,
                },
            }
        }
    }
}

/// 刷新当前启用的模型服务凭证到 `ModelSources::known_secrets()`（只读、尽力加载，不阻塞无服务或已停用状态）。
pub(crate) fn prime_known_secrets(store: &Mutex<CoreStore>, sources: &ModelSources) {
    let saved = CoreStore::lock(store).and_then(|s| s.model_settings().map_err(|e| e.to_string()));
    let _ = crate::model_service::select(sources, saved);
}

/// 检查文本是否命中宿主当前已知秘密（同时覆及 `confirmed` 与 `pending` 集合）。
pub(crate) fn contains_known_secret(sources: &ModelSources, text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    sources
        .known_secrets()
        .with_settings_secrets(|secrets| secrets.contains_secret(text))
}

/// 完整备份前核查防线（票 155 防线 ③）：检查指定只读核心库连接上的已保存全局指令是否命中当前已知秘密；
/// 若命中则直接拒绝创建备份并说明清理指引（绝不静默改写备份快照）。全部只读查询接入 `ObservedReadOnlyConn` 损坏观测；
/// 与 `RunManager::export_scan` 保持一致的 fail-closed 口径：当全局指令非空且当前启用的模型服务凭证无法核对时，拒绝创建备份。
pub(crate) fn verify_global_instructions_for_backup(
    conn: &crate::store::ObservedReadOnlyConn,
    sources: &ModelSources,
) -> Result<(), String> {
    let has_table: bool = conn
        .observe(conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'global_instructions')",
            [],
            |r| r.get(0),
        ))
        .map_err(|e| format!("核查全局指令表失败：{e}"))?;
    if !has_table {
        return Ok(());
    }
    let stored = conn
        .observe(global_instructions_on(conn))
        .map_err(|e| format!("读取全局指令失败：{e}"))?;
    if stored.content.is_empty() {
        return Ok(());
    }
    if contains_known_secret(sources, &stored.content) {
        return Err(GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL.to_owned());
    }
    let saved = conn
        .observe(model_settings_on(conn))
        .map_err(|e| format!("读取模型服务设置失败：{e}"))?;
    let withheld = saved
        .as_ref()
        .is_some_and(|s| crate::model_service::unusable_state(s.state).is_some());
    let selected = crate::model_service::select(sources, Ok(saved));
    if contains_known_secret(sources, &stored.content) {
        return Err(GLOBAL_INSTRUCTIONS_BACKUP_REFUSAL.to_owned());
    }
    match (&selected.active, &selected.service) {
        (_, Ok(_)) => Ok(()),
        (
            durio_protocol::app::ActiveModel::Unusable {
                source: durio_protocol::app::ModelSource::Settings { .. },
                ..
            },
            Err(_),
        ) if withheld => Ok(()),
        (_, Err(reason)) => Err(format!(
            "无法核对当前模型服务的凭证（{reason}），已拒绝创建完整备份"
        )),
    }
}

/// 校验按文件说明开关允许的相对路径：仅允许根目录 `AGENTS.md`、`CLAUDE.md`
/// 或预留的 `.durio/rules/<name>.md` 单层规则文件路径（拒绝首尾空白与空文件名）。
pub fn validate_override_rel_path(rel_path: &str) -> Result<String, String> {
    if rel_path.is_empty() {
        return Err("说明文件路径不能为空".to_owned());
    }
    if rel_path.trim() != rel_path
        || rel_path.contains('\0')
        || rel_path.contains('\\')
        || rel_path.starts_with('/')
        || rel_path.chars().any(char::is_control)
    {
        return Err(format!("非法说明文件路径：{rel_path}"));
    }
    if rel_path == AGENTS || rel_path == CLAUDE {
        return Ok(rel_path.to_owned());
    }
    if let Some(rest) = rel_path.strip_prefix(".durio/rules/")
        && rest.len() > ".md".len()
        && !rest.contains('/')
        && rest != "."
        && rest != ".."
        && rest.ends_with(".md")
    {
        return Ok(rel_path.to_owned());
    }
    Err(format!(
        "仅支持切换根目录 AGENTS.md、CLAUDE.md 或 .durio/rules/*.md 的开关：{rel_path}"
    ))
}

/// 只读扫描 Workspace 内的按需说明文件（根目录 `README.md` 与子目录 `AGENTS.md`/`CLAUDE.md`）。
pub fn scan_on_demand_files(root: &Path) -> (Vec<OnDemandInstructionFile>, bool, Vec<String>) {
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    let mut truncated = false;
    let mut visited = 0usize;

    for result in crate::project_files::walker(root, false, |_| true).build() {
        visited += 1;
        if visited > MAX_ON_DEMAND_WALK_ENTRIES {
            truncated = true;
            break;
        }
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                if warnings.len() < 16 {
                    warnings.push(format!("部分目录未能读取：{error}"));
                }
                continue;
            }
        };
        let depth = entry.depth();
        if depth == 0 {
            continue;
        }
        if !entry.file_type().is_some_and(|ft| ft.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        let note = if depth == 1 && name.eq_ignore_ascii_case(README) {
            "项目根 README · 需要时读取"
        } else if depth >= 2 && (name == AGENTS || name == CLAUDE) {
            "子目录说明文件 · 需要时读取"
        } else {
            continue;
        };
        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let Some(rel_str) = rel.to_str() else {
            continue;
        };
        if files.len() >= MAX_ON_DEMAND_FILES {
            truncated = true;
            break;
        }
        let bytes = entry.metadata().ok().map(|m| m.len());
        files.push(OnDemandInstructionFile {
            rel_path: rel_str.replace('\\', "/"),
            note: note.to_owned(),
            bytes,
        });
    }

    // 根目录 README 排在最前，其余子目录说明文件按相对路径升序排列。
    files.sort_by(|a, b| {
        let a_root = !a.rel_path.contains('/');
        let b_root = !b.rel_path.contains('/');
        b_root
            .cmp(&a_root)
            .then_with(|| a.rel_path.cmp(&b.rel_path))
    });
    (files, truncated, warnings)
}

/// 宿主全局指令与项目页说明文件管理服务（票 155）。
pub struct InstructionsService {
    store: Arc<Mutex<CoreStore>>,
    sources: Arc<ModelSources>,
}

impl InstructionsService {
    pub fn new(store: Arc<Mutex<CoreStore>>, sources: Arc<ModelSources>) -> Self {
        Self { store, sources }
    }

    /// 读取应用顶层全局指令视图，并对照当前宿主已知秘密生成告警标志（不含秘密原文）。
    pub fn global_instructions(&self) -> Result<GlobalInstructionsView, String> {
        prime_known_secrets(&self.store, &self.sources);
        let stored = {
            let store = CoreStore::lock(&self.store)?;
            store
                .global_instructions()
                .map_err(|e| format!("读取全局指令失败：{e}"))?
        };
        Ok(self.build_global_view(stored))
    }

    /// 保存应用顶层全局指令（防线 ①：UTF-8 ≤ 32 KiB 校验 + `KnownSecrets` `confirmed` & `pending` 校验）。
    pub fn save_global_instructions(
        &self,
        request: SaveGlobalInstructions,
    ) -> SaveGlobalInstructionsOutcome {
        let bytes = request.content.len();
        if bytes > INSTRUCTION_BYTE_LIMIT {
            return SaveGlobalInstructionsOutcome::Refused {
                reason: SaveGlobalInstructionsRefusal::TooLarge {
                    bytes: bytes as u64,
                    max_bytes: INSTRUCTION_BYTE_LIMIT as u64,
                },
            };
        }
        // 在拿 CoreStore 锁前刷新当前启用模型服务的凭证，确保刚配置或重启后的已知秘密已纳入。
        prime_known_secrets(&self.store, &self.sources);

        // 遵循与 model_settings.rs 一致的锁序：先 CoreStore、再 KnownSecrets，避免竞态与锁序反转。
        let mut store = match CoreStore::lock(&self.store) {
            Ok(store) => store,
            Err(detail) => {
                return SaveGlobalInstructionsOutcome::Refused {
                    reason: SaveGlobalInstructionsRefusal::Store { detail },
                };
            }
        };
        let known = self.sources.known_secrets();
        let outcome = known.with_settings_secrets(|secrets| {
            if !request.content.is_empty() && secrets.contains_secret(&request.content) {
                return Err(SaveGlobalInstructionsRefusal::ContainsKnownSecret {
                    detail: GLOBAL_INSTRUCTIONS_SAVE_SECRET_REFUSAL.to_owned(),
                });
            }
            store
                .save_global_instructions(&request.content, request.enabled)
                .map_err(|e| SaveGlobalInstructionsRefusal::Store {
                    detail: format!("保存全局指令失败：{e}"),
                })
        });
        match outcome {
            Ok(stored) => SaveGlobalInstructionsOutcome::Saved {
                view: self.build_global_view(stored),
            },
            Err(reason) => SaveGlobalInstructionsOutcome::Refused { reason },
        }
    }

    /// 查询单个未移除 Workspace 的「说明文件与规则」只读视图（票 155）。
    pub fn workspace_instructions(
        &self,
        workspace_id: &str,
    ) -> Result<WorkspaceInstructionsView, String> {
        prime_known_secrets(&self.store, &self.sources);
        let (stored_ws, overrides, stored_global) = {
            let store = CoreStore::lock(&self.store)?;
            let ws = match store
                .run_target_workspace(workspace_id)
                .map_err(|e| format!("读取工作目录失败：{e}"))?
            {
                RunTargetLookup::NotFound => return Err("找不到对应的工作目录".to_owned()),
                RunTargetLookup::Removed => return Err("该工作目录已从项目移除".to_owned()),
                RunTargetLookup::Ready(target) => target,
            };
            let overrides = store
                .workspace_instruction_overrides(workspace_id)
                .map_err(|e| format!("读取说明文件开关失败：{e}"))?;
            let global = store
                .global_instructions()
                .map_err(|e| format!("读取全局指令失败：{e}"))?;
            (ws, overrides, global)
        };

        let directory =
            crate::workspace::directory_state(&stored_ws.workspace.root_path, stored_ws.identity);
        let root_path = Path::new(&stored_ws.workspace.root_path);
        let known_secrets = self.sources.known_secrets();
        let redactor = known_secrets.redactor();
        let master_enabled = !stored_ws.instructions_disabled;

        let (
            root_files,
            on_demand_files,
            on_demand_truncated,
            mut scan_warnings,
            rule_files,
            rules_truncated,
        ) = match &directory {
            DirectoryState::Available { .. } => {
                let resolved = resolve_root_instructions(
                    root_path,
                    stored_ws.instructions_disabled,
                    &overrides,
                    &redactor,
                );
                let (on_demand, truncated, warnings) = scan_on_demand_files(root_path);
                let resolved_rules = resolve_workspace_rules(
                    root_path,
                    stored_ws.instructions_disabled,
                    &overrides,
                    known_secrets,
                    Some(&redactor),
                );
                let rule_views = resolved_rules.project_views();
                let mut all_warnings = warnings;
                all_warnings.extend(resolved_rules.scan_warnings);
                (
                    resolved.project_views(),
                    on_demand,
                    truncated,
                    all_warnings,
                    rule_views,
                    resolved_rules.truncated,
                )
            }
            DirectoryState::Unavailable { .. } => (
                vec![
                    unavailable_root_view(
                        AGENTS,
                        1,
                        overrides.get(AGENTS).copied().unwrap_or(true),
                    ),
                    unavailable_root_view(
                        CLAUDE,
                        2,
                        overrides.get(CLAUDE).copied().unwrap_or(true),
                    ),
                ],
                Vec::new(),
                false,
                vec!["工作目录当前不可用，无法扫描说明文件".to_owned()],
                Vec::new(),
                false,
            ),
        };
        scan_warnings.truncate(32);

        let global_view = self.build_global_view(stored_global);
        let global_summary = summarize_global_instructions(&global_view, master_enabled);

        Ok(WorkspaceInstructionsView {
            workspace_id: stored_ws.workspace.id,
            workspace_label: workspace_label(&stored_ws.workspace.root_path),
            workspace_root: stored_ws.workspace.root_path,
            directory,
            master_enabled,
            global_instructions: global_summary,
            root_files,
            on_demand_files,
            on_demand_truncated,
            scan_warnings,
            byte_limit: INSTRUCTION_BYTE_LIMIT as u64,
            rule_files,
            rule_budget_limit: RULE_BUDGET_LIMIT as u64,
            rule_candidate_limit: RULE_CANDIDATE_LIMIT as u32,
            rules_truncated,
        })
    }

    /// 切换某个 Workspace 单个说明文件的启停覆盖开关，并返回刷新后的只读视图。
    pub fn set_instruction_file_enabled(
        &self,
        workspace_id: &str,
        rel_path: &str,
        enabled: bool,
    ) -> Result<WorkspaceInstructionsView, String> {
        let valid_path = validate_override_rel_path(rel_path)?;
        {
            let mut store = CoreStore::lock(&self.store)?;
            store.set_workspace_instruction_override(workspace_id, &valid_path, enabled)?;
        }
        self.workspace_instructions(workspace_id)
    }

    fn build_global_view(&self, stored: StoredGlobalInstructions) -> GlobalInstructionsView {
        let bytes = stored.content.len();
        let has_secret = contains_known_secret(&self.sources, &stored.content);
        GlobalInstructionsView {
            content: stored.content,
            enabled: stored.enabled,
            updated_at: stored.updated_at,
            bytes: bytes as u64,
            max_bytes: INSTRUCTION_BYTE_LIMIT as u64,
            estimated_tokens: estimate_tokens(bytes),
            contains_known_secret: has_secret,
            secret_warning: has_secret.then(|| GLOBAL_INSTRUCTIONS_SECRET_WARNING.to_owned()),
        }
    }
}

fn unavailable_root_view(
    rel_path: &'static str,
    load_order: u32,
    enabled: bool,
) -> RootInstructionFileView {
    RootInstructionFileView {
        rel_path: rel_path.to_owned(),
        load_order,
        present: false,
        enabled,
        effective_state: RootInstructionEffectiveState::Missing,
        reason: "工作目录当前不可用，无法读取说明文件".to_owned(),
        bytes: None,
        injected_bytes: None,
        truncated: false,
        estimated_tokens: None,
    }
}

fn summarize_global_instructions(
    view: &GlobalInstructionsView,
    master_enabled: bool,
) -> GlobalInstructionsSummary {
    let has_content = !view.content.trim().is_empty();
    let status_note = if view.contains_known_secret {
        "已保存内容命中当前已知秘密，Turn 准备将拒绝注入并记为缺失，请先修改或清空".to_owned()
    } else if !view.enabled {
        "全局指令已停用，不会注入任何项目的 Turn".to_owned()
    } else if !has_content {
        "尚未填写全局指令内容，不会注入空块".to_owned()
    } else if master_enabled {
        "已启用：严格先于工作目录根说明文件注入（独立 32 KiB 预算）".to_owned()
    } else {
        "已启用：即使当前工作目录关闭了说明文件总开关，全局指令仍照常生效".to_owned()
    };
    GlobalInstructionsSummary {
        enabled: view.enabled,
        has_content,
        bytes: view.bytes,
        estimated_tokens: if view.enabled && has_content && !view.contains_known_secret {
            view.estimated_tokens
        } else {
            0
        },
        contains_known_secret: view.contains_known_secret,
        secret_warning: view.secret_warning.clone(),
        status_note,
    }
}

#[cfg(test)]
mod tests;
