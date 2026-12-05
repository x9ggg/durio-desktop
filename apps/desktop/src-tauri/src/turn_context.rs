//! 一个 Turn 的上下文准备（票 60；票 22「说明文件」「添加到上下文」、票 11「附件与外部引用」、票 08）。
//!
//! 宿主在受理前读取：Workspace 根说明文件、为命令发现与包管理器选择所需的项目清单，以及用户加入这一 Turn 的
//! 文件或选区。只读取，不执行任何项目脚本；读到的文本只进入模型上下文，不改变任何授权（权限只由宿主的
//! 执行授权与工具链登记决定）。
//!
//! - 说明文件：Workspace 根 `AGENTS.md`；没有时兼容 `CLAUDE.md`；两者都在只用 `AGENTS.md` 并记下另一个未加载。
//!   `AGENTS.md` 存在却读不到时是明确的缺口，不改用 `CLAUDE.md`。注入不超过 [`INJECTION_LIMIT`]，超出截断并标明。
//! - 项目清单：`package.json` 的 `packageManager` 与 `scripts`、根目录的锁文件，得出交给模型的项目事实。
//! - 附件：只接受当前 Workspace 内可读的文本文件；选区须仍是磁盘上它所依据的版本并包含选中的文本。任何一项
//!   附件不能按原样发送，整次提交不受理（不显示为已发送）。
//! - 交给模型的每份内容先落盘为 Blob，再由受理事务引用（ADR 0001）；之后文件怎么变都不改写它们。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use durio_protocol::app::{AttachmentRequest, ContextRole, FileVersion, LineRange};
use durio_protocol::control::{FollowUpAttachment, InstructionText, PreparedRule};
use serde_json::{Map, Value};

use crate::blob_store::{BlobRef, BlobStore};
use crate::editor::{Decoded, decode, version};
pub(crate) use crate::identification::{LOCKFILES, PACKAGE_JSON};
use crate::identification::{
    LockfileOutcome, Manager, PackageJsonRead, manager, present_lockfiles, read_package_json,
    scan_lockfiles,
};
pub(crate) use crate::instructions::{AGENTS, CLAUDE, INSTRUCTION_BYTE_LIMIT as INJECTION_LIMIT};
use crate::instructions::{
    GLOBAL_INSTRUCTIONS_TURN_MISSING, GLOBAL_INSTRUCTIONS_VIRTUAL_PATH, ResolvedRootOutcome,
    RunRuleTracker, contains_secret_any, format_rule_block, resolve_root_instructions,
    resolve_workspace_rules, truncate_to_limit,
};
use crate::redact::{KnownSecrets, Redactor};
use crate::store::{ContextOutcome, ContextRecord, StoredGlobalInstructions};

mod git_conflicts;

/// 目标 Workspace 关闭说明文件加载时记录的未加载原因（票 148）。
pub const INSTRUCTIONS_DISABLED_REASON: &str = "已按 Workspace 关闭说明文件加载";
/// 同项目非目标活动 Workspace 的说明文件不自动注入，显式记录的未加载原因（票 148）。
pub const SIBLING_INSTRUCTIONS_NOT_LOADED_REASON: &str = "非本次目标工作目录，需要时读取";
/// 单个文件的读取上限，也是单个附件的上限（票 11：附件单个 ≤ 32 MB）。测试中缩小，只核对边界。
#[cfg(not(test))]
const READ_LIMIT: u64 = 32 * 1024 * 1024;
#[cfg(test)]
const READ_LIMIT: u64 = 64 * 1024;
/// 一个 Turn 的附件合计上限（票 11：单 Turn ≤ 100 MB）。
#[cfg(not(test))]
const TURN_LIMIT: usize = 100 * 1024 * 1024;
#[cfg(test)]
const TURN_LIMIT: usize = 200 * 1024;

const FACTS_HEADER: &str = "Project facts that durio read from manifests at the workspace root. The files were \
only read, nothing in them was run, and none of this grants any permission.";

const TEXT: &str = "text/plain; charset=utf-8";

/// 准备好的上下文：记录、已保存的用户消息、交给 Provider 的内容，以及本 Run 冻结的规则启动快照。
pub struct Prepared {
    pub records: Vec<ContextRecord>,
    /// 已保存的用户消息（输入已脱敏）。
    pub prompt: BlobRef,
    /// 交给 Provider 的用户消息：附件快照与输入。
    pub prompt_text: String,
    pub instructions: Vec<InstructionText>,
    pub project_facts: Option<String>,
    /// 本 Run 启动时冻结的 `.durio/rules/*.md` 规则快照、独立 32 KiB 预算与去重状态机（票 156）。
    pub rules: Arc<RunRuleTracker>,
}

/// 排队项在真正派发（含崩溃重启后确认启动）时按最新 Workspace 状态准备的运行时上下文（票 173）。
pub struct RuntimeContext {
    pub instructions: Vec<InstructionText>,
    pub project_facts: Option<String>,
    pub rules: Arc<RunRuleTracker>,
}

/// 运行中追问准备好的附件快照、预留规则与已落盘用户消息 Blob（票 173）。
pub struct PreparedFollowUp {
    pub records: Vec<ContextRecord>,
    pub prompt: BlobRef,
    pub wire_input: String,
    pub wire_attachments: Vec<FollowUpAttachment>,
    pub wire_rules: Vec<PreparedRule>,
}

