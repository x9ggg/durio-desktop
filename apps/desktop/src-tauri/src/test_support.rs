//! 测试支撑：以独立进程运行假上游（`scripts/fake-upstream/serve.mjs`），只用合成凭证。

use std::path::{Path, PathBuf};
use std::process::Stdio;

use durio_platform::Platform;
use tokio::io::{AsyncBufReadExt, BufReader};

pub(crate) mod editor_bridge;
mod exit_task_probe;
pub(crate) mod git;
pub(crate) mod git_environment;
pub(crate) use exit_task_probe::{ExitTaskProbe, ExitTaskState};

pub const SYNTHETIC_UPSTREAM_KEY: &str = "sk-synthetic-upstream-key-for-durio-tests";
/// 轮换后的合成凭证（票 70）：假上游同样接受它。
pub const SYNTHETIC_ROTATED_KEY: &str = "sk-synthetic-rotated-key-for-durio-tests";

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// 父测试进程交给子测试进程的、已构建好的监督器路径（[`child_test`]）。
const BUILT_SUPERVISOR: &str = "DURIO_TEST_SUPERVISOR";

/// 开发拓扑下的执行监督器 debug 构建；每个测试进程只构建一次（`cargo test -p durio-desktop` 不会顺带构建它）。
/// 构建到与测试二进制相同的目标目录（`cargo llvm-cov` 用的是另一个目标目录）。子测试进程沿用父进程构建好的
/// 监督器、不再构建：即使无需重编，`cargo build` 也会删除并重新复制这个文件，父进程里同时启动监督器的用例会读到
/// 缺失、不完整或尚未经系统首次检查的文件（握手超时），命令因监督器不可用而不执行。
pub fn supervisor_program() -> PathBuf {
    if let Some(built) = std::env::var_os(BUILT_SUPERVISOR) {
        return PathBuf::from(built);
    }
    static BUILT: std::sync::Once = std::sync::Once::new();
    // 测试二进制在 <target>/<profile>/deps/ 下；监督器在 <target>/<profile>/。
    let exe = std::env::current_exe().expect("测试可执行文件路径可读");
    let profile_dir = exe
        .parent()
        .and_then(Path::parent)
        .expect("测试二进制在 <target>/<profile>/deps/ 下");
    let program = profile_dir.join("durio-supervisor");
    BUILT.call_once(|| {
        let target_dir = profile_dir
            .parent()
            .expect("<target>/<profile>/ 有上级目录");
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let status = std::process::Command::new(cargo)
            .args(["build", "-q", "-p", "durio-supervisor", "--target-dir"])
            .arg(target_dir)
            .current_dir(repo_root())
            .status()
            .expect("cargo 可运行");
        assert!(status.success(), "durio-supervisor 构建失败");
    });
    program
}

