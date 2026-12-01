//! 系统 `git clone` 的边界校验（票 159）：URL、协议、内嵌凭据、`file://` 禁区、目标文件夹名与固定 `-c` 参数构造。
//!
//! 所有外部输入在进入宿主边界时解析一次，失败即拒绝（`CODING_STANDARDS.md`）。

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use durio_protocol::app::NotOpenedReason;
use durio_protocol::clone::CloneRefusal;

use crate::workspace::ProtectedDirs;

const MAX_SYMLINK_HOPS: usize = 40;
const MAX_GITDIR_POINTER_BYTES: u64 = 8 * 1024;

/// 全部临时 `-c` 护栏选项，必须严格位于 `clone` 子命令之前，绝不持久化写入目标 `.git/config`。
pub(crate) const GIT_CLONE_GUARDRAIL_CONFIGS: &[&str] = &[
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "init.templateDir=",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "protocol.http.allow=always",
    "protocol.ssh.allow=always",
    "protocol.file.allow=always",
    "protocol.ext.allow=never",
    "http.followRedirects=initial",
    "filter.lfs.process=",
    "filter.lfs.smudge=",
    "filter.lfs.clean=",
    "core.sshCommand=/usr/bin/ssh -o BatchMode=yes",
    "gc.auto=0",
    "maintenance.auto=false",
];

/// 经宿主边界校验通过的仓库地址。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ValidatedUrl {
    pub raw: String,
}

/// 构造固定参数顺序的 `git -c ... clone --progress --no-recurse-submodules -- <url> <staging_dir>` 参数数组。
pub(crate) fn build_git_clone_args(url: &str, staging_dir: &Path) -> Vec<OsString> {
    let mut args = Vec::with_capacity(GIT_CLONE_GUARDRAIL_CONFIGS.len() * 2 + 5);
    for kv in GIT_CLONE_GUARDRAIL_CONFIGS {
        args.push(OsString::from("-c"));
        args.push(OsString::from(*kv));
    }
    args.push(OsString::from("clone"));
    args.push(OsString::from("--progress"));
    args.push(OsString::from("--no-recurse-submodules"));
    args.push(OsString::from("--"));
    args.push(OsString::from(url));
    args.push(staging_dir.as_os_str().to_os_string());
    args
}

/// 严格校验克隆源 URL：
/// - 拒绝空串、`-` 开头、空白／控制字符与裸本地文件系统路径；
/// - 拒绝 HTTP／HTTPS 内嵌 `user:pass@` 或 `token@`，拒绝 SSH／SCP 内嵌口令；
/// - 允许 `https://`、`http://`、`ssh://`、SCP `git@<host>:<path>` 与 `file://`；
/// - `file://` 校验空或 `localhost` host、URL 解码真实路径并拒绝 `ProtectedDirs` 禁区。
pub(crate) fn validate_clone_url(
    raw: &str,
    protected: &ProtectedDirs,
) -> Result<ValidatedUrl, CloneRefusal> {
    if raw.is_empty() {
        return Err(CloneRefusal::InvalidUrl {
            detail: "请输入仓库地址".into(),
        });
    }
    if raw.starts_with('-') {
        return Err(CloneRefusal::InvalidUrl {
            detail: "仓库地址不能以 `-` 开头".into(),
        });
    }
    if raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(CloneRefusal::InvalidUrl {
            detail: "仓库地址不能包含空白或控制字符".into(),
        });
    }

    if let Some((scheme, rest)) = raw.split_once("://") {
        let lower = scheme.to_ascii_lowercase();
        return match lower.as_str() {
            "https" | "http" => validate_http_url(raw, rest),
            "ssh" => validate_ssh_url(raw, rest),
            "file" => validate_file_url(raw, rest, protected),
            _ => Err(CloneRefusal::DisallowedProtocol {
                detail: format!(
                    "不支持的仓库协议 `{scheme}://`；仅允许 https://、http://、ssh://、SCP（git@host:path）与 file://"
                ),
            }),
        };
    }

    if raw.contains("::") {
        return Err(CloneRefusal::DisallowedProtocol {
            detail: "不允许使用 Git 远程 helper 语法（`::`）".into(),
        });
    }

    // 裸本地路径（/foo、./foo、../foo、~/foo 等）一律拒绝。
    if raw.starts_with('/') || raw.starts_with('.') || raw.starts_with('~') {
        return Err(CloneRefusal::InvalidUrl {
            detail:
                "不支持裸本地路径，请使用 file://、https://、http://、ssh:// 或 git@host:path 地址"
                    .into(),
        });
    }

    validate_scp_url(raw)
}

