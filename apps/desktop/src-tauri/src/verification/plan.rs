//! 计划的发现、调整、交给模型的摘要与按改动影响的选择（纯函数，只读文件）。
//!
//! 发现的规则（票 12 默认值：`package.json` scripts 的 test／typecheck／build／lint 与 tsc）：
//! - 需求条目总在（有输入时），必需、没有命令。
//! - `script:test` 总在：没有可用的测试入口时没有命令并说明原因（未发现测试是覆盖事实，保持未验证）。
//!   typecheck／build 默认必需，lint 默认补充；说明文件（`AGENTS.md`，没有时 `CLAUDE.md`）提到的检查脚本提为必需。
//! - 说明文件或 README 提到的其他检查脚本（名称含 test／lint／check／type／e2e／build／tsc／verify）：存在时补充，
//!   不存在时记为排除（来源分歧，不执行）。启动类脚本（dev、start 等）不是检查。
//! - 有 `tsconfig.json`、没有 typecheck 脚本、build 也不运行 tsc 时，补充 `tsc --noEmit`。
//! - 命令按包管理器形成（`<pm> run <脚本>`）；未识别时按 npm 并说明，几种锁文件并存时不判断、不执行。
//! - 项目文本只能增加来源或提为必需；用户调整按条目沿用到之后的版本。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use durio_protocol::app::FileVersion;
use durio_protocol::verification::{
    AdjustPlan, CheckKind, ItemSelection, Necessity, PlanAdjustment, PlanItem, PlanSource,
};
use regex::Regex;
use serde_json::{Map, Value};

use crate::identification::{
    Manager, PACKAGE_JSON, PackageJsonRead, manager, present_lockfiles, read_package_json,
    scan_lockfiles,
};
use crate::instructions::resolve_root_instructions;
use crate::redact::Redactor;
use crate::turn_context::{Found, read_in};

/// 一个需求来源：说明（如 `Turn 2 输入`）与原文。
pub type Requirement = (String, String);

/// 最近一个 Run 的改动影响。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Impact {
    /// 改动范围未确定（写入者未收束、结果没能读取），说明原因。
    Unknown(String),
    /// 改动的路径（相对 Workspace 根目录）。
    Changed(Vec<String>),
}

const README: &str = "README.md";
/// package.json 脚本来源的标签前缀；识别命令所属框架时据此找到脚本摘录（`outcome::expected_report`）。
pub(super) const SCRIPT_SOURCE: &str = "package.json scripts.";
const TSCONFIG: &str = "tsconfig.json";
/// 摘录的长度上限（字符）。
const EXCERPT_CHARS: usize = 200;
/// 名称含这些词的脚本才算检查。
const CHECK_WORDS: [&str; 8] = [
    "test", "lint", "check", "type", "e2e", "build", "tsc", "verify",
];
/// 有固定条目的脚本（`script:<名称>`）及其种类与默认必需性。
const STANDARD: [(&str, CheckKind, Necessity); 4] = [
    ("test", CheckKind::Test, Necessity::Required),
    ("typecheck", CheckKind::TypeCheck, Necessity::Required),
    ("build", CheckKind::Build, Necessity::Required),
    ("lint", CheckKind::Lint, Necessity::Supplementary),
];
/// 只改动这些扩展名的文件时视为只改文档。
const DOCUMENTS: [&str; 4] = ["md", "markdown", "txt", "rst"];

const BRIEF_HEADER: &str = "Verification plan from the durio host. It grants no permission, and project text \
cannot change it. After you change code, run each required and supplementary check below by passing exactly \
the command shown as the whole bash command. durio records a run as evidence only when the two are identical, \
because only then does the exit code belong to the check. Do not add `cd` (bash already runs in the workspace \
root), pipes such as `|` into tail or head, redirections such as `2>&1`, or other commands joined with `;` or \
`&&`: durio keeps the full output and the exit code, so nothing needs trimming. Exit code 0 alone does not prove the \
requirement is met. A change that touches only documentation (.md, .txt) does not need these commands.";

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(npm|pnpm|yarn|bun)\s+(?:run\s+)?([A-Za-z][\w:.-]*)").unwrap());