/// 在 `dir` 下写一个先进入一层 Seatbelt 边界再启动真实监督器的程序：Seatbelt 不能嵌套，经它启动的
/// 监督器里每条命令都进不了自己的边界。
pub fn nested_supervisor(dir: &Path) -> PathBuf {
    let wrapper = dir.join("nested-supervisor");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexec /usr/bin/sandbox-exec -p '(version 1)(allow default)' '{}'\n",
            supervisor_program().display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(
        &wrapper,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    wrapper
}

pub fn pinned_node() -> PathBuf {
    durio_platform::current().node_executable(&repo_root().join("apps/desktop/sidecars"))
}

/// 界面的 Run 行（`apps/desktop/src/runView.ts` 的 `runRow`）对宿主给出的这份 Run 显示什么：以钉住的 Node 运行界面
/// 代码，返回「标签 · 说明」。用于核对宿主视图与界面显示一致（票 59）。
pub fn node_run_row(run: &durio_protocol::app::RunSummary) -> String {
    let view = repo_root().join("apps/desktop/src/runView.ts");
    let script = format!(
        "const {{ runRow }} = await import({view:?}); const run = JSON.parse(process.argv[1]); \
         const row = runRow(run, undefined, false); console.log(`${{row.label}} · ${{row.note}}`);",
        view = view.display().to_string()
    );
    let output = std::process::Command::new(pinned_node())
        .args(["--input-type=module", "-e", &script])
        .arg(serde_json::to_string(run).unwrap())
        .output()
        .expect("钉住的 Node 可运行");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// 测试用 TLS 材料：一次生成的测试 CA 及其签发的 `localhost`／`127.0.0.1` 服务端证书（PEM）。
/// 只有测试构建的中继客户端额外信任这个 CA（[`crate::relay`]）。
pub struct TestTls {
    pub ca_pem: String,
    pub server_cert_pem: String,
    pub server_key_pem: String,
}

pub fn test_tls() -> &'static TestTls {
    static TLS: std::sync::OnceLock<TestTls> = std::sync::OnceLock::new();
    TLS.get_or_init(|| {
        use rcgen::{
            BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
        };
        let ca_key = KeyPair::generate().unwrap();
        let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca.distinguished_name
            .push(rcgen::DnType::CommonName, "durio test CA");
        let ca_cert = ca.self_signed(&ca_key).unwrap();
        let issuer = Issuer::new(ca, ca_key);
        let server_key = KeyPair::generate().unwrap();
        let mut server =
            CertificateParams::new(vec!["localhost".to_owned(), "127.0.0.1".to_owned()]).unwrap();
        server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let server_cert = server.signed_by(&server_key, &issuer).unwrap();
        TestTls {
            ca_pem: ca_cert.pem(),
            server_cert_pem: server_cert.pem(),
            server_key_pem: server_key.serialize_pem(),
        }
    })
}

pub struct FakeUpstream {
    _child: tokio::process::Child,
    pub port: u16,
    /// 同一假上游的 https 监听（共用处理与捕获状态），证书由 [`test_tls`] 的 CA 签发。
    pub tls_port: u16,
}

impl FakeUpstream {
    pub fn pid(&self) -> u32 {
        self._child
            .id()
            .expect("owned fake upstream is still running")
    }

    /// 新所有权夹具正常结束自己实际持有的 Child，不按 PID 搜索或补发进程组信号。
    pub async fn shutdown(&mut self) -> std::io::Result<()> {
        if self._child.try_wait()?.is_none() {
            self._child.kill().await?;
        }
        Ok(())
    }

    pub async fn start() -> Self {
        let mut child = tokio::process::Command::new(pinned_node())
            .arg(repo_root().join("scripts/fake-upstream/serve.mjs"))
            .env_clear()
            .env(
                "DURIO_FAKE_UPSTREAM_KEY",
                format!("{SYNTHETIC_UPSTREAM_KEY},{SYNTHETIC_ROTATED_KEY}"),
            )
            .env("DURIO_FAKE_UPSTREAM_TLS_CERT", &test_tls().server_cert_pem)
            .env("DURIO_FAKE_UPSTREAM_TLS_KEY", &test_tls().server_key_pem)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("pinned node; run `pnpm sidecars:fetch`");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .await
            .unwrap();
        let ready: serde_json::Value =
            serde_json::from_str(&line).expect("fake upstream ready line");
        Self {
            _child: child,
            port: ready["port"].as_u64().unwrap() as u16,
            tls_port: ready["tlsPort"].as_u64().unwrap() as u16,
        }
    }

    /// 仅供有限夹具观察正常 Drop 后的退出；不把 PID 交给额外清理入口。
    pub fn owned_pid(&self) -> Option<u32> {
        self._child.id()
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    pub fn https_base_url(&self) -> String {
        format!("https://localhost:{}/v1", self.tls_port)
    }

    /// 假上游实际收到的请求（含完整正文与头）。
    pub async fn captured(&self) -> Vec<serde_json::Value> {
        reqwest::get(format!("http://127.0.0.1:{}/__fake/requests", self.port))
            .await
            .unwrap()
            .bytes()
            .await
            .map(|b| serde_json::from_slice(&b).unwrap())
            .unwrap()
    }

    /// 放行此刻停住的响应流（`held` 场景，票 58），返回放行了几个。
    pub async fn release(&self) -> u64 {
        let reply = reqwest::Client::new()
            .post(format!("http://127.0.0.1:{}/__fake/release", self.port))
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let reply: serde_json::Value = serde_json::from_slice(&reply).unwrap();
        reply["released"].as_u64().unwrap()
    }
}

/// 目录下全部文件内容（递归）。
pub fn all_file_bytes(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(all_file_bytes(&path));
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path, bytes));
        }
    }
    out
}