fn validate_http_url(raw: &str, rest: &str) -> Result<ValidatedUrl, CloneRefusal> {
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.contains('@') {
        return Err(CloneRefusal::EmbeddedCredentials {
            detail:
                "HTTP/HTTPS 仓库地址不得内嵌用户名、密码或 token，请由系统 Git 凭证助手提供认证"
                    .into(),
        });
    }
    validate_host_port(authority)?;
    let tail = &rest[authority_end..];
    let Some(path_part) = tail.strip_prefix('/') else {
        return Err(CloneRefusal::InvalidUrl {
            detail: "HTTP/HTTPS 仓库地址缺少仓库路径".into(),
        });
    };
    let path_without_qf = path_part.split(['?', '#']).next().unwrap_or("");
    if path_without_qf.is_empty() {
        return Err(CloneRefusal::InvalidUrl {
            detail: "HTTP/HTTPS 仓库地址缺少仓库路径".into(),
        });
    }
    Ok(ValidatedUrl {
        raw: raw.to_owned(),
    })
}

fn validate_ssh_url(raw: &str, rest: &str) -> Result<ValidatedUrl, CloneRefusal> {
    let Some((authority, path)) = rest.split_once('/') else {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SSH 仓库地址缺少仓库路径".into(),
        });
    };
    if path.is_empty() || authority.contains(['?', '#']) {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SSH 仓库地址格式无效".into(),
        });
    }
    let host_port = if let Some((userinfo, hp)) = authority.split_once('@') {
        if hp.contains('@') {
            return Err(CloneRefusal::InvalidUrl {
                detail: "SSH 仓库地址包含多个 `@`".into(),
            });
        }
        if userinfo.contains(':') {
            return Err(CloneRefusal::EmbeddedCredentials {
                detail: "SSH 仓库地址不得内嵌口令，请改用本机 SSH 密钥或 ssh-agent".into(),
            });
        }
        validate_ssh_user(userinfo)?;
        hp
    } else {
        authority
    };
    validate_host_port(host_port)?;
    Ok(ValidatedUrl {
        raw: raw.to_owned(),
    })
}

fn validate_scp_url(raw: &str) -> Result<ValidatedUrl, CloneRefusal> {
    let first_slash = raw.find('/').unwrap_or(raw.len());
    let prefix = &raw[..first_slash];
    let Some((userinfo, after_at)) = raw.split_once('@') else {
        // 既无 `://` 又无 `@`，若带 `scheme:path` 形式（如 `ext:...` / `file:/...`）拒作协议或非法地址。
        if let Some((prefix_scheme, _)) = prefix.split_once(':')
            && !prefix_scheme.is_empty()
            && prefix_scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return Err(CloneRefusal::DisallowedProtocol {
                detail: format!(
                    "不支持的仓库协议 `{prefix_scheme}:`；仅允许 https://、http://、ssh://、SCP（git@host:path）与 file://"
                ),
            });
        }
        return Err(CloneRefusal::InvalidUrl {
            detail:
                "仓库地址格式无效，请使用 https://、http://、ssh://、git@host:path 或 file:// 地址"
                    .into(),
        });
    };
    if !prefix.contains('@') {
        return Err(CloneRefusal::InvalidUrl {
            detail:
                "不支持裸本地路径，请使用 https://、http://、ssh://、git@host:path 或 file:// 地址"
                    .into(),
        });
    }
    if userinfo.contains(':') {
        return Err(CloneRefusal::EmbeddedCredentials {
            detail: "SCP 风格 SSH 地址不得内嵌口令，请改用本机 SSH 密钥或 ssh-agent".into(),
        });
    }
    validate_ssh_user(userinfo)?;
    let Some((host, path)) = after_at.split_once(':') else {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SCP 风格 SSH 地址缺少 `:仓库路径`".into(),
        });
    };
    if host.contains('@') || host.contains('/') || host.contains('\\') {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SCP 风格 SSH 地址主机名无效".into(),
        });
    }
    validate_hostname(host)?;
    if path.is_empty() || path.starts_with(':') || path.starts_with('-') {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SCP 风格 SSH 地址的仓库路径无效".into(),
        });
    }
    Ok(ValidatedUrl {
        raw: raw.to_owned(),
    })
}

