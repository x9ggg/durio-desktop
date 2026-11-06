//! measurement-only：真实普通 Turn 的结果先冻结，完整 Fx shutdown 后核对范围，再交还断言。
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use durio_platform::Platform;
use durio_protocol::app::{AttemptState, RunStatus};
use futures_util::FutureExt;

use super::Fx;
use crate::store::CoreStore;

fn registered_fakes(area: &Path) -> Result<Vec<(u32, bool)>, String> {
    let entries = match std::fs::read_dir(area.join("test-fakes")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error.to_string()),
    };
    let mut observed = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let pid = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
            .filter(|pid| *pid > 0)
            .ok_or("registry contains a nonpositive or invalid PID")?;
        // 登记 PID 只读观察；绝不传给清理或信号入口。PID 复用最多使本 gate 保守失败。
        let live = durio_platform::current()
            .running_process(pid)
            .map_err(|error| error.to_string())?
            .is_some();
        observed.push((pid, live));
    }
    observed.sort_unstable();
    Ok(observed)
}

fn settled_without_tools(
    store: &Arc<Mutex<CoreStore>>,
    workspace_id: &str,
) -> Result<Vec<(String, String)>, String> {
    let store = store.lock().map_err(|_| "store lock poisoned")?;
    let mut settled = Vec::new();
    for run in store.runs().map_err(|error| error.to_string())? {
        if matches!(&run.status, RunStatus::Accepted | RunStatus::Running) {
            return Err(format!("accepted Run is not terminal after Fx shutdown: {}", run.id));
        }
        let detail = store
            .run_detail(&run.id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("run disappeared: {}", run.id))?;
        if !detail.tool_calls.is_empty() {
            return Err("ordinary Turn unexpectedly created a ToolCall".into());
        }
        if detail
            .model_requests
            .iter()
            .flat_map(|request| &request.attempts)
            .any(|attempt| attempt.state == AttemptState::InFlight)
        {
            return Err(format!("accepted Run still has an in-flight Attempt: {}", run.id));
        }
        settled.push((run.id, format!("{:?}", run.status)));
    }
    if !store
        .terminals(workspace_id)
        .map_err(|error| error.to_string())?
        .is_empty()
        || !store.unended_terminal_leaders_for_test().is_empty()
    {
        return Err("ordinary Turn unexpectedly created a Terminal".into());
    }
    Ok(settled)
}

pub(super) async fn run<T>(
    body: impl for<'a> FnOnce(&'a Fx) -> Pin<Box<dyn Future<Output = T> + 'a>>,
) -> T {
    let mut fx = super::fx().await;
    // 只延长临时数据和只读 store 的寿命，供完整 Fx Drop 后审计；不延长 Gateway/Child/Manager 的寿命。
    let audit_data = std::mem::replace(
        &mut fx._data,
        tempfile::tempdir().expect("measurement audit placeholder is temporary"),
    );
    let store = fx.store.clone();
    let workspace_id = fx.workspace_id.clone();
    let registered_before = registered_fakes(audit_data.path());
    let observed = std::panic::AssertUnwindSafe(body(&fx)).catch_unwind().await;
    // 原 Fx::shutdown 消费 Fx；Gateway 正常 shutdown，FakeUpstream 保持原 owned Child drop 策略。
    fx.shutdown().await;
    let proof = (|| -> Result<(), String> {
        let settled = settled_without_tools(&store, &workspace_id)?;
        let before = registered_before?;
        let after = registered_fakes(audit_data.path())?;
        if after.iter().any(|(_, live)| *live) {
            return Err(format!("live registered fake after Fx shutdown: {after:?}"));
        }
        println!(
            "measurement_fixture_complete: after_fx_shutdown=true all_runs_terminal=true no_inflight_attempts=true no_tools=true no_terminals=true runs={settled:?} registered_before={before:?} registered_after={after:?} extra_pid_cleanup=false"
        );
        Ok(())
    })();
    if let Err(error) = &proof {
        println!("measurement_fixture_invalid: {error}");
    }
    drop(store);
    drop(audit_data);
    match observed {
        // 即使审计也失败，仍恢复同一个 body panic；invalid 标记保留，不认行为 K。
        Err(panic) => std::panic::resume_unwind(panic),
        Ok(value) => match proof {
            Ok(()) => value,
            Err(error) => panic!("measurement_fixture_invalid: {error}"),
        },
    }
}