/// 在 `root` 下写一个文件（先建好上级目录）。
pub fn put_file(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

pub fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// ④ 凭证库接缝的测试替身：内存里的命名凭证，可预置读取失败与写入失败；记下每次读取。
#[derive(Default)]
pub struct FakeCredentials {
    items: std::sync::Mutex<
        std::collections::HashMap<
            (String, String),
            Result<String, durio_platform::CredentialFailure>,
        >,
    >,
    write_failure: std::sync::Mutex<Option<durio_platform::CredentialFailure>>,
    reads: std::sync::Mutex<Vec<(String, String)>>,
}

impl FakeCredentials {
    /// 预置一项：读取时返回 `value`（秘密或失败原因）。
    pub fn set(
        &self,
        service: &str,
        account: &str,
        value: Result<&str, durio_platform::CredentialFailure>,
    ) {
        self.items.lock().unwrap().insert(
            (service.to_owned(), account.to_owned()),
            value.map(str::to_owned),
        );
    }

    /// 之后的写入都以 `failure` 失败。
    pub fn fail_writes(&self, failure: durio_platform::CredentialFailure) {
        *self.write_failure.lock().unwrap() = Some(failure);
    }

    /// 此刻存着的秘密。
    pub fn stored(&self, service: &str, account: &str) -> Option<String> {
        self.items
            .lock()
            .unwrap()
            .get(&(service.to_owned(), account.to_owned()))
            .and_then(|v| v.clone().ok())
    }

    /// 已经发生的读取（service、账户名）。
    pub fn reads(&self) -> Vec<(String, String)> {
        self.reads.lock().unwrap().clone()
    }
}

impl durio_platform::CredentialStore for FakeCredentials {
    fn read(
        &self,
        service: &str,
        account: &str,
    ) -> Result<String, durio_platform::CredentialFailure> {
        self.reads
            .lock()
            .unwrap()
            .push((service.to_owned(), account.to_owned()));
        self.items
            .lock()
            .unwrap()
            .get(&(service.to_owned(), account.to_owned()))
            .cloned()
            .unwrap_or(Err(durio_platform::CredentialFailure::Missing))
    }

    fn write(
        &self,
        service: &str,
        account: &str,
        secret: &str,
    ) -> Result<(), durio_platform::CredentialFailure> {
        if let Some(failure) = *self.write_failure.lock().unwrap() {
            return Err(failure);
        }
        self.set(service, account, Ok(secret));
        Ok(())
    }
}

/// 以子进程运行本测试二进制里的 `#[ignore]` 用例 `test` 的命令；子进程沿用本进程构建好的监督器。
pub fn child_test(test: &str) -> std::process::Command {
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--ignored", "--nocapture"])
        .env(BUILT_SUPERVISOR, supervisor_program());
    command
}

/// 以子进程运行本测试二进制里的 `#[ignore]` 用例 `test`。它经 [`report_and_die`] 写下要观察的 pid
/// 后以 SIGKILL 结束自己（模拟宿主崩溃，或 mutator 超时强杀测试进程）。
pub struct KilledChild {
    pub pids: Vec<u32>,
    pub leftovers: Vec<PathBuf>,
}

impl KilledChild {
    pub fn run(test: &str) -> Self {
        let base = tempfile::tempdir().unwrap();
        let report = base.path().join("report");
        let stderr = base.path().join("stderr");
        let status = child_test(test)
            .env("DURIO_TEST_BASE", &report)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&stderr).unwrap())
            .status()
            .unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            status.signal(),
            Some(libc::SIGKILL),
            "{test} should end by SIGKILL: {status:?}\n{}",
            std::fs::read_to_string(&stderr).unwrap_or_default()
        );
        let written = std::fs::read_to_string(&report).unwrap();
        let (pids, leftovers): (Vec<&str>, Vec<&str>) = written
            .lines()
            .partition(|line| line.parse::<u32>().is_ok());
        Self {
            pids: pids.iter().map(|p| p.parse().unwrap()).collect(),
            leftovers: leftovers.iter().map(PathBuf::from).collect(),
        }
    }

    /// 在 `limit` 内仍存活的 pid；返回前结束它们，不让失败的检查自己留下孤儿。
    pub fn survivors_after(&self, limit: std::time::Duration) -> Vec<u32> {
        let survivors: Vec<u32> = self
            .pids
            .iter()
            .copied()
            .filter(|&pid| !gone_within(pid, limit))
            .collect();
        for &pid in &survivors {
            let pid = pid as libc::pid_t;
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
                libc::kill(pid, libc::SIGKILL);
            }
        }
        survivors
    }
}