fn validate_file_url(
    raw: &str,
    rest: &str,
    protected: &ProtectedDirs,
) -> Result<ValidatedUrl, CloneRefusal> {
    if rest.contains(['?', '#']) {
        return Err(CloneRefusal::InvalidUrl {
            detail: "`file://` 仓库地址不允许包含查询串或片段".into(),
        });
    }
    let (host, raw_path) = if rest.starts_with('/') {
        ("", rest)
    } else if let Some(slash) = rest.find('/') {
        (&rest[..slash], &rest[slash..])
    } else {
        return Err(CloneRefusal::InvalidUrl {
            detail: "`file://` 仓库地址必须是绝对路径".into(),
        });
    };
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        return Err(CloneRefusal::InvalidUrl {
            detail: format!(
                "`file://` 仓库地址仅允许本机路径（空主机或 localhost），拒绝主机 `{host}`"
            ),
        });
    }
    let decoded = percent_decode_utf8(raw_path)?;
    if !decoded.starts_with('/') || decoded.chars().any(|c| c.is_control()) {
        return Err(CloneRefusal::InvalidUrl {
            detail: "`file://` 解码后的路径无效".into(),
        });
    }

    // 校验原始路径以及 Git `enter_repo()` 可能隐式探测的全部候选仓库路径（`<p>`、`<p>/.git`、`<p>.git`、`<p>.git/.git`），
    // 并解析其中的符号链接、`gitdir:` 指针文件与 `commondir` 指向，杜绝通过 `link/..`、`.git` 补全或指针文件绕过禁区。
    let trimmed = {
        let s = decoded.trim_end_matches('/');
        if s.is_empty() { "/" } else { s }
    };
    let candidate = PathBuf::from(trimmed);
    let mut probe_paths = vec![PathBuf::from(&decoded)];
    if decoded != trimmed {
        probe_paths.push(candidate.clone());
    }
    probe_paths.push(candidate.join(".git"));
    if trimmed != "/" && !trimmed.ends_with(".git") {
        let dot_git = PathBuf::from(format!("{trimmed}.git"));
        probe_paths.push(dot_git.join(".git"));
        probe_paths.push(dot_git);
    }

    for probe in &probe_paths {
        check_file_probe_against_protected(probe, protected)?;
    }

    Ok(ValidatedUrl {
        raw: raw.to_owned(),
    })
}

fn check_file_probe_against_protected(
    probe: &Path,
    protected: &ProtectedDirs,
) -> Result<(), CloneRefusal> {
    let resolved = try_resolve_for_protected_check(probe)?;
    reject_if_protected(&resolved, protected)?;
    let lexical = lexically_normalize(probe);
    reject_if_protected(&lexical, protected)?;

    // 若候选路径是 `.git` 指针文件（`gitdir: <target>`），同样解析并核查其目标路径与 `commondir`。
    if let Some(gitdir_target) = read_gitdir_pointer(&resolved) {
        let resolved_gitdir = try_resolve_for_protected_check(&gitdir_target)?;
        reject_if_protected(&resolved_gitdir, protected)?;
        reject_if_protected(&lexically_normalize(&gitdir_target), protected)?;
        if let Some(common_target) = read_commondir_pointer(&resolved_gitdir) {
            let resolved_common = try_resolve_for_protected_check(&common_target)?;
            reject_if_protected(&resolved_common, protected)?;
            reject_if_protected(&lexically_normalize(&common_target), protected)?;
        }
    } else if resolved.is_dir()
        && let Some(common_target) = read_commondir_pointer(&resolved)
    {
        let resolved_common = try_resolve_for_protected_check(&common_target)?;
        reject_if_protected(&resolved_common, protected)?;
        reject_if_protected(&lexically_normalize(&common_target), protected)?;
    }

    Ok(())
}

