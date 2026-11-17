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

use std::path::Path;

use durio_protocol::app::{AttachmentRequest, ContextRole, FileVersion, LineRange};
use durio_protocol::control::InstructionText;
use serde_json::{Map, Value};

use crate::blob_store::{BlobRef, BlobStore};
use crate::editor::{Decoded, decode, version};
use crate::redact::Redactor;
use crate::store::{ContextOutcome, ContextRecord};

mod git_conflicts;

/// 说明文件与项目事实各自的注入上限（票 23：说明文件注入 ≤ 32 KiB）。
pub const INJECTION_LIMIT: usize = 32 * 1024;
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

pub(crate) const AGENTS: &str = "AGENTS.md";
pub(crate) const CLAUDE: &str = "CLAUDE.md";
pub(crate) const PACKAGE_JSON: &str = "package.json";
/// 根目录的锁文件与它所属的包管理器。
pub(crate) const LOCKFILES: [(&str, &str); 6] = [
    ("pnpm-lock.yaml", "pnpm"),
    ("package-lock.json", "npm"),
    ("npm-shrinkwrap.json", "npm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];
const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];
const FACTS_HEADER: &str = "Project facts that durio read from manifests at the workspace root. The files were \
only read, nothing in them was run, and none of this grants any permission.";

const TEXT: &str = "text/plain; charset=utf-8";

/// 准备好的上下文：记录、已保存的用户消息，以及交给 Provider 的内容。
pub struct Prepared {
    pub records: Vec<ContextRecord>,
    /// 已保存的用户消息（输入已脱敏）。
    pub prompt: BlobRef,
    /// 交给 Provider 的用户消息：附件快照与输入。
    pub prompt_text: String,
    pub instructions: Vec<InstructionText>,
    pub project_facts: Option<String>,
}

/// 准备 `root`（Workspace 根目录）下一个 Turn 的上下文。附件不能按原样发送或内容没能保存时为 Err（原因）；
/// 说明文件与清单的问题只记为缺口。先读取、核对全部附件，再保存任何内容。`plan` 是宿主的 Verification Plan
/// 摘要（票 67），接在项目事实之后交给模型并一同记为项目事实。
pub fn prepare(
    root: &Path,
    input: &str,
    attachments: &[AttachmentRequest],
    redactor: &Redactor,
    blobs: &BlobStore,
    plan: Option<&str>,
) -> Result<Prepared, String> {
    let attached = attachments
        .iter()
        .map(|request| attachment(root, request, redactor))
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
    let instructions = instruction_files(root, redactor);
    let (manifests, facts) = project_manifests(root, plan, redactor);
    let prompt_text = compose(input, &attached);
    let prompt = save(blobs, &redactor.redact(&prompt_text))?;
    let injected = injected_instructions(&instructions, attachments);
    let project_facts = facts
        .as_ref()
        .and_then(Pending::sent_text)
        .map(str::to_owned);
    let records = instructions
        .into_iter()
        .chain(manifests)
        .chain(facts)
        .chain(attached)
        .map(|pending| pending.save(blobs))
        .collect::<Result<_, _>>()?;
    Ok(Prepared {
        records,
        prompt,
        prompt_text,
        instructions: injected,
        project_facts,
    })
}

fn injected_instructions(
    instructions: &[Pending],
    attachments: &[AttachmentRequest],
) -> Vec<InstructionText> {
    let mut injected: Vec<_> = instructions
        .iter()
        .filter_map(|p| p.sent_text().map(|text| (p.path.clone(), text)))
        .map(|(path, content)| InstructionText {
            path: path.unwrap_or_default(),
            content: content.to_owned(),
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
    path: Option<String>,
    lines: Option<LineRange>,
    version: Option<FileVersion>,
    outcome: Outcome,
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
            path: Some(path.to_owned()),
            lines: None,
            version,
            outcome,
        }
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
            path: self.path,
            lines: self.lines,
            version: self.version,
            outcome,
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
    let real = match root.join(path).canonicalize() {
        Ok(real) => real,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Found::Absent,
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
fn text_of(bytes: &[u8], redactor: &Redactor) -> Result<String, String> {
    let Decoded::Text(_, text) = decode(bytes) else {
        return Err("不是可读的文本（二进制或无法解码）".into());
    };
    if redactor.redact(&text) != text {
        return Err("含宿主已知的秘密，不能交给模型".into());
    }
    Ok(text)
}

// —— 说明文件 ——

/// 按优先级的说明文件记录（见模块说明）。
fn instruction_files(root: &Path, redactor: &Redactor) -> Vec<Pending> {
    let agents = instruction(root, AGENTS, redactor);
    let shadowed = match agents.outcome {
        Outcome::Absent => return vec![agents, instruction(root, CLAUDE, redactor)],
        Outcome::Missing(_) => "AGENTS.md 存在但没能读取，不改用 CLAUDE.md",
        _ => "Workspace 根目录已有 AGENTS.md，按优先级不加载",
    };
    let claude = match read_in(root, CLAUDE) {
        Found::Absent => None,
        Found::Bytes(_, v) => Some(Some(v)),
        Found::Problem(_) => Some(None),
    };
    let not_loaded = claude.map(|version| {
        Pending::at(
            ContextRole::InstructionFile,
            CLAUDE,
            version,
            Outcome::NotLoaded(shadowed.into()),
        )
    });
    std::iter::once(agents).chain(not_loaded).collect()
}

fn instruction(root: &Path, name: &str, redactor: &Redactor) -> Pending {
    let (version, outcome) = match read_in(root, name) {
        Found::Absent => (None, Outcome::Absent),
        Found::Problem(reason) => (None, Outcome::Missing(reason)),
        Found::Bytes(bytes, v) => match text_of(&bytes, redactor) {
            Ok(text) => {
                let (text, truncated) = truncated(text);
                (Some(v), Outcome::Send { text, truncated })
            }
            Err(reason) => (Some(v), Outcome::Missing(reason)),
        },
    };
    Pending::at(ContextRole::InstructionFile, name, version, outcome)
}

/// 不超过注入上限的前缀（落在字符边界上），以及是否截断。
fn truncated(mut text: String) -> (String, bool) {
    if text.len() <= INJECTION_LIMIT {
        return (text, false);
    }
    let mut end = INJECTION_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    (text, true)
}

// —— 项目清单 ——

/// 清单的记录，以及由它们得出的项目事实与其后的 Verification Plan 摘要（票 67；两者都没有时为 None）。
fn project_manifests(
    root: &Path,
    plan: Option<&str>,
    redactor: &Redactor,
) -> (Vec<Pending>, Option<Pending>) {
    let (package_record, package) = package_json(root);
    let mut records = vec![package_record];
    let mut locks = Vec::new();
    for (name, manager) in LOCKFILES {
        match read_in(root, name) {
            Found::Absent => continue,
            Found::Bytes(_, v) => {
                locks.push((name, manager));
                records.push(Pending::at(
                    ContextRole::ProjectManifest,
                    name,
                    Some(v),
                    Outcome::Read,
                ));
            }
            Found::Problem(reason) => records.push(Pending::at(
                ContextRole::ProjectManifest,
                name,
                None,
                Outcome::Missing(reason),
            )),
        }
    }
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
        path: None,
        lines: None,
        version: None,
        outcome,
    };
    (records, Some(facts))
}

/// `package.json` 的记录与它的内容（读到且是 JSON 对象时）。
fn package_json(root: &Path) -> (Pending, Option<Map<String, Value>>) {
    let at = |version, outcome| {
        Pending::at(ContextRole::ProjectManifest, PACKAGE_JSON, version, outcome)
    };
    match read_in(root, PACKAGE_JSON) {
        Found::Absent => (at(None, Outcome::Absent), None),
        Found::Problem(reason) => (at(None, Outcome::Missing(reason)), None),
        Found::Bytes(bytes, v) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(object)) => (at(Some(v), Outcome::Read), Some(object)),
            Ok(_) => (at(Some(v), Outcome::Missing("不是 JSON 对象".into())), None),
            Err(e) => (
                at(Some(v), Outcome::Missing(format!("无法解析：{e}"))),
                None,
            ),
        },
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

/// 包管理器：`packageManager` 字段优先；否则看锁文件，只有一种时采用，几种并存时不判断。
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

/// 包管理器的判断（交给模型的项目事实与票 67 的检查命令共用）。
pub(crate) enum Manager<'a> {
    /// `packageManager` 字段：名称与字段原文。
    Declared {
        name: &'a str,
        field: &'a str,
    },
    /// 只有一种包管理器的锁文件。
    Locked {
        name: &'a str,
        files: Vec<&'a str>,
    },
    Unidentified,
    /// 几种包管理器的锁文件并存。
    Several {
        files: Vec<&'a str>,
    },
}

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
    managers.dedup();
    match managers.as_slice() {
        [] => Manager::Unidentified,
        [one] => Manager::Locked { name: one, files },
        _ => Manager::Several { files },
    }
}

// —— 附件 ——

fn attachment(
    root: &Path,
    request: &AttachmentRequest,
    redactor: &Redactor,
) -> Result<Pending, String> {
    match request {
        AttachmentRequest::GitConflicts => git_conflicts::attachment(root, redactor),
        AttachmentRequest::File { path } => {
            let (bytes, v) = existing(root, path)?;
            let text = text_of(&bytes, redactor).map_err(|r| format!("附件 {path}：{r}"))?;
            let outcome = Outcome::Send {
                text,
                truncated: false,
            };
            Ok(Pending::at(ContextRole::Attachment, path, Some(v), outcome))
        }
        AttachmentRequest::Selection {
            path,
            start_line,
            end_line,
            text,
            base,
        } => {
            let lines = LineRange {
                start: *start_line,
                end: *end_line,
            };
            selection(root, path, lines, text, base, redactor)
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
fn compose(input: &str, attached: &[Pending]) -> String {
    let mut prompt = String::new();
    for item in attached {
        let (Some(path), Some(text), Some(v)) = (&item.path, item.sent_text(), &item.version)
        else {
            continue;
        };
        let lines = item
            .lines
            .map(|l| format!(" lines=\"{}-{}\"", l.start, l.end))
            .unwrap_or_default();
        prompt.push_str(&format!(
            "<attachment path=\"{}\"{lines} version=\"sha256:{}\">\n{text}\n</attachment>\n\n",
            path.replace('"', "&quot;"),
            v.sha256
        ));
    }
    prompt.push_str(input);
    prompt
}

#[cfg(test)]
mod tests;
