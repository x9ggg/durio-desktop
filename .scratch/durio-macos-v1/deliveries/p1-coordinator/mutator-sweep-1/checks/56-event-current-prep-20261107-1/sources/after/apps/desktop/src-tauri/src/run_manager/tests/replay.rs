//! 票 56：重复提交与重连不重复执行。提交以幂等键受理一次；Gateway 事件按 (Run, 序号) 持久去重、按序生效，
//! 缺失的序号记为缺口；必要记录失败阻止依赖的新派发与模型发送，已有活动照常收束；Accepted 后强杀进程记录仍在。

use super::*;
use crate::store::{CommandReceipt, Receipted};

/// 在 Workspace 里写入 shell-probe 场景运行的探针：每次执行在 `durio-side-effect.log` 追加一行，
/// `gated` 时再等到 Workspace 出现 `durio-go` 才结束。
fn probe(fx: &Fx, gated: bool) -> PathBuf {
    let wait = if gated {
        "while [ ! -e durio-go ]; do sleep 0.02; done\n"
    } else {
        ""
    };
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        format!("echo ran >> durio-side-effect.log\n{wait}echo DURIO_PROBE_DONE\n"),
    )
    .unwrap();
    fx.workspace.join("durio-side-effect.log")
}

impl Fx {
    fn submit(&self, input: &str, key: &str) -> RunAcceptance {
        self.manager
            .start_run(&new_turn(&self.workspace_id, input, key))
            .unwrap()
    }

    pub(super) fn recorded_events(&self, run_id: &str) -> crate::store::RunEvents {
        self.store.lock().unwrap().run_events(run_id).unwrap()
    }

    /// 这个 Run 的事件帧，按 Gateway 发出的顺序。
    pub(super) fn run_frames(&self, run_id: &str) -> Vec<GatewayFrame> {
        let frames = self.frames.lock().unwrap();
        frames
            .iter()
            .filter(|f| matches!(f, GatewayFrame::RunEvent { run_id: r, .. } if r == run_id))
            .cloned()
            .collect()
    }

    /// 宿主交给界面的最后一次实时输出。
    pub(super) fn last_live_output(&self, run_id: &str) -> Option<String> {
        let events = self.events.lock().unwrap();
        events.iter().rev().find_map(|e| match e {
            UiEvent::RunOutput(update) if update.run_id == run_id => Some(update.text.clone()),
            _ => None,
        })
    }
}