fn reject_if_protected(path: &Path, protected: &ProtectedDirs) -> Result<(), CloneRefusal> {
    if let Some(reason) = protected.refusal(path) {
        return Err(CloneRefusal::ProtectedSourcePath {
            detail: format!(
                "`file://` 源路径命中受保护目录（{}）：{}",
                protected_reason_label(&reason),
                path.display()
            ),
        });
    }
    Ok(())
}

fn read_small_text_file(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_GITDIR_POINTER_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn read_gitdir_pointer(path: &Path) -> Option<PathBuf> {
    let content = read_small_text_file(path)?;
    let first_line = content.lines().next()?.trim();
    let rest = first_line.strip_prefix("gitdir:")?.trim();
    if rest.is_empty() {
        return None;
    }
    let target = PathBuf::from(rest);
    if target.is_absolute() {
        Some(target)
    } else {
        Some(path.parent()?.join(target))
    }
}

fn read_commondir_pointer(gitdir: &Path) -> Option<PathBuf> {
    let commondir_file = gitdir.join("commondir");
    let content = read_small_text_file(&commondir_file)?;
    let first_line = content.lines().next()?.trim();
    if first_line.is_empty() {
        return None;
    }
    let target = PathBuf::from(first_line);
    if target.is_absolute() {
        Some(target)
    } else {
        Some(gitdir.join(target))
    }
}

/// 校验目标文件夹名：单一安全路径分量（拒绝空串、`.`、`..`、`/`、`\`、控制字符与过长名称）。
pub(crate) fn validate_folder_name(name: &str) -> Result<String, CloneRefusal> {
    if name.is_empty() || name.trim().is_empty() {
        return Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名不能为空".into(),
        });
    }
    if name == "." || name == ".." {
        return Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名不能为 `.` 或 `..`".into(),
        });
    }
    if name.contains(['/', '\\', '\0']) {
        return Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名只能是单级目录名，不能包含路径分隔符或空字符".into(),
        });
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名不能包含控制字符".into(),
        });
    }
    if name.len() > 255 {
        return Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名过长（不能超过 255 字节）".into(),
        });
    }
    let mut comps = Path::new(name).components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(c)), None) if c == name => Ok(name.to_owned()),
        _ => Err(CloneRefusal::InvalidFolderName {
            detail: "目标文件夹名不是合法的单一路径分量".into(),
        }),
    }
}

fn validate_ssh_user(user: &str) -> Result<(), CloneRefusal> {
    if user.is_empty() || user.starts_with('-') {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SSH 用户名无效".into(),
        });
    }
    if !user
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(CloneRefusal::InvalidUrl {
            detail: "SSH 用户名包含非法字符".into(),
        });
    }
    Ok(())
}

fn validate_host_port(authority: &str) -> Result<(), CloneRefusal> {
    if authority.is_empty() {
        return Err(CloneRefusal::InvalidUrl {
            detail: "仓库地址缺少主机名".into(),
        });
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6, tail)) = rest.split_once(']') else {
            return Err(CloneRefusal::InvalidUrl {
                detail: "仓库地址中的 IPv6 主机格式无效".into(),
            });
        };
        if ipv6.is_empty()
            || !ipv6
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.'))
        {
            return Err(CloneRefusal::InvalidUrl {
                detail: "仓库地址中的 IPv6 主机包含非法字符".into(),
            });
        }
        if let Some(port_str) = tail.strip_prefix(':') {
            validate_port(port_str)?;
        } else if !tail.is_empty() {
            return Err(CloneRefusal::InvalidUrl {
                detail: "仓库地址主机端口格式无效".into(),
            });
        }
        return Ok(());
    }
    if let Some((host, port_str)) = authority.rsplit_once(':') {
        validate_hostname(host)?;
        validate_port(port_str)?;
    } else {
        validate_hostname(authority)?;
    }
    Ok(())
}

fn validate_hostname(host: &str) -> Result<(), CloneRefusal> {
    if host.is_empty() || host.starts_with('-') {
        return Err(CloneRefusal::InvalidUrl {
            detail: "仓库地址主机名无效（不能为空或以 `-` 开头）".into(),
        });
    }
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(CloneRefusal::InvalidUrl {
            detail: "仓库地址主机名包含非法字符".into(),
        });
    }
    Ok(())
}

