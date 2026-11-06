//! 评审草案：只用于两类普通无Tool Turn测量；未编译，不能直接套用到其余46点。
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use durio_platform::{Platform, ProcessIdentity};
use futures_util::FutureExt;

use super::Fx;

pub(super) struct Lease {
    root: PathBuf,
    pub(super) home: PathBuf,
    pub(super) gateway_preload: PathBuf,
    pub(super) upstream_preload: PathBuf,
}

impl Lease {
    pub(super) fn new(data: &Path) -> Self {
        let root = data.join("measurement-only");
        let home = root.join("account-home");
        std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
        let lease = Self {
            gateway_preload: root.join("gateway.cjs"),
            upstream_preload: root.join("upstream.cjs"),
            root,
            home,
        };
        for role in ["gateway", "upstream"] {
            let mut script = include_str!("measurement-node.cjs").to_owned();
            for (token, suffix) in [
                ("@@RELEASE@@", "release"), ("@@IDENTITY@@", "identity.json"),
                ("@@EXIT_PROOF@@", "exit.json"), ("@@EXPIRED@@", "expired"),
            ] {
                let value = serde_json::to_string(&lease.path(role, suffix)).unwrap();
                script = script.replace(token, &value);
            }
            let target = if role == "gateway" { &lease.gateway_preload } else { &lease.upstream_preload };
            std::fs::write(target, script).unwrap();
        }
        lease
    }

    fn path(&self, role: &str, suffix: &str) -> PathBuf {
        self.root.join(format!("{role}-{suffix}"))
    }

    pub(super) fn wrap_gateway(&self, mut launch: crate::gateway::GatewayLaunch) -> crate::gateway::GatewayLaunch {
        launch.args.splice(0..0, ["--require".into(), self.gateway_preload.clone().into_os_string()]);
        // 本scope不测崩溃重启；释放后不启动另一代进程。
        launch.restart = None;
        launch
    }

    pub(super) fn release_gateway(&self) {
        let _ = std::fs::write(self.path("gateway", "release"), "normal fixture release");
    }

    fn pin(&self, role: &str, expected: Option<u32>) -> Result<ProcessIdentity, String> {
        let bytes = std::fs::read(self.path(role, "identity.json")).map_err(|e| e.to_string())?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let pid = value["pid"].as_u64().and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0)
            .ok_or("positive fixture PID missing")?;
        if Some(pid) != expected { return Err(format!("{role}: launched handle and preload PID differ")); }
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        if value["cwd"].as_str() != cwd.to_str() { return Err(format!("{role}: inherited cwd differs")); }
        durio_platform::current().running_process(pid).map_err(|e| e.to_string())?
            .map(|p| p.identity).ok_or_else(|| format!("{role}: exited before identity pin"))
    }

    fn normal_exit(&self, role: &str) -> Result<(), String> {
        if self.path(role, "expired").exists() { return Err(format!("{role}: finite fixture expired")); }
        let bytes = std::fs::read(self.path(role, "exit.json")).map_err(|e| e.to_string())?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if value["code"] != 0 || value["reason"] == "expired" {
            return Err(format!("{role}: normal exit0 not proven: {value}"));
        }
        Ok(())
    }
}

async fn gone(identity: ProcessIdentity) -> Result<(), String> {
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        match durio_platform::current().running_process(identity.pid).map_err(|e| e.to_string())? {
            None => return Ok(()),
            Some(now) if now.identity != identity => return Err("fixture PID identity changed".into()),
            Some(_) => {}
        }
        if tokio::time::Instant::now() >= until { return Err("fixture did not exit after cooperative release".into()); }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn empty_collections(fx: &Fx) -> Result<(), String> {
    for run in fx.manager.runs()? {
        let detail = fx.manager.run_detail(&run.id)?.ok_or("run disappeared")?;
        if !detail.tool_calls.is_empty() { return Err("no-tools scope created a ToolCall".into()); }
    }
    let store = fx.store.lock().map_err(|_| "store lock poisoned")?;
    if !store.terminals(&fx.workspace_id).map_err(|e| e.to_string())?.is_empty()
        || !store.unended_terminal_leaders_for_test().is_empty()
    { return Err("no-tools scope created a Terminal instance".into()); }
    Ok(())
}

async fn finish(fx: &mut Fx) -> Result<(), String> {
    let empty = empty_collections(fx);
    let gateway_pid = fx.gateway.as_ref().and_then(|gateway| {
        let status = gateway.status().borrow().status.clone();
        match status { super::GatewayStatus::Connected { pid, .. } => Some(pid), _ => None }
    });
    let gateway = fx.measurement.pin("gateway", gateway_pid);
    let upstream = fx.measurement.pin("upstream", fx.upstream.measurement_pid());
    println!("measurement_owned_children: gateway={gateway:?} upstream={upstream:?}");
    // 只使用本次创建的控制文件与Child stdin；不从枚举结果生成清理动作。
    fx.measurement.release_gateway();
    fx.upstream.release_measurement();
    let gateway_gone = match gateway { Ok(identity) => gone(identity).await, Err(e) => Err(e) };
    let upstream_gone = match upstream { Ok(identity) => gone(identity).await, Err(e) => Err(e) };
    let upstream_wait = fx.upstream.wait_measurement().await;
    if gateway_gone.is_ok() {
        // 此前已只读证明正PID不再运行，再join正常Gateway收尾；不得用shutdown发起强杀。
        if let Some(gateway) = fx.gateway.take() { gateway.shutdown().await; }
    } else if let Some(gateway) = fx.gateway.take() {
        // 安全失败时保留句柄，避免Sender析构触发产品收束；有限预加载器仍会自行退出。
        std::mem::forget(gateway);
    }
    empty?;
    gateway_gone?;
    upstream_gone?;
    upstream_wait?;
    fx.measurement.normal_exit("gateway")?;
    fx.measurement.normal_exit("upstream")?;
    println!("measurement_fixture_complete: no_tools=true no_terminals=true gateway_exit0=true upstream_exit0=true fixture_signal_calls=0");
    Ok(())
}

pub(super) async fn run<T>(body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>) -> T {
    let mut fx = super::fx().await;
    let observed = std::panic::AssertUnwindSafe(body(&fx)).catch_unwind().await;
    if let Err(error) = finish(&mut fx).await {
        panic!("measurement_fixture_invalid: {error}");
    }
    match observed { Ok(value) => value, Err(panic) => std::panic::resume_unwind(panic) }
}
