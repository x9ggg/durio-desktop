//! 票 58：暂停与明确继续。真实 Pi 经假上游推进；暂停受理后宿主不再开启新步骤（不交出命令、不把结果交还 Provider），
//! 在途的模型调用或命令到达可继续边界后才显示已暂停。暂停期间批准只更新审批；继续须用户明确操作，继续前核对
//! Run、资源、版本与授权，不能继续原执行时答复需要重建，不另建 Run、不重放动作。重复与迟到的控制不重复派发。

use durio_protocol::app::{
    ApprovalAnswer, ApprovalState, RunControlAnswer, RunControlKind, RunControlOutcome,
    RunControlView, RunPause,
};

use super::approvals::{OUTSIDE_WRITE, applied, approve};
use super::*;

impl Fx {
    fn pause_with(&self, run_id: &str, key: &str) -> RunControlAnswer {
        self.manager.pause_run(run_id, key).unwrap()
    }

    pub(super) fn pause(&self, run_id: &str) -> RunControlAnswer {
        self.pause_with(run_id, &key())
    }

    pub(super) fn resume(&self, run_id: &str, pause_id: &str) -> RunControlAnswer {
        self.manager.resume_run(run_id, pause_id).unwrap()
    }

    pub(super) fn pause_now(&self, run_id: &str) -> Option<RunPause> {
        self.manager
            .run_detail(run_id)
            .unwrap()
            .unwrap()
            .run
            .pause
            .map(|p| *p)
    }