fn validate_port(port: &str) -> Result<(), CloneRefusal> {
    match port.parse::<u16>() {
        Ok(p) if p > 0 => Ok(()),
        _ => Err(CloneRefusal::InvalidUrl {
            detail: format!("仓库地址端口无效：`{port}`"),
        }),
    }
}

fn percent_decode_utf8(input: &str) -> Result<String, CloneRefusal> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(CloneRefusal::InvalidUrl {
                    detail: "`file://` 路径包含不完整的百分号编码".into(),
                });
            }
            let hi = hex_nibble(bytes[i + 1]);
            let lo = hex_nibble(bytes[i + 2]);
            let (Some(hi), Some(lo)) = (hi, lo) else {
                return Err(CloneRefusal::InvalidUrl {
                    detail: "`file://` 路径包含非法的百分号编码".into(),
                });
            };
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return Err(CloneRefusal::InvalidUrl {
                    detail: "`file://` 路径不允许包含 NUL 字节".into(),
                });
            }
            out.push(decoded);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| CloneRefusal::InvalidUrl {
        detail: "`file://` 解码后的路径不是有效的 UTF-8".into(),
    })
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// 从左到右按 POSIX 语义解析真实路径（含悬空符号链接与 `symlink/..`）：
/// 每次遇到 `..` 之前先对已累积前缀做真实路径展开，绝不在符号链接解析前词法折叠 `..`。
fn try_resolve_for_protected_check(path: &Path) -> Result<PathBuf, CloneRefusal> {
    let mut current = PathBuf::new();
    let mut queue: VecDeque<OsString> = VecDeque::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => current = PathBuf::from("/"),
            Component::CurDir => {}
            Component::ParentDir => queue.push_back(OsString::from("..")),
            Component::Normal(part) => queue.push_back(part.to_os_string()),
            Component::Prefix(prefix) => current.push(prefix.as_os_str()),
        }
    }
    if current.as_os_str().is_empty() {
        current = PathBuf::from("/");
    }
    let mut hops = 0usize;
    while let Some(part) = queue.pop_front() {
        if part == ".." {
            if let Ok(real) = current.canonicalize() {
                current = real;
            }
            current.pop();
            if current.as_os_str().is_empty() {
                current = PathBuf::from("/");
            }
            continue;
        }
        let next = current.join(&part);
        match std::fs::symlink_metadata(&next) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if hops >= MAX_SYMLINK_HOPS {
                    return Err(CloneRefusal::InvalidUrl {
                        detail: "`file://` 源路径符号链接跳转次数超出上限".into(),
                    });
                }
                hops += 1;
                let target = std::fs::read_link(&next).map_err(|err| CloneRefusal::InvalidUrl {
                    detail: format!("无法解析 `file://` 源路径符号链接：{err}"),
                })?;
                let is_abs = target.is_absolute();
                let mut replacement = Vec::new();
                for comp in target.components() {
                    match comp {
                        Component::RootDir | Component::CurDir => {}
                        Component::ParentDir => replacement.push(OsString::from("..")),
                        Component::Normal(seg) => replacement.push(seg.to_os_string()),
                        Component::Prefix(prefix) => {
                            replacement.push(prefix.as_os_str().to_os_string())
                        }
                    }
                }
                if is_abs {
                    current = PathBuf::from("/");
                }
                for seg in replacement.into_iter().rev() {
                    queue.push_front(seg);
                }
            }
            Ok(_) => {
                current = next.canonicalize().unwrap_or(next);
            }
            Err(_) => {
                current = next;
            }
        }
    }
    Ok(current.canonicalize().unwrap_or(current))
}

fn lexically_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::RootDir => out.push(Path::new("/")),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        out
    }
}

pub(crate) fn protected_reason_label(reason: &NotOpenedReason) -> &'static str {
    match reason {
        NotOpenedReason::RootVolume => "根卷",
        NotOpenedReason::HomeDirectory => "用户主目录",
        NotOpenedReason::SystemDirectory => "系统目录",
        NotOpenedReason::ControlData => "应用数据区或系统凭证库",
        _ => "受保护路径",
    }
}