/// 同项目内非目标的活动（未软移除）兄弟 Workspace（票 148）。
#[derive(Debug, Clone)]
pub struct SiblingWorkspace {
    pub id: String,
    pub label: String,
    pub root: PathBuf,
    pub available: bool,
}

/// 准备一个 Turn 上下文时的目标 Workspace、全局指令、按文件说明开关与同项目兄弟 Workspace 范围（票 148、票 155、票 156）。
#[derive(Debug, Clone, Copy)]
pub struct TargetContext<'a> {
    pub workspace_id: Option<&'a str>,
    pub root: &'a Path,
    pub instructions_disabled: bool,
    pub global_instructions: Option<&'a StoredGlobalInstructions>,
    pub file_overrides: Option<&'a BTreeMap<String, bool>>,
    pub siblings: &'a [SiblingWorkspace],
    /// 宿主已知秘密集合（同时覆及 `confirmed` 与 `pending`，票 156 规则解析防线）；测试未传入时仅用 `Redactor`。
    pub known_secrets: Option<&'a KnownSecrets>,
}

/// 准备 `root`（Workspace 根目录）下一个 Turn 的上下文。附件不能按原样发送或内容没能保存时为 Err（原因）；
/// 说明文件与清单的问题只记为缺口。先读取、核对全部附件，再保存任何内容。`plan` 是宿主的 Verification Plan
/// 摘要（票 67），接在项目事实之后交给模型并一同记为项目事实。
#[cfg(test)]
pub fn prepare(
    root: &Path,
    input: &str,
    attachments: &[AttachmentRequest],
    redactor: &Redactor,
    blobs: &BlobStore,
    plan: Option<&str>,
) -> Result<Prepared, String> {
    prepare_in_project(
        TargetContext {
            workspace_id: None,
            root,
            instructions_disabled: false,
            global_instructions: None,
            file_overrides: None,
            siblings: &[],
            known_secrets: None,
        },
        input,
        attachments,
        redactor,
        blobs,
        plan,
    )
}

/// 在多 Workspace 项目上下文中准备下一个 Turn 的上下文（票 148、票 155、票 156）：
/// - 全局指令启用且非空时严格先于目标 Workspace 根说明文件注入（独立 32 KiB 预算），
///   即便目标 Workspace 关闭了说明文件总开关也照常生效；若复核命中已知秘密则拒绝注入并记为 `Missing`；
/// - 附件允许引用同项目内其他可用兄弟 Workspace（记录来源 `workspace_id` + 相对路径），跨项目／已移除／不可用均拒绝；
/// - 根说明文件与项目页、Verification Plan 共用单一解析入口 [`resolve_root_instructions`]；
/// - 目标 Workspace 顶层 `.durio/rules/*.md` 拍下只读启动快照：先匹配 Turn 目标 Workspace 附件（兄弟 Workspace 同名相对路径绝不触发），
///   无效／超限／越界／命中已知秘密／停用项记为 `NotLoaded`/`Missing` 且绝不自动注入；
/// - 同项目其他未移除兄弟 Workspace 的说明文件绝不注入，显式记录为 `NotLoaded("非本次目标工作目录，需要时读取")` 并带来源 `workspace_id`。
pub fn prepare_in_project(
    target: TargetContext<'_>,
    input: &str,
    attachments: &[AttachmentRequest],
    redactor: &Redactor,
    blobs: &BlobStore,
    plan: Option<&str>,
) -> Result<Prepared, String> {
    let attached = attachments
        .iter()
        .map(|request| attachment(target, request, redactor))
        .collect::<Result<Vec<_>, _>>()?;
    let total: usize = attached
        .iter()
        .filter_map(Pending::sent_text)
        .map(str::len)
        .sum();
    if total > TURN_LIMIT {
        return Err(format!(
            "附件合计 {total} 字节，超过一个 Turn 的上限 {TURN_LIMIT} 字节"
        ));
    }

    let empty_overrides = BTreeMap::new();
    let overrides = target.file_overrides.unwrap_or(&empty_overrides);
    let fallback_secrets = KnownSecrets::default();
    let known_secrets = target.known_secrets.unwrap_or(&fallback_secrets);

    let resolved_rules = resolve_workspace_rules(
        target.root,
        target.instructions_disabled,
        overrides,
        known_secrets,
        Some(redactor),
    );
    let startup_unloaded_rules = resolved_rules.startup_unloaded_records(target.workspace_id);
    let rules = Arc::new(resolved_rules.into_tracker(target.workspace_id, target.root));

    let target_attachment_paths = target_workspace_attachment_paths(target, attachments, &rules);
    let startup_rules =
        rules.match_startup_attachments(&target_attachment_paths, known_secrets, redactor);

    let mut instructions = Vec::new();
    if let Some(global) = global_instruction(target.global_instructions, known_secrets, redactor) {
        instructions.push(global);
    }
    instructions.extend(instruction_files(target, redactor));
    instructions.extend(sibling_instruction_files(target.siblings));
    for matched in startup_rules.sent {
        instructions.push(Pending {
            role: ContextRole::RuleFile,
            workspace_id: target.workspace_id.map(str::to_owned),
            workspace_label: None,
            path: Some(matched.rel_path),
            lines: None,
            version: Some(matched.version),
            outcome: Outcome::Send {
                text: matched.content,
                truncated: matched.truncated,
            },
            trigger_path: Some(matched.trigger_path),
        });
    }
    for skipped in startup_rules.skipped {
        let outcome = if skipped.is_missing {
            Outcome::Missing(skipped.reason)
        } else {
            Outcome::NotLoaded(skipped.reason)
        };
        instructions.push(Pending {
            role: ContextRole::RuleFile,
            workspace_id: target.workspace_id.map(str::to_owned),
            workspace_label: None,
            path: Some(skipped.rel_path),
            lines: None,
            version: Some(skipped.version),
            outcome,
            trigger_path: Some(skipped.trigger_path),
        });
    }

    let (manifests, facts) = project_manifests(target.root, target.workspace_id, plan, redactor);
    let prompt_text = compose(input, &attached, target.workspace_id);
    let prompt = save(blobs, &redactor.redact(&prompt_text))?;
    let injected = injected_instructions(&instructions, attachments);
    let project_facts = facts
        .as_ref()
        .and_then(Pending::sent_text)
        .map(str::to_owned);
    let mut records: Vec<ContextRecord> = instructions
        .into_iter()
        .chain(manifests)
        .chain(facts)
        .chain(attached)
        .map(|pending| pending.save(blobs))
        .collect::<Result<_, _>>()?;
    records.extend(startup_unloaded_rules);
    Ok(Prepared {
        records,
        prompt,
        prompt_text,
        instructions: injected,
        project_facts,
        rules,
    })
}