#[tokio::test]
async fn a_repeated_submission_gets_its_original_run_back_and_its_command_runs_once() {
    let fx = fx().await;
    let side_effect = probe(&fx, false);
    let key = key();

    let RunAcceptance::Accepted {
        run: first,
        replayed: false,
    } = fx.submit("durio-fake:shell-probe", &key)
    else {
        panic!("the first submission is accepted as new");
    };
    // 受理答复丢失后，界面以同一键、同一内容重试：返回原 Run，不再创建或派发。
    let again = fx.submit("durio-fake:shell-probe", &key);
    assert!(
        matches!(&again, RunAcceptance::Accepted { run, replayed: true } if run.id == first.id),
        "{again:?}"
    );
    // 同一键用于另一内容：冲突，指出原 Run。
    assert_eq!(
        fx.submit("durio-fake:shell-ok", &key),
        RunAcceptance::Conflict {
            run_id: first.id.clone()
        }
    );
    fx.finished(&first.id).await;
    let after = fx.submit("durio-fake:shell-probe", &key);
    assert!(
        matches!(&after, RunAcceptance::Accepted { run, replayed: true }
            if run.id == first.id && run.status == RunStatus::Completed),
        "a repeat after the run ended returns its known state: {after:?}"
    );
    for bad in ["", &"k".repeat(129)] {
        assert!(
            fx.manager
                .start_run(&new_turn(&fx.workspace_id, "durio-fake:shell-probe", bad))
                .is_err(),
            "a submission needs a usable idempotency key"
        );
    }

    assert_eq!(
        fx.manager.runs().unwrap().len(),
        1,
        "one run, however often sent"
    );
    assert_eq!(std::fs::read_to_string(&side_effect).unwrap(), "ran\n");
    assert_eq!(
        fx.upstream.captured().await.len(),
        2,
        "one tool turn, sent once"
    );
    assert!(
        matches!(
            fx.submit("hello", &"k".repeat(128)),
            RunAcceptance::Accepted {
                replayed: false,
                ..
            }
        ),
        "a key up to the limit is usable"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn gateway_events_replayed_mid_run_and_after_it_take_effect_once_and_never_run_a_command_again()
 {
    let fx = fx().await;
    let side_effect = probe(&fx, true);
    let run = fx.start("durio-fake:shell-probe");
    assert!(fx.appears(&side_effect).await, "the command is running");
    let mid_run = fx.run_frames(&run.id);
    let recorded_mid_run = fx.recorded_events(&run.id);

    // 重连后的重放：已记录的事件再来一遍（含仍在执行的命令请求），也有倒序到达的。
    for frame in mid_run.iter().chain(mid_run.iter().rev()) {
        fx.manager.on_frame(frame.clone());
    }
    assert_eq!(
        fx.recorded_events(&run.id),
        recorded_mid_run,
        "replayed events are not recorded again"
    );
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let detail = fx.finished(&run.id).await;
    let all = fx.run_frames(&run.id);
    let recorded = fx.recorded_events(&run.id);
    for frame in all.iter().chain(all.iter().rev()) {
        fx.manager.on_frame(frame.clone());
    }
    // 已结束的 Run 迟到的异内容事件：不生效，也不给它补记缺口。
    fx.manager.on_frame(GatewayFrame::RunEvent {
        run_id: run.id.clone(),
        seq: 1,
        event: RunEvent::Output {
            delta: "changed".into(),
        },
    });
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        recorded.events.len(),
        all.len(),
        "every event of the run is recorded once: {recorded:?}"
    );
    assert_eq!(recorded.gaps, []);
    let after = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(fx.recorded_events(&run.id), recorded);
    assert_eq!(after.run, detail.run, "the replay changes nothing");
    assert_eq!(after.tool_calls, detail.tool_calls);
    assert_eq!(after.tool_calls.len(), 1);
    assert_eq!(std::fs::read_to_string(&side_effect).unwrap(), "ran\n");
    assert_eq!(
        fx.upstream.captured().await.len(),
        2,
        "nothing is sent again"
    );
    fx.shutdown().await;
}

/// 按协议握手的假 Gateway：收到 startRun 后执行 `events`（可用 `raw(runId, seq, event)` 以给定序号发事件、
/// 变量 `f`＝startRun）；宿主发来的每一帧追加写到 `log`。
fn scripted_gateway(area: Arc<AppDataArea>, log: &std::path::Path, events: &str) -> GatewayLaunch {
    let on_connected = format!(
        r#"const fs = require('node:fs');
           const raw = (runId, seq, event) => s.write(JSON.stringify({{ type: 'runEvent', runId, seq, event }}) + '\n');
           s.on('data', (d) => {{
             for (const line of String(d).split('\n').filter(Boolean)) {{
               fs.appendFileSync({log:?}, line + '\n');
               const f = JSON.parse(line);
               if (f.type === 'startRun') {{ {events} }}
             }}
           }});"#
    );
    fake_gateway(
        area,
        r#"[{ id: 'pi-sdk', sdkPackage: 'fake', sdkVersion: '0', adapterVersion: '0' }]"#,
        &on_connected,
    )
}

/// 宿主确认过的累计序号，按发出顺序。
fn acks(log: &std::path::Path) -> Vec<u64> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<HostFrame>(line).ok())
        .filter_map(|frame| match frame {
            HostFrame::RunEventsAcked { seq, .. } => Some(seq),
            _ => None,
        })
        .collect()
}

async fn scripted(events: &str) -> (Fx, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("host-frames");
    let fx = fx_with(Model::Fake, |area| scripted_gateway(area, &log, events)).await;
    (fx, dir)
}

