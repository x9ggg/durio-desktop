//! 测试支撑：以独立进程运行假上游（`scripts/fake-upstream/serve.mjs`），只用合成凭证。

use std::path::{Path, PathBuf};
use std::process::Stdio;

use durio_platform::Platform;
use tokio::io::{AsyncBufReadExt, BufReader};

pub const SYNTHETIC_UPSTREAM_KEY: &str = "sk-synthetic-upstream-key-for-durio-tests";

pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// 开发拓扑下的执行监督器 debug 构建；只构建一次（`cargo test -p durio-desktop` 不会顺带构建它）。
/// 构建到与测试二进制相同的目标目录（`cargo llvm-cov` 用的是另一个目标目录）。
pub fn supervisor_program() -> PathBuf {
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
    pub async fn start() -> Self {
        let mut child = tokio::process::Command::new(pinned_node())
            .arg(repo_root().join("scripts/fake-upstream/serve.mjs"))
            .env_clear()
            .env("DURIO_FAKE_UPSTREAM_KEY", SYNTHETIC_UPSTREAM_KEY)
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
