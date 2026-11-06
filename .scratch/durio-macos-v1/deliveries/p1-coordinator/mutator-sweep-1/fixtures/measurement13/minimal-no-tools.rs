//! measurement-only：真实入口取得事实，正常shutdown并核对安全范围后才交还断言。
use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use durio_platform::Platform;
use futures_util::FutureExt;

use super::Fx;

fn registered_fakes(area: &Path) -> Result<Vec<(u32, bool)>, String> {
    let entries = match std::fs::read_dir(area.join("test-fakes")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error.to_string()),
    };
    let mut observed = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let pid = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok())
            .filter(|pid| *pid > 0).ok_or("registry contains a nonpositive or invalid PID")?;
        // 只读证据：登记PID绝不传给任何清理／信号入口；若仍活着则gate失败。
        let live = durio_platform::current().running_process(pid).map_err(|e| e.to_string())?.is_some();
        observed.push((pid, live));
    }
    observed.sort_unstable();
    Ok(observed)
}

fn empty_tools_and_terminals(fx: &Fx) -> Result<(), String> {
    for run in fx.manager.runs()? {
        let detail = fx.manager.run_detail(&run.id)?.ok_or("run disappeared")?;
        if !detail.tool_calls.is_empty() { return Err("ordinary Turn unexpectedly created a ToolCall".into()); }
    }
    let store = fx.store.lock().map_err(|_| "store lock poisoned")?;
    if !store.terminals(&fx.workspace_id).map_err(|e| e.to_string())?.is_empty()
        || !store.unended_terminal_leaders_for_test().is_empty()
    { return Err("ordinary Turn unexpectedly created a Terminal".into()); }
    Ok(())
}

pub(super) async fn run<T>(body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>) -> T {
    let mut fx = super::fx().await;
    let registered_before = registered_fakes(&fx.data);
    let observed = std::panic::AssertUnwindSafe(body(&fx)).catch_unwind().await;
    // 与既有Fx::shutdown相同的正常产品路径；暂保留数据目录以便在shutdown后回读事实。
    fx.stop_gateway().await;
    let empty = empty_tools_and_terminals(&fx);
    let registered_after = registered_fakes(&fx.data);
    // Gateway已shutdown；FakeUpstream仍使用实际Child所有权的原有正常drop语义。
    fx.shutdown().await;
    let proof = (|| -> Result<(), String> {
        empty?;
        let before = registered_before?;
        let after = registered_after?;
        if after.iter().any(|(_, live)| *live) { return Err(format!("live registered fake after shutdown: {after:?}")); }
        println!("measurement_fixture_complete: no_tools=true no_terminals=true registered_before={before:?} registered_after={after:?} extra_pid_cleanup=false");
        Ok(())
    })();
    if let Err(error) = proof { panic!("measurement_fixture_invalid: {error}"); }
    match observed { Ok(value) => value, Err(panic) => std::panic::resume_unwind(panic) }
}