/// 为已在队列中登记过 `turn`/`turn_context` 的排队项准备派发时刻的运行时说明文件、项目事实与规则追踪器（票 173）。
pub fn prepare_runtime_context(
    target: TargetContext<'_>,
    attachment_paths: &[String],
    redactor: &Redactor,
    plan: Option<&str>,
) -> RuntimeContext {
    let empty_overrides = BTreeMap::new();
    let overrides = target.file_overrides.unwrap_or(&empty_overrides);
    let fallback_secrets = KnownSecrets::default();
    let known_secrets = target.known_secrets.unwrap_or(&fallback_secrets);

    let resolved_rules = resolve_workspace_rules(
        target.root,
        target.instructions_disabled,
        overrides,
        known_secrets,
        Some(redactor),
    );
    let rules = Arc::new(resolved_rules.into_tracker(target.workspace_id, target.root));
    let target_rel_paths: Vec<String> = attachment_paths
        .iter()
        .filter(|p| p.as_str() != git_conflicts::LABEL)
        .filter_map(|p| rules.target_rel_path(&target.root.join(p).to_string_lossy()))
        .collect();
    let has_git_conflicts = attachment_paths.iter().any(|p| p == git_conflicts::LABEL);
    let startup_rules = rules.match_startup_attachments(&target_rel_paths, known_secrets, redactor);

    let mut instructions = Vec::new();
    if let Some(global) = global_instruction(target.global_instructions, known_secrets, redactor) {
        instructions.push(global);
    }
    instructions.extend(instruction_files(target, redactor));
    instructions.extend(sibling_instruction_files(target.siblings));
    for matched in startup_rules.sent {
        instructions.push(Pending {
            role: ContextRole::RuleFile,
            workspace_id: target.workspace_id.map(str::to_owned),
            workspace_label: None,
            path: Some(matched.rel_path),
            lines: None,
            version: Some(matched.version),
            outcome: Outcome::Send {
                text: matched.content,
                truncated: matched.truncated,
            },
            trigger_path: Some(matched.trigger_path),
        });
    }
    let (_, facts) = project_manifests(target.root, target.workspace_id, plan, redactor);
    let conditional: &[AttachmentRequest] = if has_git_conflicts {
        &[AttachmentRequest::GitConflicts]
    } else {
        &[]
    };
    let injected = injected_instructions(&instructions, conditional);
    let project_facts = facts
        .as_ref()
        .and_then(Pending::sent_text)
        .map(str::to_owned);
    RuntimeContext {
        instructions: injected,
        project_facts,
        rules,
    }
}