#[tokio::test]
async fn events_out_of_order_take_effect_in_order_repeats_take_effect_once_and_acks_follow_what_is_committed()
 {
    let (fx, dir) = scripted(
        "raw(f.runId, 1, { type: 'started' });
         raw(f.runId, 3, { type: 'output', delta: 'B' });
         raw(f.runId, 2, { type: 'output', delta: 'A' });
         raw(f.runId, 2, { type: 'output', delta: 'A' });
         raw(f.runId, 4, { type: 'finished', outcome: { kind: 'completed', text: 'AB' } });",
    )
    .await;
    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(detail.run.trace_gap, None);
    assert_eq!(fx.last_live_output(&run.id).as_deref(), Some("AB"));
    let recorded = fx.recorded_events(&run.id);
    let kinds: Vec<(u64, &str)> = recorded
        .events
        .iter()
        .map(|(seq, kind)| (*seq, kind.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            (1, "started"),
            (2, "output"),
            (3, "output"),
            (4, "finished")
        ]
    );
    assert_eq!(recorded.gaps, []);
    for _ in 0..200 {
        if acks(&dir.path().join("host-frames")).len() == 5 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        acks(&dir.path().join("host-frames")),
        [1, 1, 3, 3, 4],
        "each ack is the committed, contiguous prefix; an event held back is not acked early"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_missing_event_stays_a_recorded_gap_and_nothing_is_made_up_for_it_from_the_final_snapshot()
 {
    let (fx, dir) = scripted(
        "raw(f.runId, 1, { type: 'started' });
         raw(f.runId, 2, { type: 'output', delta: 'A' });
         raw(f.runId, 4, { type: 'output', delta: 'C' });
         setTimeout(() => raw(f.runId, 5, { type: 'finished', outcome: { kind: 'completed', text: 'ABC' } }), 1000);",
    )
    .await;
    let run = fx.start("hello");
    let detail = fx.finished(&run.id).await;

    let recorded = fx.recorded_events(&run.id);
    let seqs: Vec<u64> = recorded.events.iter().map(|(seq, _)| *seq).collect();
    assert_eq!(seqs, [1, 2, 4, 5], "event 3 is not made up");
    let [(3, 3, why)] = &recorded.gaps[..] else {
        panic!("the missing event is an explicit gap: {recorded:?}");
    };
    assert!(why.contains("序号 3"), "{why}");
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .is_some_and(|gap| gap.contains("序号 3")),
        "the run shows the gap: {:?}",
        detail.run.trace_gap
    );
    assert_eq!(
        fx.last_live_output(&run.id).as_deref(),
        Some("AC"),
        "what arrived after the gap still takes effect"
    );
    assert_eq!(
        detail.run.output.as_deref(),
        Some("ABC"),
        "the provider's final output is kept as reported"
    );
    assert!(
        acks(&dir.path().join("host-frames"))
            .iter()
            .all(|seq| *seq <= 2),
        "nothing past the gap is acked as committed, not even what arrives later"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn events_still_missing_when_the_gateway_goes_away_stay_recorded_gaps() {
    // 假 Gateway 自己不发事件；事件与断开由测试依次交给宿主，不受转发与计时的交错影响。
    let (fx, _dir) = scripted("").await;
    let run = fx.start("hello");
    for (seq, event) in [
        (1, RunEvent::Started),
        (3, RunEvent::Output { delta: "C".into() }),
        (6, RunEvent::Output { delta: "F".into() }),
    ] {
        fx.manager.on_frame(GatewayFrame::RunEvent {
            run_id: run.id.clone(),
            seq,
            event,
        });
    }
    fx.manager.on_gateway_status(&GatewayStatus::Disconnected {
        detail: "synthetic disconnect".into(),
    });
    let detail = fx.finished(&run.id).await;

    assert!(
        matches!(
            detail.run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                ..
            }
        ),
        "{:?}",
        detail.run.status
    );
    let recorded = fx.recorded_events(&run.id);
    let gaps: Vec<(u64, u64)> = recorded.gaps.iter().map(|(f, t, _)| (*f, *t)).collect();
    assert_eq!(gaps, [(2, 2), (4, 5)], "{recorded:?}");
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .is_some_and(|gap| gap.contains("仍等不到事件序号 2")),
        "{:?}",
        detail.run.trace_gap
    );
    assert_eq!(
        fx.last_live_output(&run.id),
        None,
        "events after the gap never took effect"
    );
    fx.shutdown().await;
}

/// 56 测量的协议假 Gateway（不是 Pi SDK）：与生产 control.ts 同样用 readline 累积 JSONL，
/// 包括 welcome 与 startRun 同块到达、跨 chunk 的帧及 UTF-8。只由两个 exact FQN 使用。
fn measurement_gateway(
    area: Arc<AppDataArea>, log: &std::path::Path, events: &str,
) -> GatewayLaunch {
    use durio_protocol::PROTOCOL_VERSION;
    use durio_protocol::control::{ENV_INSTANCE, ENV_SOCKET, ENV_TOKEN};
    let guard = crate::test_support::fake_guard_js(area.root());
    let script = format!(
        r#"{guard}
        const fs = require('node:fs');
        const net = require('node:net');
        const {{ createInterface }} = require('node:readline');
        const env = process.env;
        let welcomed = false;
        let started = false;
        const s = fakeGuard(net.connect(env.{ENV_SOCKET}, () => {{
            s.write(JSON.stringify({{
                type: 'hello', protocolVersion: {PROTOCOL_VERSION},
                gatewayInstanceId: env.{ENV_INSTANCE}, token: env.{ENV_TOKEN},
                nodeVersion: process.version,
                capabilities: {{ agentProviders: [{{
                    id: 'pi-sdk', sdkPackage: 'scripted-protocol-fake', sdkVersion: '0', adapterVersion: '0'
                }}] }},
            }}) + '\n');
        }}));
        const raw = (runId, seq, event) => s.write(JSON.stringify({{ type: 'runEvent', runId, seq, event }}) + '\n');
        createInterface({{ input: s }}).on('line', (line) => {{
            fs.appendFileSync({log:?}, line + '\n');
            const f = JSON.parse(line);
            if (!welcomed) {{
                if (f.type !== 'welcome' || f.protocolVersion !== {PROTOCOL_VERSION}
                    || f.gatewayInstanceId !== env.{ENV_INSTANCE}) throw new Error('measurement welcome mismatch');
                welcomed = true;
                return;
            }}
            if (f.type === 'startRun') {{
                if (started) throw new Error('measurement received another startRun');
                started = true;
                {events}
            }}
        }});
        "#,
    );
    GatewayLaunch {
        args: vec!["-e".into(), script.into()],
        restart: None,
        ..GatewayLaunch::development(area)
    }
}

#[tokio::test]
async fn a_changed_repeat_of_an_event_is_a_conflict_and_never_takes_effect() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("host-frames");
    let snapshot_log = log.clone();
    let observed = super::measurement_event_fault::run(
        |area| measurement_gateway(area, &log,
            "raw(f.runId, 1, { type: 'started' });
             raw(f.runId, 2, { type: 'output', delta: 'A' });
             raw(f.runId, 2, { type: 'output', delta: 'X' });
             raw(f.runId, 3, { type: 'finished', outcome: { kind: 'completed', text: 'A' } });"),
        move |fx| Box::pin(async move {
            let run = fx.start("hello");
            super::measurement_event_fault::freeze(fx, &run.id, &snapshot_log, 3, 2).await
        }),
    ).await;

    // 第一个业务断言只在正常 owned shutdown 和资源 proof 后执行。
    assert!(observed.detail.run.trace_gap.as_deref().is_some_and(|gap| gap.contains("内容不同")),
        "56 live event conflict records a gap before completing: {:?}", observed.detail.run);
    assert_eq!(observed.live_output.as_deref(), Some("A"));
    assert_eq!(observed.detail.run.output.as_deref(), Some("A"));
    assert_eq!(observed.detail.run.status, RunStatus::Completed);
    assert_eq!(observed.recorded.events, [(1, String::from("started")), (2, String::from("output")), (3, String::from("finished"))]);
    assert_eq!(observed.recorded.gaps, []);
    assert!(observed.acks.contains(&2) && observed.acks.iter().all(|seq| *seq <= 2),
        "the stream is no longer acked after the conflict: {:?}", observed.acks);
    assert!(observed.detail.tool_calls.is_empty() && observed.detail.model_requests.is_empty());
    assert_eq!(observed.upstream_requests, 0);
}

#[tokio::test]
async fn a_changed_repeat_after_completion_keeps_the_completed_run_and_its_output_without_a_new_gap() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("host-frames");
    let snapshot_log = log.clone();
    let observed = super::measurement_event_fault::run(
        |area| measurement_gateway(area, &log,
            "raw(f.runId, 1, { type: 'started' });
             raw(f.runId, 2, { type: 'output', delta: 'A' });
             raw(f.runId, 3, { type: 'finished', outcome: { kind: 'completed', text: 'A' } });
             raw(f.runId, 2, { type: 'output', delta: 'X' });
             raw(f.runId, 4, { type: 'output', delta: 'AFTER_FINISH_SENTINEL' });"),
        move |fx| Box::pin(async move {
            let run = fx.start("hello");
            super::measurement_event_fault::freeze(fx, &run.id, &snapshot_log, 4, 3).await
        }),
    ).await;

    assert_eq!(observed.detail.run.trace_gap, None,
        "56 completed event conflict leaves the finished Run unchanged: {:?}", observed.detail.run);
    assert_eq!(observed.detail.run.status, RunStatus::Completed);
    assert_eq!(observed.detail.run.output.as_deref(), Some("A"));
    assert_eq!(observed.live_output.as_deref(), Some("A"));
    assert_eq!(observed.recorded.events, [(1, String::from("started")), (2, String::from("output")), (3, String::from("finished")), (4, String::from("output"))]);
    assert_eq!(observed.recorded.gaps, []);
    assert!(observed.detail.tool_calls.is_empty() && observed.detail.model_requests.is_empty());
    assert_eq!(observed.upstream_requests, 0);
}


#[tokio::test]
async fn a_reopened_view_reads_the_output_recorded_so_far() {
    let (fx, _dir) = scripted(
        "raw(f.runId, 1, { type: 'started' });
         raw(f.runId, 2, { type: 'output', delta: 'recorded ' });
         raw(f.runId, 3, { type: 'output', delta: 'so far' });",
    )
    .await;
    let run = fx.start("hello");
    let mut output = None;
    for _ in 0..200 {
        output = fx.manager.run_detail(&run.id).unwrap().unwrap().run.output;
        if output.as_deref() == Some("recorded so far") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    assert_eq!(output.as_deref(), Some("recorded so far"));
    assert_eq!(
        fx.manager.run_detail(&run.id).unwrap().unwrap().run.status,
        RunStatus::Running
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn when_an_event_cannot_be_recorded_no_command_or_model_request_depends_on_it() {
    let fx = fx().await;
    let side_effect = probe(&fx, false);
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER no_tool_event BEFORE INSERT ON run_event WHEN NEW.kind = 'toolExecRequested'
         BEGIN SELECT RAISE(ABORT, 'synthetic event store failure'); END",
    );
    let run = fx.start("durio-fake:shell-probe");
    let detail = fx.finished(&run.id).await;

    assert!(
        !side_effect.exists(),
        "the command whose request was not recorded never ran"
    );
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .is_some_and(|gap| gap.contains("synthetic event store failure")),
        "{:?}",
        detail.run.trace_gap
    );
    assert!(
        detail
            .tool_calls
            .iter()
            .all(|t| matches!(t.state, ToolCallState::NotStarted { .. })),
        "{:?}",
        detail.tool_calls
    );
    assert_eq!(
        fx.upstream.captured().await.len(),
        1,
        "no model request follows the unrecorded event"
    );
    assert!(
        !matches!(detail.run.status, RunStatus::Completed),
        "{:?}",
        detail.run.status
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn after_an_event_cannot_be_recorded_the_running_command_still_ends_and_the_run_winds_down() {
    let fx = fx().await;
    let side_effect = probe(&fx, true);
    let run = fx.start("durio-fake:shell-probe");
    assert!(fx.appears(&side_effect).await, "the command is running");
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER no_event BEFORE INSERT ON run_event
         BEGIN SELECT RAISE(ABORT, 'synthetic event store failure'); END",
    );
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let detail = fx.finished(&run.id).await;

    let [tool] = &detail.tool_calls[..] else {
        panic!("{:?}", detail.tool_calls);
    };
    assert_eq!(
        tool.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        },
        "the command already running ends and its result is recorded"
    );
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .is_some_and(|gap| gap.contains("synthetic event store failure")),
        "{:?}",
        detail.run.trace_gap
    );
    assert_eq!(std::fs::read_to_string(&side_effect).unwrap(), "ran\n");
    fx.shutdown().await;
}

/// 子进程：受理一次提交后以 SIGKILL 结束自己（没有任何退出处理），把数据区与 Run 写给父进程。
#[tokio::test]
#[ignore = "由 an_accepted_submission_survives_a_forced_exit_of_the_host 以子进程运行"]
async fn accepted_then_killed_child_process() {
    let out = PathBuf::from(std::env::var("DURIO_TEST_BASE").unwrap());
    let fx = fx().await;
    let run = fx.submit("hello", "key-before-the-kill");
    let RunAcceptance::Accepted { run, .. } = run else {
        panic!("{run:?}");
    };
    let leftovers = [
        fx.data.clone(),
        fx.exec_area.path().to_path_buf(),
        fx.workspace.clone(),
        fx.tools.path().to_path_buf(),
    ];
    let lines: Vec<String> = std::iter::once(run.id)
        .chain(leftovers.iter().map(|p| p.display().to_string()))
        .collect();
    std::fs::write(&out, lines.join("\n")).unwrap();
    // kill 返回时信号可能还没生效：不让测试返回（否则 Fx 的临时目录会在被杀之前开始删除）。
    std::mem::forget(fx);
    unsafe {
        libc::kill(libc::getpid(), libc::SIGKILL);
    }
    loop {
        std::thread::park();
    }
}

#[tokio::test]
async fn an_accepted_submission_survives_a_forced_exit_of_the_host() {
    let base = tempfile::tempdir().unwrap();
    let out = base.path().join("accepted");
    let child = crate::test_support::child_test(
        "run_manager::tests::replay::accepted_then_killed_child_process",
    )
    .env("DURIO_TEST_BASE", &out)
    .stdin(std::process::Stdio::null())
    .output()
    .unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(
        child.status.signal(),
        Some(libc::SIGKILL),
        "the host was killed right after the acceptance: {:?}\n{}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
    );
    let written = std::fs::read_to_string(&out).unwrap();
    let mut lines = written.lines();
    let run_id = lines.next().unwrap().to_owned();
    let leftovers: Vec<PathBuf> = lines.map(PathBuf::from).collect();

    let area = Arc::new(AppDataArea::reacquire(&leftovers[0]).unwrap());
    let store = CoreStore::open(area).unwrap().0;
    let run = store.run_detail(&run_id).unwrap().map(|d| d.run);
    let receipt = store.receipted(&CommandReceipt {
        scope: START_RUN,
        key: "key-before-the-kill",
        content_sha256: &start_content(
            &new_turn(
                &run.as_ref().unwrap().workspace_id,
                "hello",
                "key-before-the-kill",
            ),
            "hello",
            &Redactor::new([]),
        ),
    });
    drop(store);
    leftovers.iter().for_each(|dir| {
        let _ = std::fs::remove_dir_all(dir);
    });

    let run = run.expect("the accepted run is still on record");
    assert_eq!(run.input, "hello");
    assert_eq!(
        receipt.unwrap(),
        Some(Receipted::Same(run_id)),
        "a retry after the restart finds the run it was received as"
    );
}

/// 事件流的位置：只按连续已提交的前缀确认，先到的事件等缺失的序号，仍缺的段按序列出。
#[test]
fn an_event_stream_acks_only_its_contiguous_prefix_and_lists_what_is_still_missing() {
    let started = || RunEvent::Started;
    let mut stream = EventStream::new();
    assert_eq!(
        stream.acked(),
        None,
        "nothing to ack before the first event"
    );
    assert_eq!(stream.receive(2, started()), (vec![], Some(1)));
    assert_eq!(stream.acked(), None, "an event held back is not acked");
    assert_eq!(
        stream.receive(1, started()),
        (vec![started(), started()], None)
    );
    assert_eq!(stream.acked(), Some(2));

    for seq in [4, 5, 7] {
        assert_eq!(stream.receive(seq, started()), (vec![], Some(3)));
    }
    assert_eq!(stream.missing(), [(3, 3), (6, 6)]);
    assert_eq!(stream.skip_missing(4), None, "not waiting for 4");
    assert_eq!(
        stream.skip_missing(3),
        Some((3, vec![started(), started()], Some(6)))
    );
    assert_eq!(
        stream.acked(),
        None,
        "past a gap the stream is no longer acked"
    );
    assert_eq!(
        stream.receive(2, started()),
        (vec![], None),
        "late: inside the gap"
    );

    let mut stopped = EventStream::new();
    stopped.receive(1, started());
    stopped.stop_acks();
    assert_eq!(stopped.acked(), None);
}