    /// 等暂停到达可继续边界。
    pub(super) async fn until_paused(&self, run_id: &str) -> RunPause {
        for _ in 0..400 {
            if let Some(paused @ RunPause::Paused { .. }) = self.pause_now(run_id) {
                return paused;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the run never reached a resumable boundary: {:?}",
            self.manager.run_detail(run_id)
        );
    }

    /// 停一会儿再看：暂停仍是 `pausing`（在途的步骤还没有到达边界）。
    async fn still_pausing(&self, run_id: &str) {
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(
            matches!(self.pause_now(run_id), Some(RunPause::Pausing { .. })),
            "still pausing while work is in flight: {:?}",
            self.pause_now(run_id)
        );
    }

    async fn upstream_requests(&self) -> usize {
        self.upstream.captured().await.len()
    }

    async fn model_streaming(&self) {
        for _ in 0..400 {
            if self.upstream_requests().await == 1 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the model request never reached the upstream");
    }

    fn controls(&self, run_id: &str) -> Vec<RunControlView> {
        self.manager.run_detail(run_id).unwrap().unwrap().controls
    }

    pub(super) async fn batch_open(&self, run_id: &str) {
        for _ in 0..400 {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            if detail
                .change_batches
                .iter()
                .any(|b| b.state == durio_protocol::app::ChangeBatchState::Open)
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("no change batch opened");
    }

    fn runs_recorded(&self) -> usize {
        self.store.lock().unwrap().runs().unwrap().len()
    }
}

/// 暂停已受理：答复生效、Run 仍在执行（不是已结束），返回暂停的身份。
pub(super) fn pausing(answer: RunControlAnswer) -> String {
    assert_eq!(answer.outcome, RunControlOutcome::Applied, "{answer:?}");
    assert_eq!(answer.run.status, RunStatus::Running);
    match answer.run.pause.as_deref() {
        Some(pause) => pause_id(pause).to_owned(),
        None => panic!("the run shows its pause: {:?}", answer.run),
    }
}

fn pause_id(pause: &RunPause) -> &str {
    match pause {
        RunPause::Pausing { pause_id, .. } | RunPause::Paused { pause_id, .. } => pause_id,
    }
}

fn outcomes(controls: &[RunControlView]) -> Vec<(RunControlKind, RunControlOutcome)> {
    controls
        .iter()
        .map(|c| (c.kind, c.outcome.clone()))
        .collect()
}

/// 没有生效的控制的原因；`expected` 是期望的结果种类（`refused`：未生效，`needsRebuild`：原执行不能继续）。
fn reason<'a>(outcome: &'a RunControlOutcome, expected: &str) -> &'a str {
    match outcome {
        RunControlOutcome::Refused { detail } if expected == "refused" => detail,
        RunControlOutcome::NeedsRebuild { detail } if expected == "needsRebuild" => detail,
        other => panic!("the control is {expected}: {other:?}"),
    }
}

/// 空键与超长键不受理、不留下控制记录；最大长度仍可受理且重复请求指向原暂停。
#[tokio::test]
async fn pause_keys_reject_empty_and_overlong_values_but_accept_the_maximum_length() {
    let fx = fx().await;
    let run = fx.start("durio-fake:model-held");
    fx.model_streaming().await;

    for invalid in [String::new(), "x".repeat(129)] {
        let answer = fx.manager.pause_run(&run.id, &invalid);
        assert!(
            matches!(answer, Err(ref why) if why.contains("暂停请求缺少有效的幂等键")),
            "an invalid pause key is rejected before acceptance: {answer:?}"
        );
        assert_eq!(fx.pause_now(&run.id), None);
        assert!(fx.controls(&run.id).is_empty());
    }

    let maximum = "x".repeat(128);
    let pause = pausing(fx.pause_with(&run.id, &maximum));
    let repeated = fx.pause_with(&run.id, &maximum);
    assert_eq!(repeated.outcome, RunControlOutcome::Repeated);
    assert_eq!(repeated.run.pause.as_deref().map(pause_id), Some(&*pause));
    assert_eq!(fx.controls(&run.id).len(), 2);

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    assert_eq!(fx.upstream.release().await, 1);
    assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 用真实 Run／ToolCall 驱动等待契约；一次 poll 即判定就绪或待继续，不把外层测试超时当作行为失败。
#[tokio::test]
async fn the_step_wait_is_ready_without_a_pause_pending_while_paused_and_ready_after_resume() {
    use std::task::Poll;

    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    fx.approval_requested(&run.id, 1).await;
    let tool = fx.only_tool(&run.id);
    let tool_key = (run.id.clone(), tool.provider_call_id);

    let mut unpaused = Box::pin(fx.manager.until_resumed(&tool_key));
    assert_eq!(
        futures_util::poll!(unpaused.as_mut()),
        Poll::Ready(Ok(())),
        "a live unpaused step does not wait for a resume"
    );
    drop(unpaused);

    let pause = pausing(fx.pause(&run.id));
    let mut waiting = Box::pin(fx.manager.until_resumed(&tool_key));
    assert!(
        futures_util::poll!(waiting.as_mut()).is_pending(),
        "a paused step waits for its run, not its tool-call id"
    );
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    assert_eq!(
        futures_util::poll!(waiting.as_mut()),
        Poll::Ready(Ok(())),
        "the explicit resume releases the same waiting step"
    );
    drop(waiting);

    assert_eq!((outside.written(), outside.ran()), (None, false));
    fx.shutdown().await;
}

/// watcher 的终止是独立的生命周期条件：已到达边界或暂停已结束时，不再持有一个等不到后续变化的任务。
#[tokio::test]
async fn pause_watchers_finish_when_the_boundary_is_recorded_or_the_pause_has_ended() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    fx.approval_requested(&run.id, 1).await;
    let pause = pausing(fx.pause(&run.id));

    let mut boundary = Box::pin(fx.manager.clone().pause_watcher_for_test(&run.id, &pause));
    assert!(
        futures_util::poll!(boundary.as_mut()).is_ready(),
        "the pause watcher finishes after recording the resumable boundary"
    );
    assert!(matches!(
        fx.pause_now(&run.id),
        Some(RunPause::Paused { .. })
    ));

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    let mut ended = Box::pin(fx.manager.clone().pause_watcher_for_test(&run.id, &pause));
    assert!(
        futures_util::poll!(ended.as_mut()).is_ready(),
        "the pause watcher finishes when its pause has already ended"
    );
    fx.shutdown().await;
}

/// 派发在暂停之前：在途命令照常跑完、结果先记下，但不交还 Provider（不开启下一次模型调用）；继续之后才交还。
#[tokio::test]
async fn a_pause_while_a_command_runs_waits_for_its_recorded_result_and_hands_nothing_back_until_resumed()
 {
    let fx = fx().await;
    let run = fx.start("durio-fake:pause-gated");
    let (tool, _, _) = fx.slow_command_running(&run.id).await;

    let first = key();
    let pause = pausing(fx.pause_with(&run.id, &first));
    // 同一次请求重复到达、另一次请求在暂停未结束时到达：都不再生效，仍是原来那个暂停。
    let again = fx.pause_with(&run.id, &first);
    let other = fx.pause(&run.id);
    for repeated in [&again, &other] {
        assert_eq!(repeated.outcome, RunControlOutcome::Repeated);
        assert_eq!(repeated.run.pause.as_deref().map(pause_id), Some(&*pause));
    }
    fx.still_pausing(&run.id).await;

    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let ended = fx.tool_ended(&run.id, &tool).await;
    let paused = fx.until_paused(&run.id).await;

    assert!(
        matches!(ended.state, ToolCallState::Exited { exit_code: 0, .. }),
        "the command in flight runs to its end: {:?}",
        ended.state
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-paused-write.txt")).unwrap(),
        "written\n",
        "the file action in flight completes"
    );
    assert_eq!(pause_id(&paused), pause);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(detail.run.status, RunStatus::Running, "paused is not ended");
    assert_eq!(
        fx.upstream_requests().await,
        1,
        "the recorded result is not handed back while paused"
    );

    let resumed = fx.resume(&run.id, &pause);
    assert_eq!(resumed.outcome, RunControlOutcome::Applied);
    assert_eq!(resumed.run.pause, None);
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Repeated
    );
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_PAUSE_RESUMED")
    );
    assert_eq!(fx.upstream_requests().await, 2);
    assert_eq!(
        fx.pause_with(&run.id, &first).outcome,
        RunControlOutcome::Repeated,
        "a late copy of the first pause does not pause again"
    );
    use RunControlKind::{Pause, Resume};
    use RunControlOutcome::{Applied, Repeated};
    assert_eq!(
        outcomes(&detail.controls),
        [
            (Pause, Applied),
            (Pause, Repeated),
            (Pause, Repeated),
            (Resume, Applied),
            (Resume, Repeated),
        ]
    );
    assert!(
        detail
            .controls
            .iter()
            .all(|c| c.pause_id.as_deref() == Some(&*pause))
    );
    fx.shutdown().await;
}