/// 为运行中追问（`HostFrame::FollowUp`）准备附件快照（沿用单文件与单 Turn 上限）并在当前 Run 的 `RunRuleTracker`
/// 上两阶段预留命中的 `.durio/rules/*.md` 规则（票 173）。
pub fn prepare_followup_in_project(
    target: TargetContext<'_>,
    followup_id: &str,
    input: &str,
    attachments: &[AttachmentRequest],
    rules: &RunRuleTracker,
    redactor: &Redactor,
    blobs: &BlobStore,
) -> Result<PreparedFollowUp, String> {
    let attached = attachments
        .iter()
        .map(|request| attachment(target, request, redactor))
        .collect::<Result<Vec<_>, _>>()?;
    let total: usize = attached
        .iter()
        .filter_map(Pending::sent_text)
        .map(str::len)
        .sum();
    if total > TURN_LIMIT {
        return Err(format!(
            "附件合计 {total} 字节，超过一个 Turn 的上限 {TURN_LIMIT} 字节"
        ));
    }

    let fallback_secrets = KnownSecrets::default();
    let known_secrets = target.known_secrets.unwrap_or(&fallback_secrets);
    let target_attachment_paths = target_workspace_attachment_paths(target, attachments, rules);
    let reservation_id = format!("followup:{followup_id}");
    let wire_rules = rules.reserve_for_followup(
        &reservation_id,
        &target_attachment_paths,
        known_secrets,
        redactor,
    );

    // 任一 Blob 落盘失败（例如 ENOSPC）均必须退还规则预留与 32 KiB 预算，绝不泄漏（票 173）。
    let persist_blobs =
        || -> Result<(Vec<ContextRecord>, Vec<FollowUpAttachment>, BlobRef), String> {
            let mut wire_attachments = Vec::new();
            let mut records = Vec::with_capacity(attached.len());
            for pending in attached {
                let path = pending.path.clone().unwrap_or_default();
                let content = pending.sent_text().unwrap_or_default().to_owned();
                let workspace_id = pending.workspace_id.clone();
                let workspace_label = pending.workspace_label.clone();
                let start_line = pending.lines.as_ref().map(|r| r.start);
                let end_line = pending.lines.as_ref().map(|r| r.end);
                let record = pending.save(blobs)?;
                if let ContextOutcome::Sent { ref snapshot, .. } = record.outcome {
                    wire_attachments.push(FollowUpAttachment {
                        path,
                        content,
                        sha256: snapshot.id().to_owned(),
                        workspace_id,
                        workspace_label,
                        start_line,
                        end_line,
                    });
                }
                records.push(record);
            }
            let full_prompt = format_followup_prompt(input, &wire_attachments, &wire_rules);
            let prompt = save(blobs, &redactor.redact(&full_prompt))?;
            Ok((records, wire_attachments, prompt))
        };

    let (records, wire_attachments, prompt) = match persist_blobs() {
        Ok(built) => built,
        Err(err) => {
            rules.settle(&reservation_id, false);
            return Err(err);
        }
    };

    Ok(PreparedFollowUp {
        records,
        prompt,
        wire_input: input.to_owned(),
        wire_attachments,
        wire_rules,
    })
}

fn escape_xml_attr(value: &str) -> String {
    value.replace('"', "&quot;")
}

/// 按与 Gateway `composeFollowUpPrompt` 严格一致的规范格式拼装追问提示词，保留 `workspace`/`workspaceId`/行范围（票 173）。
pub(crate) fn format_followup_prompt(
    input: &str,
    attachments: &[FollowUpAttachment],
    rules: &[PreparedRule],
) -> String {
    let mut parts = Vec::with_capacity(rules.len() + attachments.len() + 1);
    for rule in rules {
        parts.push(format!(
            "<durio-rule path=\"{}\" trigger=\"{}\">\n{}\n</durio-rule>",
            escape_xml_attr(&rule.path),
            escape_xml_attr(&rule.trigger_path),
            rule.content
        ));
    }
    for att in attachments {
        let mut attrs = Vec::new();
        if let Some(label) = &att.workspace_label {
            attrs.push(format!("workspace=\"{}\"", escape_xml_attr(label)));
        }
        if let Some(ws_id) = &att.workspace_id {
            attrs.push(format!("workspaceId=\"{}\"", escape_xml_attr(ws_id)));
        }
        attrs.push(format!("path=\"{}\"", escape_xml_attr(&att.path)));
        match (att.start_line, att.end_line) {
            (Some(start), Some(end)) => attrs.push(format!("lines=\"{start}-{end}\"")),
            (Some(start), None) => attrs.push(format!("startLine=\"{start}\"")),
            (None, Some(end)) => attrs.push(format!("endLine=\"{end}\"")),
            (None, None) => {}
        }
        attrs.push(format!("sha256=\"{}\"", escape_xml_attr(&att.sha256)));
        parts.push(format!(
            "<durio-attachment {}>\n{}\n</durio-attachment>",
            attrs.join(" "),
            att.content
        ));
    }
    parts.push(input.to_owned());
    parts.join("\n\n")
}

/// 仅提取归属目标 Workspace 的文件／选区附件的规范化相对路径（兄弟 Workspace 同名相对路径与 GitConflicts 绝不纳入）。
fn target_workspace_attachment_paths(
    target: TargetContext<'_>,
    attachments: &[AttachmentRequest],
    rules: &RunRuleTracker,
) -> Vec<String> {
    let mut paths = Vec::new();
    for req in attachments {
        let (path, ws_id) = match req {
            AttachmentRequest::File { path, workspace_id }
            | AttachmentRequest::Selection {
                path, workspace_id, ..
            } => (path.as_str(), workspace_id.as_deref()),
            AttachmentRequest::GitConflicts => continue,
        };
        if let Some(other_id) = ws_id
            && target.workspace_id != Some(other_id)
        {
            continue;
        }
        let joined = target.root.join(path);
        if let Some(rel) = rules.target_rel_path(&joined.to_string_lossy()) {
            paths.push(rel);
        }
    }
    paths
}

