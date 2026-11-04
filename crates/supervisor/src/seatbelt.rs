//! 把宿主下发的授权编译为一条命令的 Seatbelt profile（票 25 文件与网络边界、票 55）。
//!
//! - 文件 deny-default：系统路径与授权的工具链资源只读＋执行，授权的读写根读写，禁区最后拒绝（Seatbelt 以最后
//!   匹配的规则为准，所以禁区即使位于放行范围内也被拒绝）。用户主目录下除授予的路径外，连元数据也不可见。
//! - 硬链接只能在读写根之间建立：源在读写根之外（工具链、系统路径）或在禁区内都被拒绝
//!   （Seatbelt 对 link 的源同样按写入判定，读写规则即可，不另设 `file-link`）。
//! - 网络：放行 outbound，再拒绝 loopback（v4／v6）与全部 Unix socket，只留系统 DNS 解析所需的
//!   mDNSResponder socket。listen／bind 只在授权列出的端口上放行（开发服务器的本机监听例外，票 65）。
//! - 只能看见、通知同一边界内的进程；不授予打开伪终端。交互进程（票 64）只多两项：读写、ioctl 监督器为它开好的
//!   那一个伪终端从设备，以及列出 `/dev` 目录（ttyname 据此查设备名）；仍不能新开伪终端或读写其他设备。

use durio_protocol::supervisor::ExecutionGrant;

/// 唯一的启动方式：以 profile 文本启动命令。缺失或拒绝 profile 时命令不运行，没有不带边界的退路。
pub const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

/// 只读＋执行的系统路径。`/Library` 下的系统凭证库另行拒绝。
const SYSTEM_READ: [&str; 8] = [
    "/usr",
    "/bin",
    "/sbin",
    "/System",
    "/Library",
    "/private/etc",
    "/private/var/db/timezone",
    "/private/var/select",
];

/// 不论授权如何都拒绝的系统位置：系统凭证库。
const SYSTEM_DENIED: [&str; 1] = ["/Library/Keychains"];

/// 命令可以读写的设备。
const DEVICES: [&str; 6] = [
    "/dev/null",
    "/dev/zero",
    "/dev/random",
    "/dev/urandom",
    "/dev/tty",
    "/dev/fd",
];

/// 不论授权如何都需要的平台服务：用户与组信息（`getpwuid` 等）。凭证类服务（securityd 等）不在其中。
const BASE_MACH_SERVICES: [&str; 1] = ["com.apple.system.opendirectoryd.libinfo"];

/// 进程常读的只读内核参数；不含读取其他进程信息的 `kern.proc.*`。
const SYSCTL_PREFIXES: [&str; 4] = ["hw.", "kern.os", "machdep.cpu.", "vm."];
const SYSCTL_NAMES: [&str; 12] = [
    "kern.version",
    "kern.hostname",
    "kern.argmax",
    "kern.boottime",
    "kern.maxfilesperproc",
    "kern.maxproc",
    "kern.ngroups",
    "kern.usrstack64",
    "kern.secure_kernel",
    "kern.clockrate",
    "sysctl.proc_cputype",
    "sysctl.proc_native",
];

/// 系统 DNS 解析经过的 Unix socket（getaddrinfo 走 mDNSResponder）；其余 Unix socket 一律拒绝。
const DNS_SOCKET: &str = "/private/var/run/mDNSResponder";

