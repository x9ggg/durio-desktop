//! 文件工具的一步在边界内怎样执行（票 61；票 25「控制侧 Provider 的文件工具也在边界内执行」）。
//!
//! - 每一步都成为交给本 Run 执行监督器的一条命令：只调用固定的系统程序（`cat`、`ls`、`grep`、`find`、`base64` 等），
//!   路径与模式一律按单引号转义作为参数，不经 Provider 拼接命令；它与 shell 命令走同一个派发点、在同一份 Seatbelt
//!   授权内执行，越界与禁区由 OS 拒绝。
//! - Workspace 之外的路径作为声明的资源交给审批（读或写），与 bash 的 `access` 同一套核对；Workspace 之内不用声明。
//! - 写入的内容以 base64 放进命令（不经 Provider 的 shell），父目录随写入创建。edit 的写入先核对文件此刻的 SHA-256
//!   仍是该 ToolCall 读取时交给 Provider 的内容，否则不写（读取／编辑冲突）。
//! - grep／find 跳过 `.git` 与 `node_modules`，输出行数以 `limit` 为限；grep 没有匹配时退出码 1。

use std::path::{Path, PathBuf};

use durio_protocol::control::{AccessAction, FileOp, FileTool, RequestedAccess};

use crate::redact::Redactor;

/// 一次写入的内容上限：base64 之后仍在命令参数的长度上限（`ARG_MAX`）之内。
pub const WRITE_LIMIT: usize = 512 * 1024;

/// 写入前核对失败（文件在读取之后已改变）的退出码。
pub const CONFLICT_EXIT: i32 = 75;

/// 步骤记录里的动作（`tool_step.op`）。登记与读回记录都经它，动作名只在这里。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOp {
    Read,
    Write,
    List,
    Grep,
    Find,
    Abandon,
}

impl StepOp {
    const ALL: [Self; 6] = [
        Self::Read,
        Self::Write,
        Self::List,
        Self::Grep,
        Self::Find,
        Self::Abandon,
    ];

    pub fn of(op: &FileOp) -> Self {
        match op {
            FileOp::Read { .. } => Self::Read,
            FileOp::Write { .. } => Self::Write,
            FileOp::List { .. } => Self::List,
            FileOp::Grep { .. } => Self::Grep,
            FileOp::Find { .. } => Self::Find,
            FileOp::Abandon { .. } => Self::Abandon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::List => "list",
            Self::Grep => "grep",
            Self::Find => "find",
            Self::Abandon => "abandon",
        }
    }

    /// 记录里的动作名；不认得的名字为 None。
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|op| op.name() == name)
    }

    /// 这一步会不会写入 Workspace。
    pub fn writes(self) -> bool {
        self == Self::Write
    }
}

/// 这一步作用的路径（abandon 没有）。
pub fn path_of(op: &FileOp) -> Option<&str> {
    match op {
        FileOp::Read { path }
        | FileOp::Write { path, .. }
        | FileOp::List { path }
        | FileOp::Grep { path, .. }
        | FileOp::Find { path, .. } => Some(path),
        FileOp::Abandon { .. } => None,
    }
}

/// 记入 ToolCall 的命令：工具与它作用的位置（Workspace 内按相对路径，根目录为 `.`）。
pub fn describe(tool: FileTool, op: &FileOp, root: &Path) -> String {
    let at = |path: &str| shown(Path::new(path), root);
    match op {
        FileOp::Grep { pattern, path, .. } | FileOp::Find { pattern, path, .. } => {
            format!("{} {pattern} in {}", tool.name(), at(path))
        }
        FileOp::Abandon { .. } => tool.name().to_owned(),
        _ => format!(
            "{} {}",
            tool.name(),
            path_of(op).map(at).unwrap_or_default()
        ),
    }
}

fn shown(path: &Path, root: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) if rel.as_os_str().is_empty() => ".".into(),
        Ok(rel) => rel.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// 路径的真实位置：最近一个存在的上级按真实路径解析（已解析链接），其余部分照原样接上；读不到时为 None。
pub fn real_location(path: &Path) -> Option<PathBuf> {
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = existing.canonicalize() {
            return Some(rest.iter().rev().fold(real, |at, part| at.join(part)));
        }
        rest.push(existing.file_name()?);
        existing = existing.parent()?;
    }
}

/// 交出前登记的这一步的目标（`tool_step.target`）：实际落到的真实位置。说明不了时不登记（写入范围按整个根目录），
/// 不拿别的位置充数：路径上第一个解析不了的部分本身存在（悬空链接，写入会跟随它在别处建出文件）、真实位置读不到，
/// 或真实位置含宿主已知的秘密（记录只能存脱敏后的路径，与实际位置不符）。
pub fn recorded_target(path: &Path, redactor: &Redactor) -> Option<String> {
    let unresolved = path
        .ancestors()
        .take_while(|at| at.canonicalize().is_err())
        .last();
    if unresolved.is_some_and(|at| at.symlink_metadata().is_ok()) {
        return None;
    }
    let real = real_location(path)?.display().to_string();
    (redactor.redact(&real) == real).then_some(real)
}