fn injected_instructions(
    instructions: &[Pending],
    attachments: &[AttachmentRequest],
) -> Vec<InstructionText> {
    let mut injected: Vec<_> = instructions
        .iter()
        .filter_map(|p| p.sent_text().map(|text| (p.role, p.path.clone(), text)))
        .map(|(role, path, content)| match role {
            ContextRole::GlobalInstructions => InstructionText {
                path: GLOBAL_INSTRUCTIONS_VIRTUAL_PATH.to_owned(),
                content: content.to_owned(),
            },
            ContextRole::RuleFile => {
                let rel_path = path.unwrap_or_default();
                InstructionText {
                    content: format_rule_block(&rel_path, content),
                    path: rel_path,
                }
            }
            _ => InstructionText {
                path: path.unwrap_or_default(),
                content: content.to_owned(),
            },
        })
        .collect();
    if attachments.contains(&AttachmentRequest::GitConflicts) {
        injected.push(InstructionText {
            path: "durio:git-conflict-resolution".into(),
            content: git_conflicts::CONVENTION.into(),
        });
    }
    injected
}

/// 尚未保存内容的一项记录。
struct Pending {
    role: ContextRole,
    workspace_id: Option<String>,
    workspace_label: Option<String>,
    path: Option<String>,
    lines: Option<LineRange>,
    version: Option<FileVersion>,
    outcome: Outcome,
    trigger_path: Option<String>,
}

enum Outcome {
    Send { text: String, truncated: bool },
    Read,
    NotLoaded(String),
    Absent,
    Missing(String),
}

impl Pending {
    fn at(role: ContextRole, path: &str, version: Option<FileVersion>, outcome: Outcome) -> Self {
        Self {
            role,
            workspace_id: None,
            workspace_label: None,
            path: Some(path.to_owned()),
            lines: None,
            version,
            outcome,
            trigger_path: None,
        }
    }

    fn with_workspace(mut self, workspace_id: Option<&str>, workspace_label: Option<&str>) -> Self {
        self.workspace_id = workspace_id.map(str::to_owned);
        self.workspace_label = workspace_label.map(str::to_owned);
        self
    }

    fn sent_text(&self) -> Option<&str> {
        match &self.outcome {
            Outcome::Send { text, .. } => Some(text),
            _ => None,
        }
    }

    /// 交给模型的内容先落盘，再成为记录。
    fn save(self, blobs: &BlobStore) -> Result<ContextRecord, String> {
        let outcome = match self.outcome {
            Outcome::Send { text, truncated } => ContextOutcome::Sent {
                snapshot: save(blobs, &text)?,
                truncated,
            },
            Outcome::Read => ContextOutcome::Read,
            Outcome::NotLoaded(reason) => ContextOutcome::NotLoaded(reason),
            Outcome::Absent => ContextOutcome::Absent,
            Outcome::Missing(reason) => ContextOutcome::Missing(reason),
        };
        Ok(ContextRecord {
            role: self.role,
            workspace_id: self.workspace_id,
            path: self.path,
            lines: self.lines,
            version: self.version,
            outcome,
            trigger_path: self.trigger_path,
        })
    }
}

fn save(blobs: &BlobStore, text: &str) -> Result<BlobRef, String> {
    blobs
        .put(text.as_bytes(), TEXT)
        .map_err(|e| format!("没能保存上下文内容：{e}"))
}

/// 在 Workspace 根目录下按相对路径读到的文件。
pub(crate) enum Found {
    Bytes(Vec<u8>, FileVersion),
    Absent,
    Problem(String),
}

/// 读取 `root` 下的 `path`：解析链接后须仍在 `root` 内、是普通文件且不超过读取上限。
pub(crate) fn read_in(root: &Path, path: &str) -> Found {
    let joined = root.join(path);
    let real = match joined.canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if joined.symlink_metadata().is_ok() {
                return Found::Problem("符号链接目标不存在或无法解析".into());
            }
            return Found::Absent;
        }
        Err(e) => return Found::Problem(format!("无法读取：{e}")),
    };
    if !real.starts_with(root) {
        return Found::Problem("指向当前 Workspace 之外".into());
    }
    read_file(&real).unwrap_or_else(Found::Problem)
}

/// 普通文件且不超过读取上限时读出全部内容与版本。
fn read_file(real: &Path) -> Result<Found, String> {
    let unreadable = |e: std::io::Error| format!("无法读取：{e}");
    let meta = std::fs::metadata(real).map_err(unreadable)?;
    if !meta.is_file() {
        return Err("不是普通文件".into());
    }
    require_read_size(meta.len())?;
    let bytes = std::fs::read(real).map_err(unreadable)?;
    let v = version(&bytes);
    Ok(Found::Bytes(bytes, v))
}

/// 文件与宿主生成附件共用单项大小门槛，恰好到上限仍可发送。
fn require_read_size(size: u64) -> Result<(), String> {
    if size > READ_LIMIT {
        return Err(format!("{size} 字节，超过上限 {READ_LIMIT} 字节"));
    }
    Ok(())
}

/// 可以交给模型的文本：可靠解码，且不含宿主已知的秘密。
pub(crate) fn text_of(bytes: &[u8], redactor: &Redactor) -> Result<String, String> {
    let Decoded::Text(_, text) = decode(bytes) else {
        return Err("不是可读的文本（二进制或无法解码）".into());
    };
    if redactor.contains_secret(&text) {
        return Err("含宿主已知的秘密，不能交给模型".into());
    }
    Ok(text)
}

// —— 全局指令与说明文件 ——