impl Drop for KilledChild {
    fn drop(&mut self) {
        for dir in &self.leftovers {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// [`KilledChild`] 的子进程一侧：写下要观察的 pid 与留给父进程清理的目录，然后以 SIGKILL 结束本进程，
/// 不运行任何析构或退出处理。
pub fn report_and_die(pids: &[u32], leftovers: &[&Path]) -> ! {
    let lines: Vec<String> = pids
        .iter()
        .map(u32::to_string)
        .chain(leftovers.iter().map(|p| p.display().to_string()))
        .collect();
    std::fs::write(std::env::var("DURIO_TEST_BASE").unwrap(), lines.join("\n")).unwrap();
    unsafe {
        libc::kill(libc::getpid(), libc::SIGKILL);
    }
    loop {
        std::thread::park();
    }
}

/// `pid` 是否在 `limit` 内结束（不发信号地探测）。尚未被回收的僵尸也算结束：测试进程自己拉起的子进程
/// 被杀后，要等 tokio 的孤儿回收才消失。
pub fn gone_within(pid: u32, limit: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + limit;
    loop {
        let state = std::process::Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        if !state.status.success() || state.stdout.starts_with(b"Z") {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// 假进程在数据区里登记 pid 的目录。
const FAKE_REGISTRY: &str = "test-fakes";

/// 测试用常驻 Node 脚本（假 Gateway 及其子进程）的开头：把自己的 pid 登记到 `area_root` 下，并在失去宿主后
/// 自行退出——父进程变了（测试进程消失，被 launchd 收养），或经返回的 `fakeGuard(socket)` 登记的控制连接
/// 关闭（`close` 跟在 `end`／`error` 之后，也包括自己关闭）。退出前再留宿主收束一个进程组最多需要的时间，
/// 测试宿主自己收束它们的路径（SIGTERM 宽限、SIGKILL 收尾）因此不受影响。
pub fn fake_guard_js(area_root: &Path) -> String {
    let registry = area_root.join(FAKE_REGISTRY);
    let grace = (crate::gateway::TERMINATE_GRACE + crate::gateway::KILL_WAIT).as_millis() + 1000;
    format!(
        "const fakeGuard = (() => {{
           const fs = require('node:fs');
           fs.mkdirSync({registry:?}, {{ recursive: true }});
           fs.writeFileSync(require('node:path').join({registry:?}, String(process.pid)), '');
           let leaving = false;
           const leave = () => {{
             if (!leaving) {{ leaving = true; setTimeout(() => process.exit(70), {grace}).unref(); }}
           }};
           const parent = process.ppid;
           setInterval(() => {{ if (process.ppid !== parent) leave(); }}, 200).unref();
           return (socket) => socket.on('close', leave);
         }})();"
    )
}

/// 夹具丢弃（含 panic 展开）时调用：结束 [`fake_guard_js`] 在 `area_root` 下登记、仍在运行的假进程及其进程组。
/// 只认命令行里带着登记目录的进程：已退出的假进程的 pid 可能已被别的进程复用。
pub fn kill_fakes(area_root: &Path) {
    let registry = area_root.join(FAKE_REGISTRY);
    for entry in std::fs::read_dir(&registry).into_iter().flatten().flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<libc::pid_t>().ok())
        else {
            continue;
        };
        let args = std::process::Command::new("/bin/ps")
            .args(["-ww", "-o", "args=", "-p", &pid.to_string()])
            .output();
        if args.is_ok_and(|out| contains(&out.stdout, &registry.display().to_string())) {
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
                libc::kill(pid, libc::SIGKILL);
            }
        }
    }
}

/// 在 `root` 下合成 Homebrew 布局的 node 与 npm（只是打印标记的脚本），经与界面相同的发现、确认登记。
pub async fn registered_toolchain(
    root: &std::path::Path,
    area: &crate::data_area::AppDataArea,
    exec_area: &std::path::Path,
    store: &std::sync::Arc<std::sync::Mutex<crate::store::CoreStore>>,
) -> std::sync::Arc<crate::toolchain::Toolchain> {
    registered_toolchain_with_clt(root, area, exec_area, store, root.join("CommandLineTools")).await
}