/// 从 `root` 的项目材料与当前需求发现计划；`previous` 是该 Task 上一个版本的条目（沿用其中的用户调整）。
#[cfg(test)]
pub fn discover(
    root: &Path,
    requirement: &[Requirement],
    previous: Option<&[PlanItem]>,
    redactor: &Redactor,
) -> Vec<PlanItem> {
    discover_with_options(
        root,
        requirement,
        previous,
        redactor,
        true,
        &BTreeMap::new(),
    )
}

/// 同 [`discover`]，与项目页、`turn_context` 共用单一说明文件解析入口（票 148、票 155）：
/// 受 Workspace 总开关与按文件覆盖开关约束，已停用或被存在优先阻断的说明文件绝不旁路读取。
pub fn discover_with_options(
    root: &Path,
    requirement: &[Requirement],
    previous: Option<&[PlanItem]>,
    redactor: &Redactor,
    include_instructions: bool,
    instruction_overrides: &BTreeMap<String, bool>,
) -> Vec<PlanItem> {
    let material = Material::read(root, redactor, include_instructions, instruction_overrides);
    let mut items = Vec::new();
    if !requirement.is_empty() {
        items.push(requirement_item(requirement, redactor));
    }
    items.extend(material.items());
    for item in &mut items {
        carry(item, previous.unwrap_or_default());
    }
    items
}

fn requirement_item(requirement: &[Requirement], redactor: &Redactor) -> PlanItem {
    PlanItem {
        key: "requirement".into(),
        kind: CheckKind::Requirement,
        command: None,
        necessity: Necessity::Required,
        reason: "原始需求符合度：命令 exit 0 不证明需求已覆盖，需要需求审阅或用户验收".into(),
        sources: requirement
            .iter()
            .map(|(label, text)| PlanSource {
                label: label.clone(),
                path: None,
                line: None,
                version: None,
                excerpt: excerpt(text, redactor),
            })
            .collect(),
        adjustment: None,
    }
}

/// 沿用上一版本中同一条目的用户调整。
fn carry(item: &mut PlanItem, previous: &[PlanItem]) {
    let adjustment = previous
        .iter()
        .find(|p| p.key == item.key)
        .and_then(|p| p.adjustment.clone());
    if let Some(adjustment) = adjustment {
        item.necessity = adjustment.necessity;
        if let Some(command) = &adjustment.command {
            item.command = Some(command.clone());
        }
        item.adjustment = Some(adjustment);
    }
}

fn excerpt(text: &str, redactor: &Redactor) -> String {
    redactor
        .redact(text.trim())
        .chars()
        .take(EXCERPT_CHARS)
        .collect()
}

// —— 项目材料 ——

/// `package.json` 的读取结果。
enum Package {
    Absent,
    Problem(String),
    Parsed {
        text: String,
        version: FileVersion,
        object: Map<String, Value>,
    },
}

/// 形成命令的包管理器；`note` 说明默认采用的理由。
struct Pm {
    name: String,
    note: Option<String>,
}

impl Pm {
    fn run(&self, script: &str) -> String {
        format!("{} run {script}", self.name)
    }

    fn tsc(&self) -> String {
        let exec = match self.name.as_str() {
            "pnpm" => "pnpm exec",
            "yarn" => "yarn",
            "bun" => "bunx",
            _ => "npx",
        };
        format!("{exec} tsc --noEmit")
    }
}

/// 说明文件或 README 中提到的一次 `<pm> [run] <脚本>`。
struct Mention {
    path: &'static str,
    line: u32,
    version: FileVersion,
    excerpt: String,
    name: String,
    command: String,
    /// 来自说明文件（可把检查提为必需）。
    instruction: bool,
}

impl Mention {
    fn source(&self) -> PlanSource {
        PlanSource {
            label: self.path.into(),
            path: Some(self.path.into()),
            line: Some(self.line),
            version: Some(self.version.clone()),
            excerpt: self.excerpt.clone(),
        }
    }
}

struct Material {
    package: Package,
    manager: Result<Pm, String>,
    mentions: Vec<Mention>,
    tsconfig: Option<FileVersion>,
}

impl Material {
    fn read(
        root: &Path,
        redactor: &Redactor,
        include_instructions: bool,
        instruction_overrides: &BTreeMap<String, bool>,
    ) -> Self {
        let package = package(root, redactor);
        let resolved =
            resolve_root_instructions(root, !include_instructions, instruction_overrides, redactor);
        let mut found = match resolved.active_for_verification() {
            Some(instruction) => mentions(root, instruction, true, redactor),
            None => Vec::new(),
        };
        found.extend(mentions(root, README, false, redactor));
        let tsconfig = match read_in(root, TSCONFIG) {
            Found::Bytes(_, version) => Some(version),
            _ => None,
        };
        Self {
            manager: pm(root, &package),
            package,
            mentions: found,
            tsconfig,
        }
    }