/// 应用顶层全局指令的 Turn 准备防线（票 155 防线 ②）：
/// - 为空时不注入空块且不记冗杂条目；
/// - 停用时不注入，显式记为 `NotLoaded`（无快照 Blob）；
/// - 启用且非空时使用 `KnownSecrets`（同时覆及 `confirmed` 与 `pending`）与最新 `Redactor` 复核：
///   命中已知秘密则拒绝注入并记为 `Missing`（零明文进 Blob／提示词／Trace／导出）；
/// - 否则按独立 32 KiB 预算截断并作为首项注入（严格先于目标 Workspace 根说明文件）。
fn global_instruction(
    stored: Option<&StoredGlobalInstructions>,
    known_secrets: &KnownSecrets,
    redactor: &Redactor,
) -> Option<Pending> {
    let stored = stored?;
    if stored.content.trim().is_empty() {
        return None;
    }
    let outcome = if !stored.enabled {
        Outcome::NotLoaded("全局指令已停用".into())
    } else if contains_secret_any(known_secrets, Some(redactor), &stored.content) {
        Outcome::Missing(GLOBAL_INSTRUCTIONS_TURN_MISSING.into())
    } else {
        let (text, truncated) = truncate_to_limit(stored.content.clone(), INJECTION_LIMIT);
        Outcome::Send { text, truncated }
    };
    Some(Pending {
        role: ContextRole::GlobalInstructions,
        workspace_id: None,
        workspace_label: None,
        path: None,
        lines: None,
        version: None,
        outcome,
        trigger_path: None,
    })
}

/// 按优先级的目标 Workspace 说明文件记录：与项目页、Verification Plan 共用单一解析入口（票 148、票 155）。
fn instruction_files(target: TargetContext<'_>, redactor: &Redactor) -> Vec<Pending> {
    let empty_overrides = BTreeMap::new();
    let overrides = target.file_overrides.unwrap_or(&empty_overrides);
    let resolved = resolve_root_instructions(
        target.root,
        target.instructions_disabled,
        overrides,
        redactor,
    );

    if target.instructions_disabled {
        let mut records: Vec<Pending> = resolved
            .files
            .into_iter()
            .filter(|file| file.present)
            .map(|file| {
                Pending::at(
                    ContextRole::InstructionFile,
                    file.rel_path,
                    file.version,
                    Outcome::NotLoaded(INSTRUCTIONS_DISABLED_REASON.into()),
                )
                .with_workspace(target.workspace_id, None)
            })
            .collect();
        if records.is_empty() {
            records.push(
                Pending::at(
                    ContextRole::InstructionFile,
                    AGENTS,
                    None,
                    Outcome::NotLoaded(INSTRUCTIONS_DISABLED_REASON.into()),
                )
                .with_workspace(target.workspace_id, None),
            );
        }
        return records;
    }

    let mut iter = resolved.files.into_iter();
    let agents = iter
        .next()
        .expect("resolve_root_instructions 总是先返回 AGENTS.md");
    let claude = iter
        .next()
        .expect("resolve_root_instructions 总是次返回 CLAUDE.md");
    let agents_absent = matches!(agents.outcome, ResolvedRootOutcome::Absent);
    let include_claude = agents_absent || claude.present;

    let mut records = vec![pending_from_resolved(agents, target.workspace_id)];
    if include_claude {
        records.push(pending_from_resolved(claude, target.workspace_id));
    }
    records
}

fn pending_from_resolved(
    file: crate::instructions::ResolvedRootFile,
    workspace_id: Option<&str>,
) -> Pending {
    let outcome = match file.outcome {
        ResolvedRootOutcome::Load {
            text, truncated, ..
        } => Outcome::Send { text, truncated },
        ResolvedRootOutcome::NotLoaded(reason) => Outcome::NotLoaded(reason),
        ResolvedRootOutcome::Absent => Outcome::Absent,
        ResolvedRootOutcome::Missing(reason) => Outcome::Missing(reason),
    };
    Pending::at(
        ContextRole::InstructionFile,
        file.rel_path,
        file.version,
        outcome,
    )
    .with_workspace(workspace_id, None)
}

/// 同项目非目标活动 Workspace 的说明文件绝不注入，显式记录为未加载并携带来源 `workspace_id`（票 148）。
fn sibling_instruction_files(siblings: &[SiblingWorkspace]) -> Vec<Pending> {
    let mut records = Vec::new();
    for sibling in siblings {
        if !sibling.available {
            continue;
        }
        for name in [AGENTS, CLAUDE] {
            if let Some(version) = probe_instruction_file(&sibling.root, name) {
                records.push(
                    Pending::at(
                        ContextRole::InstructionFile,
                        name,
                        version,
                        Outcome::NotLoaded(SIBLING_INSTRUCTIONS_NOT_LOADED_REASON.into()),
                    )
                    .with_workspace(Some(&sibling.id), Some(&sibling.label)),
                );
            }
        }
    }
    records
}

/// 探测根目录下是否存在说明文件：存在时返回 `Some(Option<FileVersion>)`，不存在返回 `None`。
fn probe_instruction_file(root: &Path, name: &str) -> Option<Option<FileVersion>> {
    match read_in(root, name) {
        Found::Absent => None,
        Found::Bytes(_, v) => Some(Some(v)),
        Found::Problem(_) => Some(None),
    }
}

/// 不超过注入上限的前缀（落在字符边界上），以及是否截断。
fn truncated(text: String) -> (String, bool) {
    truncate_to_limit(text, INJECTION_LIMIT)
}

