//! 票 72：Gateway 崩溃与宿主重启后的核对。Gateway 用假脚本（按协议握手、发事件后退出）或真实 Gateway；宿主重启经
//! 真实入口（同一应用数据区上再次启动），强杀用子进程 SIGKILL。

use crate::gateway::RestartPolicy;

use super::*;

/// 重启很快（测试不等部署默认的 1 s），窗口内次数足够多。
fn quick_restart(delay_ms: u64) -> Option<RestartPolicy> {
    Some(RestartPolicy {
        delays: vec![Duration::from_millis(delay_ms)],
        window: Duration::from_secs(60),
        limit: 100,
    })
}

impl Fx {
    /// 等宿主可以受理新 Run（Gateway 已连上）。
    async fn ready_for_runs(&self) {
        for _ in 0..400 {
            if self.manager.readiness().blocked.is_none() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never ready: {:?}", self.manager.readiness().blocked);
    }
}

/// 票 56 交接：同一连接上断开之前已收到的事件先生效，再处理断开。假 Gateway 收到 startRun 后连发 40 段输出与
/// 结束事件，随即关闭连接并退出：事件循环同时有帧与断开可处理时，不能先按断开结束 Run 而让结束事件只记录不生效。
#[tokio::test]
async fn events_received_before_a_disconnect_take_effect_before_the_disconnect_is_handled() {
    let fx = fx_with(Model::Fake, |area| GatewayLaunch {
        restart: quick_restart(20),
        ..fake_gateway(
            area,
            FAKE_PI,
            r#"s.on('data', (d) => { for (const line of String(d).split('\n').filter(Boolean)) {
                 const f = JSON.parse(line);
                 if (f.type !== 'startRun') continue;
                 ev(f.runId, { type: 'started' });
                 for (let i = 0; i < 40; i++) ev(f.runId, { type: 'output', delta: 'x' });
                 ev(f.runId, { type: 'finished', outcome: { kind: 'completed', text: 'DONE' } });
                 s.end(() => process.exit(0));
               } });"#,
        )
    })
    .await;

    for round in 0..3 {
        fx.ready_for_runs().await;
        let run = fx.start("hello");
        let detail = fx.finished(&run.id).await;
        assert_eq!(
            detail.run.status,
            RunStatus::Completed,
            "round {round}: the finish received before the disconnect takes effect"
        );
        assert_eq!(detail.run.output.as_deref(), Some("DONE"));
    }
    fx.shutdown().await;
}

/// 连接恢复不等于原执行恢复：Gateway 运行中崩溃（重启退避为 0，断开、重启与新连接的状态可能合并成一次通知），
/// 断开时执行中的 Run 记为 Gateway 阶段失败；重启连上的新实例不接手它，宿主也不向新实例重发它；新输入在新实例上
/// 受理并照常结束。
#[tokio::test]
async fn a_run_cut_off_by_a_gateway_crash_stays_failed_after_the_restart_and_new_runs_use_the_new_instance()
 {
    let marker = tempfile::tempdir().unwrap();
    let starts = marker.path().join("starts");
    let script = format!(
        r#"const fs = require('node:fs'); const mine = [];
           s.on('data', (d) => {{ for (const line of String(d).split('\n').filter(Boolean)) {{
             const f = JSON.parse(line);
             if (f.type !== 'startRun') continue;
             fs.appendFileSync({starts:?}, process.pid + ' ' + f.runId + '\n');
             ev(f.runId, {{ type: 'started' }});
             const first = fs.readFileSync({starts:?}, 'utf8').trim().split('\n').length === 1;
             if (first) setTimeout(() => process.exit(3), 100);
             else ev(f.runId, {{ type: 'finished', outcome: {{ kind: 'completed', text: 'SECOND' }} }});
           }} }});"#
    );
    let fx = fx_with(Model::Fake, |area| GatewayLaunch {
        restart: quick_restart(0),
        ..fake_gateway(area, FAKE_PI, &script)
    })
    .await;

    let cut = fx.start("first");
    let failed = fx.finished(&cut.id).await;
    fx.ready_for_runs().await;
    let next = fx.start("second");
    let completed = fx.finished(&next.id).await;

    assert!(
        matches!(
            &failed.run.status,
            RunStatus::Failed { stage: RunFailureStage::Gateway, detail } if detail.contains("Gateway 已断开")
        ),
        "{:?}",
        failed.run.status
    );
    assert_eq!(completed.run.status, RunStatus::Completed);
    assert_eq!(completed.run.output.as_deref(), Some("SECOND"));
    let after = fx.manager.run_detail(&cut.id).unwrap().unwrap();
    assert_eq!(
        after.run.status, failed.run.status,
        "not resumed by the restart"
    );
    let starts = std::fs::read_to_string(&starts).unwrap();
    let lines: Vec<(&str, &str)> = starts.lines().map(|l| l.split_once(' ').unwrap()).collect();
    assert_eq!(lines.len(), 2, "{starts}");
    assert_ne!(
        lines[0].0, lines[1].0,
        "the second run went to a new instance"
    );
    assert_eq!(
        (lines[0].1, lines[1].1),
        (cut.id.as_str(), next.id.as_str()),
        "the cut-off run was never sent to the new instance"
    );
    fx.shutdown().await;
}