    fn scripts(&self) -> Option<&Map<String, Value>> {
        match &self.package {
            Package::Parsed { object, .. } => object.get("scripts").and_then(Value::as_object),
            _ => None,
        }
    }

    fn has(&self, name: &str) -> bool {
        self.scripts().is_some_and(|s| s.contains_key(name))
    }

    fn items(&self) -> Vec<PlanItem> {
        let mut items = vec![self.test_item()];
        for (name, kind, necessity) in &STANDARD[1..] {
            if self.has(name) {
                items.push(self.script_item(name, *kind, *necessity));
            }
        }
        let standard = |name: &str| STANDARD.iter().any(|(n, ..)| *n == name);
        let mut named: Vec<&str> = Vec::new();
        for mention in &self.mentions {
            let name = mention.name.as_str();
            if !standard(name) && !named.contains(&name) {
                named.push(name);
            }
        }
        let (present, missing): (Vec<&str>, Vec<&str>) =
            named.into_iter().partition(|name| self.has(name));
        for name in present {
            items.push(self.script_item(name, CheckKind::Script, Necessity::Supplementary));
        }
        items.extend(self.tsc_item());
        for name in missing {
            items.push(self.missing_item(name));
        }
        items
    }

    fn test_item(&self) -> PlanItem {
        let why = match &self.package {
            Package::Absent => "没有 package.json：未发现测试入口".to_owned(),
            Package::Problem(reason) => format!("package.json {reason}"),
            Package::Parsed { .. } if self.has("test") => {
                return self.script_item("test", CheckKind::Test, Necessity::Required);
            }
            Package::Parsed { .. } => "package.json 没有 test 脚本：未发现测试".to_owned(),
        };
        PlanItem {
            key: "script:test".into(),
            kind: CheckKind::Test,
            command: None,
            necessity: Necessity::Required,
            reason: format!("{why}，行为条件保持未验证"),
            sources: self.mentions_of("test"),
            adjustment: None,
        }
    }

    fn script_item(&self, name: &str, kind: CheckKind, default: Necessity) -> PlanItem {
        let instructed = self
            .mentions
            .iter()
            .find(|m| m.name == name && m.instruction);
        let (necessity, why) = match (instructed, default) {
            (Some(m), _) => (
                Necessity::Required,
                format!("项目说明（{}:{}）要求运行", m.path, m.line),
            ),
            (None, Necessity::Required) => {
                (default, format!("package.json 的 {name} 脚本：默认必需"))
            }
            (None, _) => (default, format!("package.json 的 {name} 脚本：补充检查")),
        };
        let (command, reason) = match &self.manager {
            Ok(pm) => (
                Some(pm.run(name)),
                pm.note
                    .as_ref()
                    .map_or(why.clone(), |note| format!("{why}；{note}")),
            ),
            Err(unsure) => (None, format!("{why}；{unsure}：不执行，保持未验证")),
        };
        let mut sources = vec![self.script_source(name)];
        sources.extend(self.mentions_of(name));
        PlanItem {
            key: format!("script:{name}"),
            kind,
            command,
            necessity,
            reason,
            sources,
            adjustment: None,
        }
    }

    /// 有 tsconfig、没有 typecheck 脚本、build 也不运行 tsc 时的补充类型检查。
    fn tsc_item(&self) -> Option<PlanItem> {
        let version = self.tsconfig.clone()?;
        let scripts = self.scripts()?;
        let build_runs_tsc = scripts
            .get("build")
            .and_then(Value::as_str)
            .is_some_and(|b| b.contains("tsc"));
        if scripts.contains_key("typecheck") || build_runs_tsc {
            return None;
        }
        let why = "有 tsconfig.json，没有 typecheck 脚本，build 也不运行 tsc：补充类型检查";
        let (command, reason) = match &self.manager {
            Ok(pm) => (Some(pm.tsc()), why.to_owned()),
            Err(unsure) => (None, format!("{why}；{unsure}：不执行")),
        };
        Some(PlanItem {
            key: "tsc".into(),
            kind: CheckKind::TypeCheck,
            command,
            necessity: Necessity::Supplementary,
            reason,
            sources: vec![PlanSource {
                label: TSCONFIG.into(),
                path: Some(TSCONFIG.into()),
                line: None,
                version: Some(version),
                excerpt: String::new(),
            }],
            adjustment: None,
        })
    }