/// 模型调用在途时暂停：等它的响应记下；它提出的命令登记后不交出，此时才是已暂停；继续之后命令才执行。
#[tokio::test]
async fn a_pause_while_the_model_streams_waits_for_its_response_and_holds_the_command_it_proposes()
{
    let fx = fx().await;
    let run = fx.start("durio-fake:model-held");
    fx.model_streaming().await;

    let pause = pausing(fx.pause(&run.id));
    fx.still_pausing(&run.id).await;
    assert_eq!(fx.upstream.release().await, 1);
    fx.until_paused(&run.id).await;

    let held = fx.only_tool(&run.id);
    assert_eq!(held.state, ToolCallState::Running);
    assert_eq!(
        (held.supervisor_pid, &held.grant),
        (None, &None),
        "the proposed command is not handed over while paused"
    );
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(!fx.workspace.join("durio-ran.log").exists());
    assert_eq!(fx.upstream_requests().await, 1);

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_HELD_MODEL_REPLY")
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n",
        "the held command runs once after the resume"
    );
    fx.shutdown().await;
}

/// 等待审批时暂停即已到达边界；暂停期间批准只更新审批，Run 保持已暂停，命令不交出；继续之后才执行一次。
#[tokio::test]
async fn an_approval_given_while_paused_only_updates_the_approval_and_the_run_stays_paused() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;

    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;
    let approved = applied(fx.answer(&asked.id, approve()));

    assert!(matches!(approved.state, ApprovalState::Approved { .. }));
    tokio::time::sleep(Duration::from_millis(500)).await;
    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert!(
        matches!(detail.run.pause.as_deref(), Some(RunPause::Paused { .. })),
        "an approval does not resume the run: {:?}",
        detail.run.pause
    );
    assert_eq!(detail.run.status, RunStatus::Running);
    let tool = fx.only_tool(&run.id);
    assert_eq!((tool.supervisor_pid, &tool.grant), (None, &None));
    assert_eq!(
        detail.change_batches,
        [],
        "no write ownership is taken while paused"
    );
    assert_eq!((outside.written(), outside.ran()), (None, false));

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    // 批准后已离开等待审批／继续的边界，正在等监督器握手。再次暂停不能沿用先前的 parked 状态。
    gate.started().await;
    let next_pause = pausing(fx.pause(&run.id));
    fx.still_pausing(&run.id).await;
    gate.open();
    fx.until_paused(&run.id).await;
    assert_eq!((outside.written(), outside.ran()), (None, false));
    assert_eq!(
        fx.resume(&run.id, &next_pause).outcome,
        RunControlOutcome::Applied
    );
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_OUTSIDE_SEEN"));
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Repeated
    );
    assert!(matches!(
        fx.answer(&asked.id, approve()),
        ApprovalAnswer::Repeated { .. }
    ));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        outside.written().as_deref(),
        Some("wrote\n"),
        "approved while paused, resumed, repeated: the command ran exactly once"
    );
    assert_eq!(fx.upstream_requests().await, 2);
    fx.shutdown().await;
}