pub async fn registered_toolchain_with_clt(
    root: &std::path::Path,
    area: &crate::data_area::AppDataArea,
    exec_area: &std::path::Path,
    store: &std::sync::Arc<std::sync::Mutex<crate::store::CoreStore>>,
    command_line_tools: PathBuf,
) -> std::sync::Arc<crate::toolchain::Toolchain> {
    let root = root.canonicalize().unwrap();
    let brew = root.join("brew");
    for (real, link, name) in [
        ("Cellar/node/26.1.0/bin/node", "bin/node", "NODE"),
        ("lib/node_modules/npm/bin/npm-cli.js", "bin/npm", "NPM"),
    ] {
        let file = brew.join(real);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, format!("#!/bin/sh\necho SYNTHETIC_{name} \"$@\"\n")).unwrap();
        std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        std::fs::create_dir_all(brew.join("bin")).unwrap();
        std::os::unix::fs::symlink(&file, brew.join(link)).unwrap();
    }
    use crate::toolchain::{Locations, LoginShell, Toolchain};
    let toolchain = Toolchain::new(
        store.clone(),
        Locations {
            home: root.join("home"),
            homebrew: brew,
            command_line_tools,
            bundled_node: root.join("bundled/bin/node"),
            control: vec![area.root().to_path_buf()],
            temp_roots: vec![],
            exec_home: exec_area.join("home"),
            login_shell: LoginShell {
                program: Err("no login shell in tests".into()),
                timeout: std::time::Duration::from_secs(1),
            },
        },
    );
    let found = toolchain.discover().await;
    let registered = toolchain.register(&found.candidates);
    assert!(
        matches!(
            registered,
            durio_protocol::app::RegisterToolchain::Registered { .. }
        ),
        "{registered:?}"
    );
    std::sync::Arc::new(toolchain)
}

// ---- 开发服务器（票 65） ----

/// 合成的开发服务器：在 `$1:$2` 监听，对每个连接读一行请求、在 stdout 记一行 `request` 并回一个 HTTP 应答；
/// Workspace 里出现 `stop-serving` 后，下一个连接应答完即正常退出。只用系统自带的 perl，不联网、不装依赖。
/// 真实单 Node 测试进程：就绪握手、可选 TERM-ignore、12 秒硬截止和到期失败标记、文件正常释放。
pub const BOUNDED_CHILD_SCRIPT: &str = r#"
        const fs = require('node:fs');
        if (process.argv[1] === 'ignore') process.on('SIGTERM', () => {});
        setTimeout(() => { fs.writeFileSync('expired', 'deadline'); process.exit(91); }, 12000);
        setInterval(() => { if (fs.existsSync('release')) process.exit(0); }, 5);
        fs.writeFileSync('ready', String(process.pid));
        if (process.send) { process.send('ready'); process.disconnect(); }
    "#;

pub const SERVE_PL: &str = r#"use IO::Socket::INET;
my $s = IO::Socket::INET->new(LocalAddr => $ARGV[0], LocalPort => $ARGV[1], Listen => 5, ReuseAddr => 1)
    or die "listen: $!\n";
print "listening on $ARGV[0]:$ARGV[1]\n";
STDOUT->flush;
while (my $c = $s->accept) {
    my $request = <$c>;
    print "request\n";
    STDOUT->flush;
    print $c "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nok";
    close $c;
    exit 0 if -e "stop-serving";
}
"#;