    /// 提到了但 package.json 没有的检查脚本：来源分歧，排除。
    fn missing_item(&self, name: &str) -> PlanItem {
        let first = self
            .mentions
            .iter()
            .find(|m| m.name == name)
            .expect("提到过");
        PlanItem {
            key: format!("mentioned:{name}"),
            kind: CheckKind::Script,
            command: None,
            necessity: Necessity::Excluded,
            reason: format!(
                "{}:{} 提到 {}，但 package.json 没有 {name} 脚本：不执行，来源分歧待核对",
                first.path, first.line, first.command
            ),
            sources: self.mentions_of(name),
            adjustment: None,
        }
    }

    fn mentions_of(&self, name: &str) -> Vec<PlanSource> {
        self.mentions
            .iter()
            .filter(|m| m.name == name)
            .map(Mention::source)
            .collect()
    }

    fn script_source(&self, name: &str) -> PlanSource {
        let (Package::Parsed { text, version, .. }, Some(scripts)) =
            (&self.package, self.scripts())
        else {
            unreachable!("只为存在的脚本形成条目");
        };
        let quoted = format!("\"{name}\"");
        let from = text
            .lines()
            .position(|l| l.contains("\"scripts\""))
            .unwrap_or(0);
        let line = text
            .lines()
            .enumerate()
            .skip(from)
            .find(|(_, l)| l.contains(&quoted))
            .map(|(i, _)| i as u32 + 1);
        let command = scripts
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default();
        PlanSource {
            label: format!("{SCRIPT_SOURCE}{name}"),
            path: Some(PACKAGE_JSON.into()),
            line,
            version: Some(version.clone()),
            excerpt: format!("{quoted}: {command}"),
        }
    }
}

fn package(root: &Path, redactor: &Redactor) -> Package {
    match read_package_json(root) {
        PackageJsonRead::Absent => Package::Absent,
        PackageJsonRead::Problem { reason, .. } => Package::Problem(reason),
        PackageJsonRead::Parsed {
            bytes,
            version,
            object,
        } => Package::Parsed {
            text: redactor.redact(&String::from_utf8_lossy(&bytes)),
            version,
            object: redacted(object, redactor),
        },
    }
}

/// 清单中的键与字符串值换成脱敏后的文本：来源摘录、命令与交给模型的摘要都只取自它（父规格 47 责任 8）。
fn redacted(object: Map<String, Value>, redactor: &Redactor) -> Map<String, Value> {
    let value = |v: Value| match v {
        Value::String(text) => Value::String(redactor.redact(&text)),
        Value::Object(inner) => Value::Object(redacted(inner, redactor)),
        other => other,
    };
    object
        .into_iter()
        .map(|(key, v)| (redactor.redact(&key), value(v)))
        .collect()
}

/// 形成命令的包管理器（与项目识别、交给模型的项目事实共用 `identification` 单一判定来源）。
fn pm(root: &Path, package: &Package) -> Result<Pm, String> {
    let object = match package {
        Package::Parsed { object, .. } => Some(object),
        _ => None,
    };
    let entries = scan_lockfiles(root);
    let locks = present_lockfiles(&entries);
    match manager(object, &locks) {
        Manager::Declared { name, .. } | Manager::Locked { name, .. } => Ok(Pm {
            name: name.to_owned(),
            note: None,
        }),
        Manager::Unidentified => Ok(Pm {
            name: "npm".into(),
            note: Some("包管理器未识别（没有 packageManager 字段或锁文件），按 npm".into()),
        }),
        Manager::Several { files } => {
            Err(format!("包管理器不确定（锁文件：{}）", files.join("、")))
        }
    }
}