/// 授权对应的 profile 文本；`terminal` 是监督器为这条命令开好的伪终端从设备（没有时为 None）。
pub fn profile(grant: &ExecutionGrant, terminal: Option<&str>) -> String {
    let rw = subpaths(&grant.read_write);
    let readable = SYSTEM_READ
        .iter()
        .copied()
        .chain(grant.read_only.iter().map(String::as_str));
    let mut visible: Vec<String> = grant
        .read_write
        .iter()
        .chain(&grant.read_only)
        .flat_map(|path| ancestors(path))
        .chain([grant.home.clone()])
        .collect();
    visible.sort();
    visible.dedup();
    let mach = BASE_MACH_SERVICES
        .iter()
        .copied()
        .chain(grant.mach_services.iter().map(String::as_str))
        .map(|name| format!("(global-name {})", quoted(name)))
        .collect::<Vec<_>>()
        .join(" ");
    let sysctl = SYSCTL_PREFIXES
        .iter()
        .map(|p| format!("(sysctl-name-prefix {})", quoted(p)))
        .chain(
            SYSCTL_NAMES
                .iter()
                .map(|n| format!("(sysctl-name {})", quoted(n))),
        )
        .collect::<Vec<_>>()
        .join(" ");
    let denied = subpaths(
        SYSTEM_DENIED
            .iter()
            .copied()
            .chain(grant.denied.iter().map(String::as_str)),
    );
    [
        "(version 1)".to_owned(),
        "(deny default)".to_owned(),
        "(allow process-exec* process-fork)".to_owned(),
        "(allow signal process-info* (target same-sandbox))".to_owned(),
        format!("(allow sysctl-read {sysctl})"),
        format!("(allow mach-lookup {mach})"),
        format!(
            "(allow file-read-metadata (require-not (subpath {})))",
            quoted(&grant.home)
        ),
        format!("(allow file-read-metadata {})", literals(&visible)),
        format!("(allow file-read* (literal \"/\") {})", subpaths(readable)),
        // 没有读写根时不能写出不带过滤器的 allow（那会放行一切）。
        if rw.is_empty() {
            String::new()
        } else {
            format!("(allow file-read* file-write* {rw})")
        },
        format!("(allow file-ioctl {rw} (literal \"/dev/null\") (literal \"/dev/tty\"))"),
        format!(
            "(allow file-read* file-write* {} (regex #\"^/dev/fd/[0-9]+$\"))",
            literals(&DEVICES)
        ),
        // 交互进程（票 64）：它自己的从设备可读写、ioctl；`/dev` 目录本身可列出——ttyname 按设备号在其中查名字
        // （`tty`、gpg／ssh 的终端提示依赖它），只是目录项，不放行其他设备的读写。
        terminal.map_or_else(String::new, |device| {
            format!(
                "(allow file-read* file-write* file-ioctl (literal {}))\n(allow file-read-data (literal \"/dev\"))",
                quoted(device)
            )
        }),
        "(allow network-outbound)".to_owned(),
        "(deny network-outbound (remote ip \"localhost:*\") (remote unix-socket))".to_owned(),
        format!(
            "(allow network-outbound (remote unix-socket (path-literal {})))",
            quoted(DNS_SOCKET)
        ),
        listen(&grant.listen),
        format!("(deny file-read* file-write* {denied})"),
    ]
    .join("\n")
}