/// 暂停在最后一次等待之后、派发之前生效（宿主正等执行监督器握手）：派发点仍不交出命令，Run 到达已暂停；
/// 继续之后重新核对授权再交出。
#[tokio::test]
async fn a_pause_landing_after_the_last_wait_but_before_dispatch_keeps_the_command_back() {
    let gate = GatedSupervisor::new();
    let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
    let run = fx.start("durio-fake:shell-ok");
    fx.tool_registered(&run.id).await;
    // 批次已打开、基线完整：ToolCall 已过了批准之后的那次等待，宿主正等监督器握手。
    fx.batch_open(&run.id).await;

    let pause = pausing(fx.pause(&run.id));
    gate.open();
    fx.until_paused(&run.id).await;

    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(
        !fx.workspace.join("durio-ran.log").exists(),
        "the dispatch point holds the command"
    );
    assert_eq!(fx.only_tool(&run.id).state, ToolCallState::Running);
    assert_eq!(fx.upstream_requests().await, 1);

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n"
    );
    fx.shutdown().await;
}

/// 原执行已不在（Gateway 消失，Run 按失败结束）：继续答复需要重建，不另建 Run、不交出命令；结束的 Run 不能再暂停。
#[tokio::test]
async fn a_resume_that_cannot_continue_the_original_run_asks_for_a_rebuild_and_starts_nothing() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;
    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;

    std::process::Command::new("/bin/kill")
        .args(["-9", &fx.gateway_pid().to_string()])
        .status()
        .unwrap();
    let ended = fx.finished(&run.id).await;
    assert!(
        matches!(
            ended.run.status,
            RunStatus::Failed {
                stage: RunFailureStage::Gateway,
                ..
            }
        ),
        "{:?}",
        ended.run.status
    );
    assert_eq!(ended.run.pause, None, "an ended run is no longer paused");

    let answer = fx.resume(&run.id, &pause);
    let why = reason(&answer.outcome, "needsRebuild");
    assert!(why.contains("新 Run"), "{why}");
    let late = fx.pause(&run.id);
    reason(&late.outcome, "refused");
    let _ = fx.answer(&asked.id, approve());
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(fx.runs_recorded(), 1, "no new run is made up");
    assert_eq!((outside.written(), outside.ran()), (None, false));
    assert_eq!(fx.upstream_requests().await, 1);
    let kinds: Vec<RunControlKind> = fx.controls(&run.id).iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            RunControlKind::Pause,
            RunControlKind::Resume,
            RunControlKind::Pause
        ]
    );
    fx.shutdown().await;
}