/// `path` 中逐行提到的检查脚本。
fn mentions(
    root: &Path,
    path: &'static str,
    instruction: bool,
    redactor: &Redactor,
) -> Vec<Mention> {
    let Found::Bytes(bytes, version) = read_in(root, path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        for capture in MENTION.captures_iter(line) {
            let name = capture[2].trim_end_matches(['.', ':']);
            if !CHECK_WORDS.iter().any(|w| name.contains(w)) {
                continue;
            }
            found.push(Mention {
                path,
                line: index as u32 + 1,
                version: version.clone(),
                excerpt: excerpt(line, redactor),
                name: name.to_owned(),
                command: redactor.redact(&capture[0]),
                instruction,
            });
        }
    }
    found
}

// —— 交给模型的摘要 ——

/// 交给模型的计划摘要：每个条目的必需性、种类与要运行的确切命令；排除的条目不给命令。
pub fn brief(items: &[PlanItem]) -> String {
    let mut lines = vec![BRIEF_HEADER.to_owned()];
    for item in items {
        let kind = kind_word(item.kind);
        lines.push(match (item.necessity, &item.command) {
            (Necessity::Excluded, _) => format!("- excluded · {kind} ({}): not run", item.key),
            (necessity, Some(command)) => {
                format!("- {} · {kind}: `{command}`", necessity_word(necessity))
            }
            (necessity, None) => format!(
                "- {} · {kind}: no command ({})",
                necessity_word(necessity),
                item.reason
            ),
        });
    }
    lines.join("\n")
}

fn kind_word(kind: CheckKind) -> &'static str {
    match kind {
        CheckKind::Requirement => "requirement",
        CheckKind::Test => "test",
        CheckKind::TypeCheck => "typecheck",
        CheckKind::Build => "build",
        CheckKind::Lint => "lint",
        CheckKind::Script => "script",
    }
}

fn necessity_word(necessity: Necessity) -> &'static str {
    match necessity {
        Necessity::Required => "required",
        Necessity::Supplementary => "supplementary",
        Necessity::Excluded => "excluded",
    }
}

// —— 调整 ——

/// 按用户请求调整一项，得到版本 `version` 的条目；不能调整时为原因。需求条目只能由新的输入改变。
pub fn adjust(
    items: &[PlanItem],
    version: u32,
    request: &AdjustPlan,
) -> Result<Vec<PlanItem>, String> {
    let reason = request.reason.trim();
    if reason.is_empty() {
        return Err("调整需要理由".into());
    }
    if request
        .command
        .as_deref()
        .is_some_and(|command| command.trim().is_empty())
    {
        return Err("改用的命令不能为空".into());
    }
    let command = request.command.clone();
    let mut adjusted = items.to_vec();
    let item = adjusted
        .iter_mut()
        .find(|i| i.key == request.item_key)
        .ok_or_else(|| format!("计划中没有这一项：{}", request.item_key))?;
    if item.kind == CheckKind::Requirement
        && (request.necessity != Necessity::Required || command.is_some())
    {
        return Err("需求条目只能由新的输入改变，不能降级或指定命令".into());
    }
    let kept = item.adjustment.as_ref().and_then(|a| a.command.clone());
    let command = command.or(kept);
    item.necessity = request.necessity;
    if let Some(command) = &command {
        item.command = Some(command.clone());
    }
    item.adjustment = Some(PlanAdjustment {
        version,
        necessity: request.necessity,
        command,
        reason: reason.to_owned(),
    });
    Ok(adjusted)
}

// —— 选择 ——

/// 各条目这次是否选入及理由。需求条目总是选入；排除或没有命令的条目不选入；只改动文档、没有改动时不选入命令
/// 检查；改动范围未确定时全部选入。
pub fn select(items: &[PlanItem], impact: &Impact) -> Vec<ItemSelection> {
    let changed = changed_reason(impact);
    items
        .iter()
        .map(|item| {
            let (selected, reason) = match (item.kind, item.necessity, &item.command) {
                (CheckKind::Requirement, ..) => (
                    true,
                    "需求符合度每次都要核对（需求审阅或用户验收）".to_owned(),
                ),
                (_, Necessity::Excluded, _) => (false, format!("已排除：{}", item.reason)),
                (.., None) => (false, format!("没有可执行的命令：{}", item.reason)),
                _ => changed.clone(),
            };
            ItemSelection {
                item_key: item.key.clone(),
                selected,
                reason,
            }
        })
        .collect()
}