/// 本机监听例外（票 65）：只在授予的端口上 bind 与接受入站连接；向 loopback 的出站仍被拒绝。Seatbelt 的地址
/// 只能写 `*` 或 `localhost`，而 `localhost` 并不排除通配地址（实测 `*:端口` 也放行），所以端口由 profile
/// 强制，实际监听地址由宿主核对。
fn listen(ports: &[u16]) -> String {
    ports
        .iter()
        .map(|port| {
            format!("(allow network-bind network-inbound (local tcp \"localhost:{port}\"))")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 路径的全部上级目录（不含自身）：解析授予路径时要能读到沿途目录的元数据。
fn ancestors(path: &str) -> Vec<String> {
    std::path::Path::new(path)
        .parent()
        .into_iter()
        .flat_map(std::path::Path::ancestors)
        .map(|p| p.display().to_string())
        .collect()
}

fn subpaths<S: AsRef<str>>(paths: impl IntoIterator<Item = S>) -> String {
    paths
        .into_iter()
        .map(|p| format!("(subpath {})", quoted(p.as_ref())))
        .collect::<Vec<_>>()
        .join(" ")
}

fn literals<S: AsRef<str>>(paths: &[S]) -> String {
    paths
        .iter()
        .map(|p| format!("(literal {})", quoted(p.as_ref())))
        .collect::<Vec<_>>()
        .join(" ")
}

/// SBPL 字符串字面量。
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 在 profile 内运行一段 bash，返回 (成功与否, 合并输出)。
    fn sandboxed(grant: &ExecutionGrant, script: &str) -> (bool, String) {
        let out = std::process::Command::new(SANDBOX_EXEC)
            .arg("-p")
            .arg(profile(grant, None))
            .args(["/bin/bash", "-c", &format!("exec 2>&1; {script}")])
            .env_clear()
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into(),
        )
    }

    fn grant(home: &std::path::Path, read_write: Vec<String>) -> ExecutionGrant {
        ExecutionGrant {
            read_write,
            read_only: vec![],
            home: home.display().to_string(),
            denied: vec![],
            mach_services: vec![],
            listen: vec![],
        }
    }

    #[test]
    fn only_a_terminal_profile_grants_its_own_device_and_the_dev_directory_listing() {
        let granted = grant(std::path::Path::new("/Users/synthetic"), vec![]);
        let with = profile(&granted, Some("/dev/ttys042"));
        let without = profile(&granted, None);

        assert!(
            with.contains(r#"(allow file-read* file-write* file-ioctl (literal "/dev/ttys042"))"#),
            "{with}"
        );
        assert!(
            with.contains(r#"(allow file-read-data (literal "/dev"))"#),
            "{with}"
        );
        assert!(!without.contains("/dev/ttys") && !without.contains(r#"(literal "/dev")"#));
        assert!(
            !with.contains(r#"(subpath "/dev")"#),
            "no other device is opened up"
        );
    }

    /// 此刻未被占用的 loopback 端口。
    fn free_port() -> u16 {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap().port()
    }

    /// 连上 `port` 并读回对方写出的全部内容（对方未监听时重试，最多约 5 秒）。
    fn served(port: u16) -> String {
        use std::io::Read;
        for _ in 0..100 {
            if let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", port)) {
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                    .unwrap();
                let mut answer = [0u8; 6];
                let read = stream.read_exact(&mut answer).map(|()| answer.to_vec());
                return String::from_utf8_lossy(&read.unwrap_or_default()).into_owned();
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        String::new()
    }

    #[test]
    fn a_listen_exception_lets_the_command_serve_its_granted_loopback_port_and_no_other() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (granted_port, other) = (free_port(), free_port());
        let answer = root.join("answer.txt");
        std::fs::write(&answer, "SERVED").unwrap();
        let mut granted = grant(&root.join("home"), vec![root.display().to_string()]);
        granted.listen = vec![granted_port];

        let (_, refused) = sandboxed(&granted, &format!("/usr/bin/nc -l 127.0.0.1 {other}"));
        // `exec`：nc 就是这个子进程，测试结束时按 pid 收回，不留下孤儿。
        let mut server = std::process::Command::new(SANDBOX_EXEC)
            .arg("-p")
            .arg(profile(&granted, None))
            .args([
                "/bin/bash",
                "-c",
                &format!(
                    "exec /usr/bin/nc -l 127.0.0.1 {granted_port} < {}",
                    answer.display()
                ),
            ])
            .env_clear()
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let answer = served(granted_port);
        server.kill().unwrap();
        server.wait().unwrap();

        assert_eq!(answer, "SERVED", "the granted port was not served");
        assert!(refused.contains("Operation not permitted"), "{refused}");
    }

    #[test]
    fn a_grant_without_writable_roots_can_write_nowhere() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let target = root.join("planted.txt");

        let (ok, output) = sandboxed(
            &grant(&root.join("home"), vec![]),
            &format!("echo x > {}", target.display()),
        );

        assert!(!ok, "the write went through: {output}");
        assert!(output.contains("Operation not permitted"), "{output}");
        assert!(!target.exists());
    }

    #[test]
    fn paths_with_quotes_and_backslashes_are_granted_as_written() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let odd = root.join("we\"ird\\ (dir)");
        std::fs::create_dir(&odd).unwrap();
        let sibling = root.join("we");
        std::fs::create_dir(&sibling).unwrap();

        let granted = grant(&root.join("home"), vec![odd.display().to_string()]);
        let script = format!(
            "echo ok > '{}/f.txt'; echo x > '{}/f.txt'",
            odd.display(),
            sibling.display()
        );
        let (_, output) = sandboxed(&granted, &script);

        assert_eq!(std::fs::read_to_string(odd.join("f.txt")).unwrap(), "ok\n");
        assert!(!sibling.join("f.txt").exists(), "{output}");
    }
}
