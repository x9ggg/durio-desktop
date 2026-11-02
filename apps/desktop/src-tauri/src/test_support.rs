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

pub fn pinned_node() -> PathBuf {
    durio_platform::current().node_executable(&repo_root().join("apps/desktop/sidecars"))
}

pub struct FakeUpstream {
    _child: tokio::process::Child,
    pub port: u16,
}

impl FakeUpstream {
    pub async fn start() -> Self {
        let mut child = tokio::process::Command::new(pinned_node())
            .arg(repo_root().join("scripts/fake-upstream/serve.mjs"))
            .env_clear()
            .env("DURIO_FAKE_UPSTREAM_KEY", SYNTHETIC_UPSTREAM_KEY)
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
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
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