fn changed_reason(impact: &Impact) -> (bool, String) {
    let paths = match impact {
        Impact::Unknown(why) => return (true, format!("改动范围未确定（{why}），按全部检查选入")),
        Impact::Changed(paths) => paths,
    };
    if paths.is_empty() {
        return (false, "最近一个 Run 没有改动".into());
    }
    let shown = paths.iter().take(5).cloned().collect::<Vec<_>>().join("、");
    let more = if paths.len() > 5 {
        format!(" 等 {} 项", paths.len())
    } else {
        String::new()
    };
    if paths.iter().all(|p| is_document(p)) {
        return (false, format!("只改动了文档（{shown}{more}）"));
    }
    (true, format!("改动涉及 {shown}{more}"))
}

pub(super) fn is_document(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| DOCUMENTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// 命令与未排除条目的命令身份（[`command_identity`]）相同时，那个条目。
pub fn matching<'a>(items: &'a [PlanItem], command: &str) -> Option<&'a PlanItem> {
    let identity = command_identity(command);
    items.iter().find(|item| {
        item.necessity != Necessity::Excluded
            && item.command.as_deref().map(command_identity).as_ref() == Some(&identity)
    })
}

/// 比较命令用的身份（票 67「只归一空白」、票 68「归一空白比较」）：去掉首尾空白，引号外、未转义的空格／制表符
/// 连续段合并为一个空格，含换行的连续段合并为一个换行（换行在 shell 中分隔命令）。引号内与反斜杠转义的字符
/// 照原样保留：它们会改变 shell 的实际参数。从第一个这里不解析的结构（[`verbatim_from`]）起，其余部分逐字保留，
/// 只去掉末尾未转义的空白。
pub(super) fn command_identity(command: &str) -> String {
    let mut identity = String::with_capacity(command.len());
    let (mut quote, mut escaped) = (None, false);
    let mut gap = None;
    for (at, c) in command.char_indices() {
        if !escaped && quote.is_none() && is_blank(c) {
            gap = Some(separator(gap, c));
            continue;
        }
        if let Some(joined) = gap.take().filter(|_| !identity.is_empty()) {
            identity.push(joined);
        }
        if !escaped && verbatim_from(quote, &command[at..]) {
            identity.push_str(without_trailing_blanks(&command[at..]));
            break;
        }
        identity.push(c);
        (quote, escaped) = quote_state_after(quote, escaped, c);
    }
    identity
}

/// 空白连续段读到 `c` 之后合并成的分隔符：段中有换行时是换行（shell 的命令分隔），否则是一个空格。
fn separator(gap: Option<char>, c: char) -> char {
    if c == '\n' || gap == Some('\n') {
        '\n'
    } else {
        ' '
    }
}

/// `rest` 以这个简单引号状态机不解析、其中空白对 bash 有意义的结构开头：命令替换（`$(`、反引号）、参数展开
/// （`${`），以及引号外的 `$'…'`、heredoc／herestring（`<<`）和 `#`（保守起见，任何引号外的 `#` 都算，不只是
/// 词首的注释）。
fn verbatim_from(quote: Option<char>, rest: &str) -> bool {
    let starts: &[&str] = match quote {
        None => &["$(", "`", "${", "$'", "<<", "#"],
        Some('"') => &["$(", "`", "${"],
        _ => &[],
    };
    starts.iter().any(|start| rest.starts_with(start))
}

/// bash 分隔词的空白：空格、制表符与换行。`\r`、NBSP、U+3000 等其他空白字符在 bash 中是参数内容。
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

/// 去掉末尾的 bash 空白（[`is_blank`]），但不去掉紧跟在反斜杠之后的那个（它是被转义的参数内容）。
fn without_trailing_blanks(text: &str) -> &str {
    let mut end = text.len();
    while let Some(c) = text[..end].chars().next_back().filter(|c| is_blank(*c)) {
        if text[..end - c.len_utf8()].ends_with('\\') {
            break;
        }
        end -= c.len_utf8();
    }
    &text[..end]
}

/// 读过 `c` 之后的引号与转义状态：单引号内没有转义，双引号内与引号外反斜杠转义下一个字符。
fn quote_state_after(quote: Option<char>, escaped: bool, c: char) -> (Option<char>, bool) {
    match (quote, c) {
        _ if escaped => (quote, false),
        (Some('\''), '\'') | (Some('"'), '"') => (None, false),
        (Some('\''), _) => (quote, false),
        (_, '\\') => (quote, true),
        (None, '"' | '\'') => (Some(c), false),
        _ => (quote, false),
    }
}