/// 此刻未被占用、且在同一测试进程内不会重复分配的 loopback 端口。
///
/// 优先从非临时端口区间（`20000..=32000`，避开 macOS `49152..=65535` 与 Linux `32768..=60999`
/// 的系统临时端口范围）按进程内全局分配表挑选并实际探测 IPv4/IPv6 loopback 可绑定，避免并行
/// `cargo test` 期间因 bind-then-drop 导致多个测试或 `bind(":0")` 套接字抢到同一端口。
pub fn free_port() -> u16 {
    use std::collections::HashSet;
    use std::io::ErrorKind;
    use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
    use std::sync::{Mutex, OnceLock};

    const RANGE_START: u16 = 20_000;
    const RANGE_END: u16 = 32_000;
    const RANGE_LEN: usize = (RANGE_END - RANGE_START) as usize + 1;

    struct PortPool {
        next: usize,
        allocated: HashSet<u16>,
    }

    fn port_bindable(port: u16) -> bool {
        if TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_err() {
            return false;
        }
        match TcpListener::bind((Ipv6Addr::LOCALHOST, port)) {
            Ok(_) => true,
            Err(error) if error.kind() == ErrorKind::AddrInUse => false,
            Err(_) => true,
        }
    }

    static POOL: OnceLock<Mutex<PortPool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let seed = (std::process::id() as usize).wrapping_mul(997) % RANGE_LEN;
        Mutex::new(PortPool {
            next: seed,
            allocated: HashSet::new(),
        })
    });
    let mut guard = pool.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..RANGE_LEN {
        let candidate = RANGE_START + guard.next as u16;
        guard.next = (guard.next + 1) % RANGE_LEN;
        if guard.allocated.contains(&candidate) {
            continue;
        }
        if port_bindable(candidate) {
            guard.allocated.insert(candidate);
            return candidate;
        }
    }
    for _ in 0..1024 {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        if guard.allocated.insert(port) {
            return port;
        }
    }
    panic!("无法在回环地址上分配未占用的测试端口");
}

/// 连上 `port` 并读回应答（无关服务仍在原样服务）。
pub fn answer_from(port: u16) -> String {
    use std::io::Read;
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let mut text = String::new();
    let _ = stream.read_to_string(&mut text);
    text
}

/// 仍未记下结局的终端实例：按记录的组长收回组与会话里的进程（测试失败时不留孤儿）。
pub fn kill_unended_terminals(store: &crate::store::CoreStore) {
    let platform = durio_platform::current();
    for leader in store.unended_terminal_leaders_for_test() {
        let _ = platform.signal_process_group(leader, durio_platform::GroupSignal::Kill);
        for pid in platform.session_members(leader).unwrap_or_default() {
            let _ = platform.signal_process(pid, durio_platform::GroupSignal::Kill);
        }
    }
}

/// 数据区里除锁文件与退出标记外每个文件的内容摘要。
pub fn file_digests(data: &Path) -> std::collections::BTreeMap<String, String> {
    let mut digests = std::collections::BTreeMap::new();
    for entry in walk(data) {
        let name = entry.strip_prefix(data).unwrap().display().to_string();
        if !["durio.lock", "exit.marker"].contains(&name.as_str()) {
            digests.insert(name, sha256(&entry));
        }
    }
    digests
}

pub fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}

pub fn sha256(path: &Path) -> String {
    format!(
        "{:x}",
        <sha2::Sha256 as sha2::Digest>::digest(std::fs::read(path).unwrap())
    )
}

/// 在 `backups/` 写一份 v`version`、保存于 Unix 秒 `saved` 的迁移前快照（命名同 `save_snapshot`），返回文件名。
pub fn snapshot_saved_at(backups: &Path, version: u32, saved: u64) -> String {
    std::fs::create_dir_all(backups).unwrap();
    let id = uuid::Uuid::new_v7(uuid::Timestamp::from_unix(uuid::NoContext, saved, 0));
    let name = format!("core-v{version}-{id}.db");
    let conn = rusqlite::Connection::open(backups.join(&name)).unwrap();
    conn.execute_batch("CREATE TABLE t(x)").unwrap();
    conn.pragma_update(None, "user_version", version).unwrap();
    name
}

#[cfg(test)]
mod tests {
    use super::free_port;
    use std::collections::HashSet;

    #[test]
    fn free_port_returns_unique_non_ephemeral_ports_across_parallel_threads() {
        let handles: Vec<_> = (0..16)
            .map(|_| std::thread::spawn(|| (0..32).map(|_| free_port()).collect::<Vec<_>>()))
            .collect();
        let mut seen = HashSet::new();
        for handle in handles {
            for port in handle.join().unwrap() {
                assert!(
                    seen.insert(port),
                    "parallel free_port() returned duplicate port {port}"
                );
                assert!(
                    port < 49152,
                    "free_port() returned macOS ephemeral port {port}, which can collide with bind(:0)"
                );
            }
        }
        assert_eq!(seen.len(), 16 * 32);
    }
}