/// 这一步需要声明的 Workspace 之外的资源：真实位置不在 Workspace 内时，声明最近一个存在的上级（写入新文件时是它所在
/// 的目录）；在 Workspace 内为空。真实位置无法核对时按原路径声明，由审批核对给出原因。
pub fn declared(op: &FileOp, root: &Path) -> Vec<RequestedAccess> {
    let Some(path) = path_of(op) else {
        return Vec::new();
    };
    let path = Path::new(path);
    if real_location(path).is_some_and(|real| real.starts_with(root)) {
        return Vec::new();
    }
    let action = match op {
        FileOp::Write { .. } => AccessAction::Write,
        _ => AccessAction::Read,
    };
    let mut existing = path;
    while !existing.exists() {
        match existing.parent() {
            Some(parent) => existing = parent,
            None => break,
        }
    }
    vec![RequestedAccess {
        path: existing.display().to_string(),
        action,
    }]
}

/// 写入一步的目标：真实位置，以及在 Workspace 内时相对根目录的路径。
pub fn written(op: &FileOp, root: &Path) -> Option<(String, Option<String>)> {
    let FileOp::Write { path, .. } = op else {
        return None;
    };
    let real = real_location(Path::new(path)).unwrap_or_else(|| PathBuf::from(path));
    let rel = real
        .strip_prefix(root)
        .ok()
        .map(|rel| rel.display().to_string());
    Some((real.display().to_string(), rel))
}

/// 交给执行监督器的命令（`/bin/bash -c`）。`expected` 是 edit 写入前文件应有的 SHA-256。abandon 没有命令、
/// 写入内容超过上限时为原因（这一步不执行）。
pub fn command(op: &FileOp, expected: Option<&str>) -> Result<String, String> {
    Ok(match op {
        FileOp::Read { path } => format!("exec /bin/cat -- {}", quoted(path)),
        FileOp::Write { path, content } => write_command(path, content, expected)?,
        FileOp::List { path } => format!(
            "d={}\n[ -e \"$d\" ] || {{ echo \"Path not found: $d\"; exit 66; }}\n\
             [ -d \"$d\" ] || {{ echo \"Not a directory: $d\"; exit 67; }}\nexec /bin/ls -1Ap -- \"$d\"",
            quoted(path)
        ),
        FileOp::Grep { .. } => grep_command(op),
        FileOp::Find {
            pattern,
            path,
            limit,
        } => find_command(pattern, path, *limit),
        FileOp::Abandon { detail } => {
            return Err(format!("Provider 没有写入就结束了这次调用：{detail}"));
        }
    })
}

fn write_command(path: &str, content: &str, expected: Option<&str>) -> Result<String, String> {
    if content.len() > WRITE_LIMIT {
        return Err(format!(
            "内容有 {} 字节，超过一次写入的上限 {WRITE_LIMIT} 字节，没有写入",
            content.len()
        ));
    }
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(content);
    let lines: Vec<&str> = encoded
        .as_bytes()
        .chunks(76)
        .map(|chunk| std::str::from_utf8(chunk).expect("base64 是 ASCII"))
        .collect();
    let check = match expected {
        None => String::new(),
        Some(sha) => format!(
            "a=$(/usr/bin/shasum -a 256 < \"$f\") || exit 74\n\
             if [ \"${{a%% *}}\" != {} ]; then echo \"durio: $f changed since it was read \
             (or what was read was not its exact content); not written\" >&2; exit {CONFLICT_EXIT}; fi\n",
            quoted(sha)
        ),
    };
    Ok(format!(
        "f={}\n{check}/bin/mkdir -p -- \"$(/usr/bin/dirname -- \"$f\")\" || exit 73\n\
         /usr/bin/base64 -D > \"$f\" <<'DURIO_CONTENT_END'\n{}\nDURIO_CONTENT_END",
        quoted(path),
        lines.join("\n")
    ))
}

/// 管道里第一个命令的退出码；`head` 提前关闭管道（达到上限）时的 SIGPIPE 不算失败。
const FIRST_STATUS: &str = "s=${PIPESTATUS[0]}; [ \"$s\" -eq 141 ] && s=0; exit $s";

fn grep_command(op: &FileOp) -> String {
    let FileOp::Grep {
        pattern,
        path,
        glob,
        ignore_case,
        literal,
        context,
        limit,
    } = op
    else {
        unreachable!("只为 grep 生成");
    };
    let mut flags = vec![
        "-rnI".to_owned(),
        if *literal { "-F" } else { "-E" }.to_owned(),
    ];
    if *ignore_case {
        flags.push("-i".into());
    }
    // `-C 0` 与不带上下文的输出相同（macOS 的 grep 不在不相邻的匹配之间加分隔行）。
    flags.push(format!("-C {context}"));
    if let Some(glob) = glob {
        // grep 的 --include 只比较文件名。
        let name = glob.rsplit('/').next().unwrap_or(glob);
        flags.push(format!("--include={}", quoted(name)));
    }
    format!(
        "/usr/bin/grep {} --exclude-dir=.git --exclude-dir=node_modules -e {} -- {} | /usr/bin/head -n {limit}; \
         {FIRST_STATUS}",
        flags.join(" "),
        quoted(pattern),
        quoted(path)
    )
}

fn find_command(pattern: &str, path: &str, limit: u32) -> String {
    let matching = if pattern.contains('/') {
        let glob = pattern.replace("**/", "").replace("**", "*");
        format!("-path {}", quoted(&format!("./{glob}")))
    } else {
        format!("-name {}", quoted(pattern))
    };
    format!(
        "cd -- {} || exit 66\n/usr/bin/find . \\( -name .git -o -name node_modules \\) -prune -o -type f {matching} \
         -print | /usr/bin/sed 's|^\\./||' | /usr/bin/head -n {limit}; {FIRST_STATUS}",
        quoted(path)
    )
}

/// 单引号转义：内容原样成为一个参数。
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests;