// —— 项目清单 ——

/// 清单的记录，以及由它们得出的项目事实与其后的 Verification Plan 摘要（票 67；两者都没有时为 None）。
fn project_manifests(
    root: &Path,
    workspace_id: Option<&str>,
    plan: Option<&str>,
    redactor: &Redactor,
) -> (Vec<Pending>, Option<Pending>) {
    let (package_record, package) = package_json(root, workspace_id);
    let mut records = vec![package_record];
    let lock_entries = scan_lockfiles(root);
    for entry in &lock_entries {
        match &entry.outcome {
            LockfileOutcome::Present(version) => records.push(
                Pending::at(
                    ContextRole::ProjectManifest,
                    entry.name,
                    Some(version.clone()),
                    Outcome::Read,
                )
                .with_workspace(workspace_id, None),
            ),
            LockfileOutcome::Problem(reason) => records.push(
                Pending::at(
                    ContextRole::ProjectManifest,
                    entry.name,
                    None,
                    Outcome::Missing(reason.clone()),
                )
                .with_workspace(workspace_id, None),
            ),
        }
    }
    let locks = present_lockfiles(&lock_entries);
    let manifests =
        (package.is_some() || !locks.is_empty()).then(|| facts_text(package.as_ref(), &locks));
    let Some(text) = with_plan(manifests, plan) else {
        return (records, None);
    };
    let outcome = match truncated(text) {
        (text, _) if redactor.redact(&text) != text => {
            Outcome::Missing("含宿主已知的秘密，未交给模型".into())
        }
        (text, truncated) => Outcome::Send { text, truncated },
    };
    let facts = Pending {
        role: ContextRole::ProjectFacts,
        workspace_id: workspace_id.map(str::to_owned),
        workspace_label: None,
        path: None,
        lines: None,
        version: None,
        outcome,
        trigger_path: None,
    };
    (records, Some(facts))
}

/// `package.json` 的记录与它的内容（读到且是 JSON 对象时），复用 `identification::read_package_json`。
fn package_json(root: &Path, workspace_id: Option<&str>) -> (Pending, Option<Map<String, Value>>) {
    let at = |version, outcome| {
        Pending::at(ContextRole::ProjectManifest, PACKAGE_JSON, version, outcome)
            .with_workspace(workspace_id, None)
    };
    match read_package_json(root) {
        PackageJsonRead::Absent => (at(None, Outcome::Absent), None),
        PackageJsonRead::Problem { version, reason } => {
            (at(version, Outcome::Missing(reason)), None)
        }
        PackageJsonRead::Parsed {
            version, object, ..
        } => (at(Some(version), Outcome::Read), Some(object)),
    }
}

/// 交给模型的项目事实：清单得出的事实，其后是 Verification Plan 摘要（票 67）；两者都没有时为 None。
fn with_plan(manifests: Option<String>, plan: Option<&str>) -> Option<String> {
    match (manifests, plan) {
        (Some(facts), Some(plan)) => Some(format!("{facts}\n\n{plan}")),
        (facts, None) => facts,
        (None, Some(plan)) => Some(plan.to_owned()),
    }
}

fn facts_text(package: Option<&Map<String, Value>>, locks: &[(&str, &str)]) -> String {
    let mut lines = vec![
        FACTS_HEADER.to_owned(),
        format!("- Package manager: {}", package_manager(package, locks)),
    ];
    let scripts = package
        .and_then(|p| p.get("scripts"))
        .and_then(Value::as_object)
        .filter(|scripts| !scripts.is_empty());
    if let Some(scripts) = scripts {
        lines.push("- package.json scripts:".into());
        for (name, command) in scripts {
            if let Some(command) = command.as_str() {
                lines.push(format!("  - {name}: {command}"));
            }
        }
    }
    lines.join("\n")
}

/// 包管理器：`packageManager` 字段优先；否则看锁文件，只有一种时采用，几种并存时不判断（与 `identification` 共用）。
fn package_manager(package: Option<&Map<String, Value>>, locks: &[(&str, &str)]) -> String {
    match manager(package, locks) {
        Manager::Declared { name, field } => {
            format!("{name} (package.json \"packageManager\": \"{field}\")")
        }
        Manager::Locked { name, files } => format!("{name} ({})", files.join(", ")),
        Manager::Unidentified => "not identified (no packageManager field or lockfile)".into(),
        Manager::Several { files } => format!(
            "undetermined: lockfiles of several package managers ({})",
            files.join(", ")
        ),
    }
}

// —— 附件 ——

/// 解析附件的来源 Workspace：省略或与目标一致时落在目标根；显式指向同项目其他可用兄弟 Workspace 时允许只读附加；
/// 跨项目、不存在、已软移除或目录不可用均明确拒绝（票 148）。
fn resolve_attachment_source<'a>(
    target: TargetContext<'a>,
    requested_workspace_id: Option<&'a str>,
    path: &str,
) -> Result<(&'a Path, Option<&'a str>, Option<&'a str>), String> {
    match requested_workspace_id {
        None => Ok((target.root, target.workspace_id, None)),
        Some(id) if target.workspace_id == Some(id) => Ok((target.root, Some(id), None)),
        Some(other_id) => {
            let Some(sibling) = target.siblings.iter().find(|s| s.id == other_id) else {
                return Err(format!(
                    "附件 {path} 所属的工作目录（{other_id}）不属于当前项目、不存在或已移除，无法附加"
                ));
            };
            if !sibling.available {
                return Err(format!(
                    "附件 {path} 所属的工作目录（{}）当前不可用，无法附加",
                    sibling.label
                ));
            }
            Ok((
                sibling.root.as_path(),
                Some(sibling.id.as_str()),
                Some(sibling.label.as_str()),
            ))
        }
    }
}