/// 继续前的核对没有通过（登记的工具链此刻不一致）：答复未生效、暂停保持；恢复一致后再继续才生效。继续不代替批准。
#[tokio::test]
async fn a_resume_whose_checks_fail_keeps_the_run_paused_until_they_pass() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;
    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;
    let node = fx
        .tools
        .path()
        .canonicalize()
        .unwrap()
        .join("brew/Cellar/node/26.1.0/bin/node");
    let aside = node.with_file_name("node-aside");

    std::fs::rename(&node, &aside).unwrap();
    let refused = fx.resume(&run.id, &pause);
    std::fs::rename(&aside, &node).unwrap();

    let why = reason(&refused.outcome, "refused");
    assert!(why.contains("项目工具链"), "{why}");
    assert!(matches!(
        refused.run.pause.as_deref(),
        Some(RunPause::Paused { .. })
    ));
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        fx.approval(&run.id, &asked.id).state,
        ApprovalState::Pending,
        "resuming does not answer the approval"
    );
    assert_eq!(outside.written(), None);

    applied(fx.answer(&asked.id, approve()));
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed);
    let tools = &detail.tool_calls;
    assert_eq!(outside.written().as_deref(), Some("wrote\n"), "{tools:?}");
    fx.shutdown().await;
}

/// 暂停期间出现记录缺口：暂停不再扣住任何东西（缺口的停止照常收束 Run），等审批的命令不交出；继续答复需要重建。
#[tokio::test]
async fn a_gap_while_paused_stops_the_run_and_the_pause_can_only_be_rebuilt() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;
    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;

    fx.manager.on_relay_event(RelayEvent::TraceGap {
        run_id: run.id.clone(),
        detail: "synthetic record failure".into(),
    });
    let at_once = fx.resume(&run.id, &pause);
    let detail = fx.finished(&run.id).await;
    let late = fx.resume(&run.id, &pause);

    for answer in [&at_once, &late] {
        let why = reason(&answer.outcome, "needsRebuild");
        assert!(why.contains("新 Run"), "{why}");
    }
    assert!(
        reason(&at_once.outcome, "needsRebuild").contains("记录缺口"),
        "{at_once:?}"
    );
    assert!(
        !matches!(detail.run.status, RunStatus::Completed),
        "stopped for the gap, not completed: {:?}",
        detail.run.status
    );
    assert_eq!(detail.run.pause, None);
    assert!(matches!(
        fx.approval(&run.id, &asked.id).state,
        ApprovalState::Stale { .. }
    ));
    assert!(matches!(
        fx.only_tool(&run.id).state,
        ToolCallState::NotStarted { .. }
    ));
    assert_eq!((outside.written(), outside.ran()), (None, false));
    assert_eq!(fx.runs_recorded(), 1);
    fx.shutdown().await;
}

/// 正在暂停时就继续（用户改了主意）：暂停结束，从未到达已暂停；在途的模型调用收完后照常推进，命令只执行一次。
#[tokio::test]
async fn a_resume_while_still_pausing_lifts_the_pause_and_the_run_carries_on() {
    let fx = fx().await;
    let run = fx.start("durio-fake:model-held");
    fx.model_streaming().await;
    let pause = pausing(fx.pause(&run.id));

    let resumed = fx.resume(&run.id, &pause);
    assert_eq!(fx.upstream.release().await, 1);
    let detail = fx.finished(&run.id).await;

    assert_eq!(resumed.outcome, RunControlOutcome::Applied);
    assert_eq!(resumed.run.pause, None);
    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-ran.log")).unwrap(),
        "ran\n"
    );
    fx.shutdown().await;
}

/// 界面的同步命令在主线程上调用（不在异步运行时里，原生核对时首次发现）：暂停照常受理并到达已暂停，宿主不崩溃。
#[tokio::test(flavor = "multi_thread")]
async fn a_pause_requested_from_outside_the_async_runtime_is_accepted_and_settles() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    fx.approval_requested(&run.id, 1).await;

    let (manager, run_id) = (fx.manager.clone(), run.id.clone());
    let answer = std::thread::spawn(move || manager.pause_run(&run_id, &key()))
        .join()
        .expect("the pause does not panic outside the runtime")
        .unwrap();
    let pause = pausing(answer);
    fx.until_paused(&run.id).await;

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    fx.shutdown().await;
}