fn attachment(
    target: TargetContext<'_>,
    request: &AttachmentRequest,
    redactor: &Redactor,
) -> Result<Pending, String> {
    match request {
        AttachmentRequest::GitConflicts => git_conflicts::attachment(target.root, redactor)
            .map(|pending| pending.with_workspace(target.workspace_id, None)),
        AttachmentRequest::File { path, workspace_id } => {
            let (root, source_id, source_label) =
                resolve_attachment_source(target, workspace_id.as_deref(), path)?;
            let (bytes, v) = existing(root, path)?;
            let text = text_of(&bytes, redactor).map_err(|r| format!("附件 {path}：{r}"))?;
            let outcome = Outcome::Send {
                text,
                truncated: false,
            };
            Ok(Pending::at(ContextRole::Attachment, path, Some(v), outcome)
                .with_workspace(source_id, source_label))
        }
        AttachmentRequest::Selection {
            path,
            workspace_id,
            start_line,
            end_line,
            text,
            base,
        } => {
            let (root, source_id, source_label) =
                resolve_attachment_source(target, workspace_id.as_deref(), path)?;
            let lines = LineRange {
                start: *start_line,
                end: *end_line,
            };
            selection(root, path, lines, text, base, redactor)
                .map(|pending| pending.with_workspace(source_id, source_label))
        }
    }
}

fn existing(root: &Path, path: &str) -> Result<(Vec<u8>, FileVersion), String> {
    match read_in(root, path) {
        Found::Bytes(bytes, v) => Ok((bytes, v)),
        Found::Absent => Err(format!("附件 {path} 不存在")),
        Found::Problem(reason) => Err(format!("附件 {path}：{reason}")),
    }
}

/// 选区：磁盘仍是它所依据的版本，且该行范围包含选中的文本。
fn selection(
    root: &Path,
    path: &str,
    lines: LineRange,
    text: &str,
    base: &str,
    redactor: &Redactor,
) -> Result<Pending, String> {
    let (bytes, v) = existing(root, path)?;
    if v.sha256 != base {
        return Err(format!("附件 {path} 的选区所依据的版本已变化，请重新添加"));
    }
    let disk = text_of(&bytes, redactor).map_err(|r| format!("附件 {path}：{r}"))?;
    if !covers(&disk, lines, text) {
        return Err(format!(
            "附件 {path} 的选区与磁盘上第 {}–{} 行的内容不符",
            lines.start, lines.end
        ));
    }
    let outcome = Outcome::Send {
        text: text.to_owned(),
        truncated: false,
    };
    Ok(Pending {
        lines: Some(lines),
        ..Pending::at(ContextRole::Attachment, path, Some(v), outcome)
    })
}

/// 磁盘内容的这几行（含两端）是否包含 `text`（行尾不计 CRLF／LF 之别）。
fn covers(disk: &str, lines: LineRange, text: &str) -> bool {
    let all: Vec<&str> = disk.lines().collect();
    let (start, end) = (lines.start as usize, lines.end as usize);
    if start == 0 || start > end || end > all.len() {
        return false;
    }
    all[start - 1..end]
        .join("\n")
        .contains(&text.replace("\r\n", "\n"))
}

/// 交给 Provider 的用户消息：按加入顺序的附件快照，然后是输入。没有附件时就是输入本身。
/// 跨 Workspace 附件显式标出 `workspace` 与 `workspaceId`，避免模型与目标根内的同名路径混淆（票 148）。
fn compose(input: &str, attached: &[Pending], target_workspace_id: Option<&str>) -> String {
    let mut prompt = String::new();
    for item in attached {
        let (Some(path), Some(text), Some(v)) = (&item.path, item.sent_text(), &item.version)
        else {
            continue;
        };
        let workspace = match (&item.workspace_id, &item.workspace_label) {
            (Some(ws_id), Some(label)) if target_workspace_id != Some(ws_id.as_str()) => {
                format!(
                    " workspace=\"{}\" workspaceId=\"{}\"",
                    label.replace('"', "&quot;"),
                    ws_id.replace('"', "&quot;"),
                )
            }
            (Some(ws_id), None) if target_workspace_id != Some(ws_id.as_str()) => {
                format!(" workspaceId=\"{}\"", ws_id.replace('"', "&quot;"))
            }
            _ => String::new(),
        };
        let lines = item
            .lines
            .map(|l| format!(" lines=\"{}-{}\"", l.start, l.end))
            .unwrap_or_default();
        prompt.push_str(&format!(
            "<attachment{workspace} path=\"{}\"{lines} version=\"sha256:{}\">\n{text}\n</attachment>\n\n",
            path.replace('"', "&quot;"),
            v.sha256
        ));
    }
    prompt.push_str(input);
    prompt
}

#[cfg(test)]
mod tests;
