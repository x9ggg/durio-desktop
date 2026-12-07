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

    // 票 172：Gateway 在 beforeToolCall 步边界先停住并回发 PausedAtBoundary，故暂停态尚未向宿主发起 ToolExecRequested
    // （若极窄窗口下已先发到宿主，则停在宿主派发前门禁且未交出监督器）。
    let tools = fx.manager.run_detail(&run.id).unwrap().unwrap().tool_calls;
    assert!(
        tools.len() <= 1,
        "at most one proposed tool call: {tools:?}"
    );
    if let Some(held) = tools.first() {
        assert_eq!(held.state, ToolCallState::Running);
        assert_eq!(
            (held.supervisor_pid, &held.grant),
            (None, &None),
            "the proposed command is not handed over while paused"
        );
    }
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

/// 票 172：暂停到达安全边界且无未收束写入者时，显式封存并结算当前 ChangeBatch，释放裸 WriteLease，
/// 使同 Workspace 的其他写入者或文件恢复能立即推进。
#[tokio::test]
async fn pausing_after_a_write_settles_the_batch_and_releases_write_lease_for_a_peer_writer() {
    use futures_util::FutureExt;

    let fx = fx().await;
    let run = fx.start("durio-fake:pause-gated");
    let (tool, _, _) = fx.slow_command_running(&run.id).await;

    let pause = pausing(fx.pause(&run.id));
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let _ended = fx.tool_ended(&run.id, &tool).await;
    let _paused = fx.until_paused(&run.id).await;

    let detail = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(detail.change_batches.len(), 1);
    assert_eq!(
        detail.change_batches[0].state,
        durio_protocol::app::ChangeBatchState::Released,
        "pause boundary must settle and release the open change batch"
    );
    let review_batch = fx
        .store
        .lock()
        .unwrap()
        .review_batch(&detail.change_batches[0].id)
        .unwrap()
        .unwrap();
    assert!(
        review_batch.result.is_some(),
        "settled batch must record its result before releasing WriteLease"
    );

    let (root, identity) = fx
        .store
        .lock()
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let scope = crate::write_lease::WriteScope::new(root, identity);
    let peer_lease = fx.manager.writes().acquire(scope).now_or_never();
    assert!(
        peer_lease.is_some(),
        "WriteLease must be released while paused so peer writers/restore can proceed"
    );
    drop(peer_lease);

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 172：批次结算因任意错误（含非满盘 DB 写入失败）失败时，绝不静默释放 WriteLease 给排队者。
#[tokio::test]
async fn a_non_disk_full_batch_settlement_failure_retains_write_lease_instead_of_releasing_it() {
    use futures_util::FutureExt;

    let fx = fx().await;
    let run = fx.start("durio-fake:pause-gated");
    let (_tool, _, _) = fx.slow_command_running(&run.id).await;

    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_settle_non_enospc BEFORE INSERT ON change_batch_result
         BEGIN SELECT RAISE(FAIL, 'synthetic db settle failure'); END;",
    );
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed);

    // 等待 Settle::record 后台阻塞任务执行完毕（完成记录写下问题或落盘完成）。
    for _ in 0..200 {
        if !fx.manager.unsettled_leases.lock().unwrap().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let (root, identity) = fx
        .store
        .lock()
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let scope = crate::write_lease::WriteScope::new(root, identity);
    let peer_lease = fx.manager.writes().acquire(scope).now_or_never();
    assert!(
        peer_lease.is_none(),
        "failed batch settlement must keep WriteLease held instead of releasing it to queued waiters"
    );
    fx.shutdown().await;
}

/// 票 172（P0-2）：纯模型流（零 ToolCall）在途暂停时严格保持「正在暂停」（绝不提前标 Paused，
/// 也不靠 Relay 返 HTTP 错误终结 Run）；流正常结束并直接终结 Run 时，Run 正常 completed、run_pause 结束为 runEnded。
#[tokio::test]
async fn pure_model_stream_stays_pausing_until_natural_completion_without_http_error() {
    let fx = fx().await;
    let run = fx.start("durio-fake:text-held");
    fx.model_streaming().await;

    let pause = pausing(fx.pause(&run.id));
    fx.still_pausing(&run.id).await;
    assert_eq!(fx.upstream.release().await, 1);

    let detail = fx.finished(&run.id).await;
    assert_eq!(
        detail.run.status,
        RunStatus::Completed,
        "pure model stream must complete naturally without synthetic HTTP 4xx/5xx error: {:?}",
        detail.run.status
    );
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_PURE_TEXT_HELD")
    );
    assert_eq!(detail.run.pause, None);
    let record = fx
        .store
        .lock()
        .unwrap()
        .pause_record(&pause)
        .unwrap()
        .expect("pause record kept");
    assert_eq!(
        record.paused_at, None,
        "never falsely marked Paused mid-stream"
    );
    assert_eq!(record.end, Some(crate::store::PauseEnd::RunEnded));
    fx.shutdown().await;
}

/// 票 172（P0-3）：完整写入归属交接闭环：
/// Run A 写入后暂停 → 批次 #1 结算并释放 WriteLease（落 lease_released_at）→ 同 Workspace 写入者修改磁盘 →
/// Run A 恢复在冲突期间非阻塞排队（resuming = true）→ 获权后重验磁盘变化并向 Gateway/Provider 注入重规划提示 →
/// 下次实际写入原地升级裸 WriteLease，打开全新的 ChangeBatch（seq = 2）。
#[tokio::test]
async fn pause_releases_lease_peer_modifies_disk_queued_resume_revalidates_and_opens_new_batch() {
    use futures_util::FutureExt;

    let fx = fx().await;
    let run = fx.start("durio-fake:pause-two-batches");
    let (tool, _, _) = fx.slow_command_running(&run.id).await;

    let pause = pausing(fx.pause(&run.id));
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let _ended = fx.tool_ended(&run.id, &tool).await;
    let paused = fx.until_paused(&run.id).await;
    assert!(
        matches!(
            paused,
            RunPause::Paused {
                lease_released_at: Some(_),
                lease_hold_reason: None,
                resuming: false,
                ..
            }
        ),
        "clean pause after write must record lease_released_at: {paused:?}"
    );

    // 同 Workspace 的对等写入者立即拿到 WriteLease 并改写磁盘文件。
    let (root, identity) = fx
        .store
        .lock()
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let scope = crate::write_lease::WriteScope::new(root, identity);
    let peer_lease = fx
        .manager
        .writes()
        .acquire(scope.clone())
        .now_or_never()
        .expect("peer writer acquires WriteLease immediately while Run A is paused");
    std::fs::write(
        fx.workspace.join("durio-marker.txt"),
        "MODIFIED_BY_PEER_DURING_PAUSE\n",
    )
    .unwrap();

    // Workspace 被占用时调用同步 resume_run：必须立即返回 Applied 并标记 resuming = true，绝不阻塞主线程。
    let queued = fx.resume(&run.id, &pause);
    assert_eq!(queued.outcome, RunControlOutcome::Applied);
    assert!(
        matches!(
            queued.run.pause.as_deref(),
            Some(RunPause::Paused { resuming: true, .. })
        ),
        "contended resume must queue non-blockingly with resuming=true: {:?}",
        queued.run.pause
    );
    // 对等写入者放手之前，Run A 不得发起第二次上游模型请求。
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(fx.upstream_requests().await, 1);

    // 对等写入者释放 WriteLease：Run A 获权、检测到 durio-marker.txt 变化并注入 replan_note、
    // 随后执行 pause-second-batch 建立新的 ChangeBatch #2。
    drop(peer_lease);
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed);
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_TWO_BATCHES_DONE")
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-batch2.txt")).unwrap(),
        "BATCH2_AFTER_RESUME\n"
    );
    assert_eq!(
        detail.change_batches.len(),
        2,
        "resumed write must open a brand-new ChangeBatch instead of reusing the settled batch: {:?}",
        detail.change_batches
    );
    assert_eq!(
        (detail.change_batches[0].seq, detail.change_batches[1].seq),
        (1, 2)
    );
    for batch in &detail.change_batches {
        assert_eq!(batch.state, durio_protocol::app::ChangeBatchState::Released);
    }

    let requests = fx.upstream.captured().await;
    assert!(
        requests.len() >= 2,
        "expected follow-up model request: {requests:?}"
    );
    let second_body = requests[1].to_string();
    assert!(
        second_body.contains("[durio 暂停恢复磁盘核对]")
            && second_body.contains("durio-marker.txt"),
        "replan_note must reach the Provider after disk drift during pause: {second_body}"
    );
    fx.shutdown().await;
}

/// 票 172（P0-3）：暂停期间已批准的越界资源在磁盘上发生变化时，恢复重验必须使旧批准失效、
/// 拦下暂停前准备好的旧命令（绝不继续执行），并向 Provider 报告变更原因。
#[tokio::test]
async fn disk_change_during_pause_invalidates_pre_pause_approval_and_blocks_stale_command() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;

    let pause = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;
    applied(fx.answer(&asked.id, approve()));
    // 暂停期间外部文件被改写（不同于批准时的磁盘版本）。
    std::fs::write(outside.dir.join("secret.txt"), "CHANGED_DURING_PAUSE\n").unwrap();

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    let detail = fx.finished(&run.id).await;
    assert_eq!(
        outside.written(),
        None,
        "stale pre-pause command must NOT execute after target changed during pause"
    );
    assert!(!outside.ran());
    let approval = fx.approval(&run.id, &asked.id);
    assert!(
        matches!(
            &approval.state,
            ApprovalState::Stale { detail, .. } if detail.contains("暂停期间磁盘文件已变化")
        ),
        "affected approval must be invalidated as stale on disk drift: {approval:?}"
    );
    let tool = fx.only_tool(&run.id);
    assert!(
        matches!(tool.state, ToolCallState::NotStarted { .. }),
        "stale pre-pause command must end as NotStarted: {tool:?}"
    );
    assert_eq!(detail.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 172（P0-3）：暂停边界结算开放批次失败时，必须保持持有 WriteLease 并落 `lease_hold_reason`、
/// 阻止排队者进入，且故障解除前拒绝继续；故障解除后再次继续可重结成功并推进。
#[tokio::test]
async fn pause_settlement_failure_keeps_write_lease_and_persists_hold_reason_until_retry_succeeds()
{
    use futures_util::FutureExt;

    let fx = fx().await;
    let run = fx.start("durio-fake:pause-gated");
    let (tool, _, _) = fx.slow_command_running(&run.id).await;

    let pause = pausing(fx.pause(&run.id));
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_pause_settle BEFORE INSERT ON change_batch_result
         BEGIN SELECT RAISE(FAIL, 'synthetic pause settle failure'); END;",
    );
    std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
    let _ended = fx.tool_ended(&run.id, &tool).await;
    let paused = fx.until_paused(&run.id).await;
    assert!(
        matches!(
            &paused,
            RunPause::Paused {
                lease_released_at: None,
                lease_hold_reason: Some(reason),
                resuming: false,
                ..
            } if reason.contains("synthetic pause settle failure")
        ),
        "failed pause settlement must persist lease_hold_reason and keep lease_released_at=None: {paused:?}"
    );

    let (root, identity) = fx
        .store
        .lock()
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let scope = crate::write_lease::WriteScope::new(root, identity);
    assert!(
        fx.manager.writes().acquire(scope).now_or_never().is_none(),
        "peer writer must stay blocked when pause settlement failed"
    );

    // 故障未解除前继续被拒绝，保持暂停和持锁。
    let refused = fx.resume(&run.id, &pause);
    assert!(
        matches!(&refused.outcome, RunControlOutcome::Refused { detail } if detail.contains("未能结算")),
        "resume must be refused while settlement still fails: {refused:?}"
    );

    // 解除故障后再次继续：重结原批次成功并顺利完成 Run。
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test("DROP TRIGGER fail_pause_settle;");
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 172（P0-3）：恢复获权与 `stop_run`／`revoke_approval` 的四种双向竞态（获权前 vs 获权同拍）
/// 均保证预约失效、零新派发且 `WriteLease` 干净交还给后续等待者。
#[tokio::test]
async fn queued_resume_races_with_stop_and_revoke_both_before_and_same_tick_as_lease_grant() {
    use futures_util::FutureExt;

    // 1. stop_run 在获权前到达：预约取消，对等写入者放手后零新派发且锁立即可用。
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:pause-gated");
        let (tool, _, _) = fx.slow_command_running(&run.id).await;
        let pause = pausing(fx.pause(&run.id));
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        let _ = fx.tool_ended(&run.id, &tool).await;
        fx.until_paused(&run.id).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        let peer = fx
            .manager
            .writes()
            .acquire(scope.clone())
            .now_or_never()
            .unwrap();
        assert_eq!(
            fx.resume(&run.id, &pause).outcome,
            RunControlOutcome::Applied
        );
        assert!(matches!(
            fx.pause_now(&run.id),
            Some(RunPause::Paused { resuming: true, .. })
        ));

        fx.manager.stop_run(&run.id).unwrap();
        drop(peer);
        let detail = fx.finished(&run.id).await;
        assert!(!matches!(detail.run.status, RunStatus::Completed));
        assert_eq!(
            fx.upstream_requests().await,
            1,
            "zero new model dispatch after stop"
        );
        assert!(
            fx.manager.writes().acquire(scope).now_or_never().is_some(),
            "WriteLease must be cleanly free after stop-before-grant"
        );
        fx.shutdown().await;
    }

    // 2. stop_run 与获权同拍到达（通过 resume_lease_acquired 确定性接缝卡在已获权、commit_resume 之前）。
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:pause-gated");
        let (tool, _, _) = fx.slow_command_running(&run.id).await;
        let pause = pausing(fx.pause(&run.id));
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        let _ = fx.tool_ended(&run.id, &tool).await;
        fx.until_paused(&run.id).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        let peer = fx
            .manager
            .writes()
            .acquire(scope.clone())
            .now_or_never()
            .unwrap();
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        *fx.manager.resume_lease_acquired.lock().unwrap() = Some((entered_tx, release_rx));

        assert_eq!(
            fx.resume(&run.id, &pause).outcome,
            RunControlOutcome::Applied
        );
        drop(peer);
        entered_rx
            .await
            .expect("queued resume acquired bare WriteLease");
        fx.manager.stop_run(&run.id).unwrap();
        let _ = release_tx.send(());

        let detail = fx.finished(&run.id).await;
        assert!(!matches!(detail.run.status, RunStatus::Completed));
        assert_eq!(
            fx.upstream_requests().await,
            1,
            "zero new model dispatch after same-tick stop"
        );
        assert!(
            fx.manager.writes().acquire(scope).now_or_never().is_some(),
            "WriteLease must be returned cleanly after same-tick stop"
        );
        fx.shutdown().await;
    }

    // 3. revoke_approval 在获权前到达：预约取消，Run 保持暂停、零新派发且锁干净交还。
    {
        let gate = GatedSupervisor::new();
        let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
        let outside = fx.outside();
        let run = fx.start_in(&outside, OUTSIDE_WRITE);
        let asked = fx.approval_requested(&run.id, 1).await;
        applied(fx.answer(&asked.id, approve()));
        gate.started().await;
        let pause = pausing(fx.pause(&run.id));
        gate.open();
        fx.until_paused(&run.id).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        let peer = fx
            .manager
            .writes()
            .acquire(scope.clone())
            .now_or_never()
            .unwrap();
        assert_eq!(
            fx.resume(&run.id, &pause).outcome,
            RunControlOutcome::Applied
        );
        assert!(matches!(
            fx.pause_now(&run.id),
            Some(RunPause::Paused { resuming: true, .. })
        ));

        fx.manager.revoke_approval(&asked.id).unwrap();
        drop(peer);
        for _ in 0..100 {
            if matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(
            matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ),
            "revoke-before-grant must cancel reservation and keep Run paused: {:?}",
            fx.pause_now(&run.id)
        );
        assert_eq!(
            fx.upstream_requests().await,
            1,
            "zero new model dispatch after revoke"
        );
        assert!(
            fx.manager.writes().acquire(scope).now_or_never().is_some(),
            "WriteLease must stay free after revoke-before-grant"
        );
        fx.manager.stop_run(&run.id).unwrap();
        fx.finished(&run.id).await;
        fx.shutdown().await;
    }

    // 4. revoke_approval 与获权同拍到达：通过 resume_lease_acquired 接缝确认零新派发且锁干净退回。
    {
        let gate = GatedSupervisor::new();
        let fx = fx_supervised(Model::Fake, GatewayLaunch::development, gate.program()).await;
        let outside = fx.outside();
        let run = fx.start_in(&outside, OUTSIDE_WRITE);
        let asked = fx.approval_requested(&run.id, 1).await;
        applied(fx.answer(&asked.id, approve()));
        gate.started().await;
        let pause = pausing(fx.pause(&run.id));
        gate.open();
        fx.until_paused(&run.id).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        let peer = fx
            .manager
            .writes()
            .acquire(scope.clone())
            .now_or_never()
            .unwrap();
        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        *fx.manager.resume_lease_acquired.lock().unwrap() = Some((entered_tx, release_rx));

        assert_eq!(
            fx.resume(&run.id, &pause).outcome,
            RunControlOutcome::Applied
        );
        drop(peer);
        entered_rx
            .await
            .expect("queued resume acquired bare WriteLease");
        fx.manager.revoke_approval(&asked.id).unwrap();
        let _ = release_tx.send(());

        for _ in 0..100 {
            if matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(
            matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ),
            "same-tick revoke must cancel reservation and keep Run paused: {:?}",
            fx.pause_now(&run.id)
        );
        assert_eq!(
            fx.upstream_requests().await,
            1,
            "zero new model dispatch after same-tick revoke"
        );
        assert!(
            fx.manager.writes().acquire(scope).now_or_never().is_some(),
            "WriteLease must be returned cleanly after same-tick revoke"
        );
        fx.manager.stop_run(&run.id).unwrap();
        fx.finished(&run.id).await;
        fx.shutdown().await;
    }
}

/// 票 172（P0-3）：Run 暂停时仍有归属本 Run 且未交接的活跃 `dev_server` 时，必须保留 `WriteLease`
/// 并落 `lease_hold_reason`，同时在暂停代次冻结期间拒绝 `keep_service` 接管。
#[tokio::test]
async fn active_dev_server_during_pause_retains_write_lease_and_blocks_keep_service() {
    use durio_protocol::terminal::ServiceState;
    use futures_util::FutureExt;

    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), crate::test_support::SERVE_PL).unwrap();
    let port = crate::test_support::free_port();
    fx.listen_rule(&fx.workspace_id, port);
    let run = fx.start(&format!("durio-fake:kept-dev-server durio-port={port}"));
    let service = fx
        .run_service(&fx.workspace_id, &run.id, |v| {
            matches!(
                v.service.as_ref().map(|s| &s.state),
                Some(ServiceState::Ready { .. })
            )
        })
        .await;
    let instance_id = service.instance.instance_id.clone();

    // 等待第二次（held）模型请求真正抵达假上游，再发起暂停并放行。
    for _ in 0..200 {
        if fx.upstream_requests().await >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let pause = pausing(fx.pause(&run.id));
    while fx.upstream.release().await == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let paused = fx.until_paused(&run.id).await;
    assert!(
        matches!(
            &paused,
            RunPause::Paused {
                lease_released_at: None,
                lease_hold_reason: Some(reason),
                ..
            } if reason.contains("开发服务器")
        ),
        "active dev_server must retain WriteLease with explicit lease_hold_reason: {paused:?}"
    );

    let (root, identity) = fx
        .store
        .lock()
        .unwrap()
        .workspace_root(&fx.workspace_id)
        .unwrap()
        .unwrap();
    let scope = crate::write_lease::WriteScope::new(root, identity);
    assert!(
        fx.manager.writes().acquire(scope).now_or_never().is_none(),
        "WriteLease must stay held while Run's dev_server is running during pause"
    );
    let keep_err = fx
        .manager
        .keep_service(&instance_id)
        .expect_err("keep_service must be refused while Run is paused");
    assert!(keep_err.contains("暂停"), "{keep_err}");

    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        RunControlOutcome::Applied
    );
    assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
    fx.shutdown().await;
}

/// 票 172 / 173（B3 + B4 + B5）：
/// 1. B3 Window A：`watch_pause` 正在执行 `settle_open_batch_for_pause`（`gate.settling == true`）期间到达的 `resume_run` 必须被拒绝；
/// 2. B3 `mark_paused_with_lease` 写库失败时，裸 `WriteLease` 必须回填 `WriteState::Bare` 绝不释放给同级写入者；
/// 3. B4：`complete_queued_resume` 写库失败后必须清理 `run.resume_reservation`（`resuming = false`），后续重试可正常恢复；
/// 4. B5：`pending_resumes` 中的暂停 Run 必须报告 `resuming = true`，且 `revoke_approval` 与 `remove_workspace_rule` 立即取消待恢复项（空出槽位后零派发）。
#[tokio::test]
async fn resume_guards_settling_mark_paused_failure_queued_resume_retry_and_pending_resumes_revocation()
 {
    use futures_util::FutureExt;

    // ── (1) B3 Window A：settling == true 期间到达的 resume_run 必须返回 Refused ──
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:pause-two-batches");
        let (tool, _, _) = fx.slow_command_running(&run.id).await;

        let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = tokio::sync::oneshot::channel();
        *fx.manager.pause_settle_in_flight.lock().unwrap() = Some((entered_tx, release_rx));

        let pause_id = pausing(fx.pause(&run.id));
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        let _ = fx.tool_ended(&run.id, &tool).await;
        tokio::time::timeout(Duration::from_secs(10), entered_rx)
            .await
            .expect("watch_pause entered settle_open_batch_for_pause")
            .unwrap();

        let during_settle = fx.resume(&run.id, &pause_id);
        assert!(
            matches!(during_settle.outcome, RunControlOutcome::Refused { .. }),
            "resume_run during active pause settlement (gate.settling == true) MUST be Refused: {during_settle:?}"
        );

        let _ = release_tx.send(());
        fx.until_paused(&run.id).await;
        assert_eq!(
            fx.resume(&run.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
        fx.shutdown().await;
    }

    // ── (2) B3 `mark_paused_with_lease` 写库失败时，绝不丢弃 WriteLease 而留下 paused_at = NULL ──
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:pause-two-batches");
        let (tool, _, _) = fx.slow_command_running(&run.id).await;

        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER fail_mark_paused_lease BEFORE UPDATE OF paused_at ON run_pause
             BEGIN SELECT RAISE(ABORT, 'injected mark_paused_with_lease failure'); END;",
        );
        let pause_id = pausing(fx.pause(&run.id));
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        let _ = fx.tool_ended(&run.id, &tool).await;
        // 给 watch_pause 充分时间执行完批次结算并命中 mark_paused_with_lease 失败路径。
        tokio::time::sleep(Duration::from_millis(250)).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        assert!(
            fx.manager.writes().acquire(scope).now_or_never().is_none(),
            "WriteLease MUST remain held in WriteState::Bare when mark_paused_with_lease fails"
        );
        let _ = pause_id;
        fx.store
            .lock()
            .unwrap()
            .inject_failure_for_test("DROP TRIGGER fail_mark_paused_lease;");
        fx.manager.stop_run(&run.id).unwrap();
        fx.finished(&run.id).await;
        let problems = fx.manager.finish_background(false).await;
        assert!(
            problems
                .iter()
                .any(|p| p.contains("injected mark_paused_with_lease failure")),
            "mark_paused_with_lease failure must be recorded in completion problems: {problems:?}"
        );
        fx.shutdown().await;
    }

    // ── (3) B4：complete_queued_resume 写库失败必须清理 resume_reservation，允许重试成功 ──
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:pause-two-batches");
        let (tool, _, _) = fx.slow_command_running(&run.id).await;
        let pause_id = pausing(fx.pause(&run.id));
        std::fs::write(fx.workspace.join("durio-go"), "").unwrap();
        let _ = fx.tool_ended(&run.id, &tool).await;
        fx.until_paused(&run.id).await;

        let scope = {
            let (root, identity) = fx
                .store
                .lock()
                .unwrap()
                .workspace_root(&fx.workspace_id)
                .unwrap()
                .unwrap();
            crate::write_lease::WriteScope::new(root, identity)
        };
        let peer = fx
            .manager
            .writes()
            .acquire(scope.clone())
            .now_or_never()
            .expect("peer acquires released WriteLease");

        // 排队恢复，然后注入 resume_pause 写库失败触发器并释放 peer，使 complete_queued_resume 失败。
        assert_eq!(
            fx.resume(&run.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER fail_queued_resume_db BEFORE UPDATE OF ended_at ON run_pause
             WHEN NEW.end_kind = 'resumed'
             BEGIN SELECT RAISE(ABORT, 'injected queued resume DB failure'); END;",
        );
        drop(peer);

        // 等待失败的 complete_queued_resume 清理 resume_reservation（resuming 必须回落到 false）。
        for _ in 0..100 {
            if matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(
            matches!(
                fx.pause_now(&run.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ),
            "failed complete_queued_resume MUST clear resume_reservation instead of wedging: {:?}",
            fx.pause_now(&run.id)
        );
        // 撤掉触发器后再次调用 resume_run，必须成功恢复并完成 Run！
        fx.store
            .lock()
            .unwrap()
            .inject_failure_for_test("DROP TRIGGER fail_queued_resume_db;");
        assert_eq!(
            fx.resume(&run.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        assert_eq!(fx.finished(&run.id).await.run.status, RunStatus::Completed);
        fx.shutdown().await;
    }

    // ── (4) B5：pending_resumes 上报 resuming=true，且 revoke_approval 与 remove_workspace_rule 均立即取消待恢复项 ──
    for via_rule in [false, true] {
        let fx = fx().await;
        fx.manager.set_max_concurrent_runs(1).unwrap();
        let other_dir = tempfile::tempdir().unwrap();
        std::fs::write(other_dir.path().join("durio-marker.txt"), "B\n").unwrap();
        let project_id = fx
            .store
            .lock()
            .unwrap()
            .current_project()
            .unwrap()
            .unwrap()
            .project
            .id;
        let home = fx.data.join("synthetic-account-home");
        let workbench = crate::workspace::Workbench::new(
            fx.store.clone(),
            crate::workspace::ProtectedDirs::new(&home, fx.area.root()),
        );
        let durio_protocol::app::AddWorkspace::Added {
            view: ws_b_view, ..
        } = workbench
            .add_workspace(&project_id, async {
                Ok(Some(other_dir.path().to_path_buf()))
            })
            .await
        else {
            panic!("ws_b added");
        };
        let ws_b = ws_b_view.workspace.id;

        let outside = fx.outside();
        let run_a = fx.start_in(&outside, OUTSIDE_WRITE);
        let asked = fx.approval_requested(&run_a.id, 1).await;
        let decision = if via_rule {
            durio_protocol::app::ApprovalDecision::Approve { save_as_rule: true }
        } else {
            approve()
        };
        let pause_id = pausing(fx.pause(&run_a.id));
        fx.until_paused(&run_a.id).await;
        applied(fx.answer(&asked.id, decision));

        // 槽位被释放回收后，用目录 B 的 Run 占满唯一的并发槽位（cap = 1）。
        let RunAcceptance::Accepted { run: run_b, .. } = fx
            .manager
            .start_run(&new_turn(&ws_b, "durio-fake:text-held", &key()))
            .unwrap()
        else {
            panic!("run_b must occupy the recycled slot under cap=1");
        };
        for _ in 0..200 {
            if fx.upstream_requests().await >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        // 在 active == cap 期间点击恢复 Run A -> 进入 self.queue.pending_resumes，必须立刻显示 resuming = true！
        assert_eq!(
            fx.resume(&run_a.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        assert!(
            matches!(
                fx.pause_now(&run_a.id),
                Some(RunPause::Paused { resuming: true, .. })
            ),
            "pending_resumes entry MUST surface resuming=true (via_rule={via_rule}): {:?}",
            fx.pause_now(&run_a.id)
        );

        // 撤回批准或移除 Workspace 规则 -> 必须立即从 pending_resumes 移除（resuming=false）！
        if via_rule {
            let (_, rules) = fx
                .store
                .lock()
                .unwrap()
                .listed_workspace_rules(&outside.workspace_id)
                .unwrap();
            assert!(!rules.is_empty());
            fx.manager.remove_workspace_rule(rules[0].id).unwrap();
        } else {
            fx.manager.revoke_approval(&asked.id).unwrap();
        }
        assert!(
            matches!(
                fx.pause_now(&run_a.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ),
            "revocation MUST immediately cancel pending_resumes (via_rule={via_rule}): {:?}",
            fx.pause_now(&run_a.id)
        );

        // 放行并结束 Run B 腾出槽位：Run A 绝不可被 drain_pending_resumes 自动恢复或产生新派发！
        let reqs_before_release = fx.upstream_requests().await;
        fx.upstream.release().await;
        fx.finished(&run_b.id).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            matches!(
                fx.pause_now(&run_a.id),
                Some(RunPause::Paused {
                    resuming: false,
                    ..
                })
            ),
            "revoked Run A must stay paused even after slot frees (via_rule={via_rule})"
        );
        assert_eq!(
            fx.upstream_requests().await,
            reqs_before_release,
            "zero new dispatch after revocation cancels pending_resumes (via_rule={via_rule})"
        );
        fx.manager.stop_run(&run_a.id).unwrap();
        fx.finished(&run_a.id).await;
        fx.shutdown().await;
    }
}

/// R1 并发烟测：`remove_workspace_rule`（内部 `cancel_workspace_resume_reservations`）与
/// `execution_occupancy`（内部 `active_slot_count_locked`）并发交叉调用，验证两者严格遵守
/// `gate.pauses → live` 全局锁序，不会发生 AB-BA 死锁。
#[tokio::test]
async fn remove_workspace_rule_and_execution_occupancy_concurrently_do_not_deadlock() {
    let fx = fx().await;
    let outside = fx.outside();
    let run = fx.start_in(&outside, OUTSIDE_WRITE);
    let asked = fx.approval_requested(&run.id, 1).await;
    let _pause_id = pausing(fx.pause(&run.id));
    fx.until_paused(&run.id).await;
    applied(fx.answer(
        &asked.id,
        durio_protocol::app::ApprovalDecision::Approve { save_as_rule: true },
    ));

    let rule_ids: Vec<i64> = {
        let store = fx.store.lock().unwrap();
        let (_, initial) = store.listed_workspace_rules(&outside.workspace_id).unwrap();
        assert_eq!(initial.len(), 1);
        let base_id = initial[0].id;
        store.inject_failure_for_test(&format!(
            "WITH RECURSIVE cnt(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM cnt WHERE n < 32)
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             SELECT r.workspace_id, r.path || '/r1-smoke-' || cnt.n, r.action, r.purpose, r.approval_id, r.saved_at
             FROM workspace_rule r, cnt
             WHERE r.id = {base_id};"
        ));
        let (_, all) = store.listed_workspace_rules(&outside.workspace_id).unwrap();
        assert_eq!(all.len(), 33);
        all.into_iter().map(|r| r.id).collect()
    };

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();

    let manager_remove = fx.manager.clone();
    let manager_occ = fx.manager.clone();
    let ws_id = outside.workspace_id.clone();
    let b1 = barrier.clone();
    let d1 = done.clone();
    let b2 = barrier.clone();
    let d2 = done.clone();

    std::thread::spawn(move || {
        let t_occ = std::thread::spawn(move || {
            b2.wait();
            let mut count = 0usize;
            while !d2.load(std::sync::atomic::Ordering::Acquire) || count < 64 {
                let occ = manager_occ.execution_occupancy().unwrap();
                assert!(occ.max >= 1);
                count += 1;
            }
            count
        });

        b1.wait();
        for rule_id in rule_ids {
            manager_remove.remove_workspace_rule(rule_id).unwrap();
        }
        // 高频直接交叉压测 `cancel_workspace_resume_reservations` 与 `execution_occupancy` 的 `pauses/live` 锁对。
        for _ in 0..2000 {
            manager_remove.cancel_workspace_resume_reservations(&ws_id);
        }
        d1.store(true, std::sync::atomic::Ordering::Release);
        let occ_calls = t_occ.join().expect("occupancy thread completed");
        let _ = done_tx.send(occ_calls);
    });

    let occ_calls = tokio::time::timeout(Duration::from_secs(15), done_rx)
        .await
        .expect("remove_workspace_rule and execution_occupancy must not AB-BA deadlock")
        .expect("worker thread completed");
    assert!(occ_calls >= 64);

    let (_, remaining) = fx
        .store
        .lock()
        .unwrap()
        .listed_workspace_rules(&outside.workspace_id)
        .unwrap();
    assert!(remaining.is_empty(), "all test workspace rules removed");

    fx.manager.stop_run(&run.id).unwrap();
    fx.finished(&run.id).await;
    fx.shutdown().await;
}

/// 票 172（S1.3 真实原生验收缺陷回归）：
/// Run 1（`two-file-writes`）完成 ToolCall #1（写 `first-effect.txt`，开 `ChangeBatch #1`）后进入第 2 次模型流
/// （`held-gated-write`）；流在途期间用户点击暂停 → 放行流后在 `beforeToolCall` 边界确认 `Paused`、结算 `ChangeBatch #1`
/// 并释放 `WriteLease` → 同 Workspace 的 Run 2（`git-file-observation`）取得写权并改写 `durio-marker.txt` 为
/// `DURIO_WORKSPACE_EDITED` → 恢复 Run 1：
/// - 宿主检测磁盘漂移并登记 `call_synthetic_held-gated-write` 为 `NotStarted`（携带 `replanNote`），零磁盘副作用、零新批次升级；
/// - 中继收到第 3 次模型请求时核对到真实已落库 ToolCall 结果（零 `trace_gap`、零 HTTP 503）；
/// - `durio-marker.txt` 保持 Run 2 的改写内容，Run 1 干净完成（`Completed`）。
#[tokio::test]
async fn s13_before_tool_call_pause_with_disk_drift_records_refused_tool_and_completes_without_trace_gap()
 {
    let fx = fx().await;
    let run1 = fx.start("durio-fake:two-file-writes");

    // 等待第 1 次写入完成且第 2 次模型请求（held-gated-write）抵达假上游。
    for _ in 0..400 {
        if fx.upstream_requests().await >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(fx.upstream_requests().await, 2);
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("first-effect.txt")).unwrap(),
        "FIRST_AGENT_EFFECT\n"
    );

    // 模型流在途期间暂停，再放行让模型返回 `call_synthetic_held-gated-write` 并在 `beforeToolCall` 停驻。
    let pause_id = pausing(fx.pause(&run1.id));
    fx.still_pausing(&run1.id).await;
    while fx.upstream.release().await == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let paused = fx.until_paused(&run1.id).await;
    assert!(
        matches!(
            paused,
            RunPause::Paused {
                lease_released_at: Some(_),
                lease_hold_reason: None,
                resuming: false,
                ..
            }
        ),
        "S1.3 beforeToolCall pause must settle ChangeBatch #1 and release WriteLease: {paused:?}"
    );
    let paused_detail = fx.manager.run_detail(&run1.id).unwrap().unwrap();
    assert_eq!(paused_detail.change_batches.len(), 1);
    assert_eq!(
        paused_detail.change_batches[0].state,
        durio_protocol::app::ChangeBatchState::Released
    );
    assert_eq!(
        paused_detail.tool_calls.len(),
        1,
        "held-gated-write must NOT be dispatched while paused at beforeToolCall"
    );

    // 同 Workspace 启动 Run 2（git-file-observation），验证 WriteLease 已释放并改写 durio-marker.txt。
    let RunAcceptance::Accepted { run: run2, .. } = fx
        .manager
        .start_run(&new_turn(
            &fx.workspace_id,
            "durio-fake:git-file-observation",
            &key(),
        ))
        .unwrap()
    else {
        panic!("Run 2 must acquire released WriteLease immediately");
    };
    let run2_detail = fx.finished(&run2.id).await;
    assert_eq!(run2_detail.run.status, RunStatus::Completed);
    assert_eq!(
        run2_detail.run.output.as_deref(),
        Some("SYNTHETIC_GIT_EDIT_DONE")
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
        "DURIO_WORKSPACE_EDITED\n"
    );

    // 恢复 Run 1：必须把未执行的旧工具调用忠实记入 core.db，零 trace_gap、零 HTTP 503 并完成 Run 1。
    assert_eq!(
        fx.resume(&run1.id, &pause_id).outcome,
        RunControlOutcome::Applied
    );
    let detail = fx.finished(&run1.id).await;
    assert_eq!(
        detail.run.status,
        RunStatus::Completed,
        "S1.3 resumed Run 1 must complete cleanly without HTTP 503 / trace_gap: status={:?}, trace_gap={:?}",
        detail.run.status,
        detail.run.trace_gap
    );
    assert_eq!(detail.run.trace_gap, None);
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_GATED_WRITE_DONE")
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
        "DURIO_WORKSPACE_EDITED\n",
        "stale pre-pause write must NOT overwrite Run 2's edit"
    );
    assert_eq!(
        detail.tool_calls.len(),
        2,
        "pre-pause refused tool call must be durably recorded in core.db: {:?}",
        detail.tool_calls
    );
    let refused_tool = &detail.tool_calls[1];
    assert_eq!(
        refused_tool.model_call_id,
        "call_synthetic_held-gated-write"
    );
    assert!(
        matches!(
            &refused_tool.state,
            ToolCallState::NotStarted { detail }
                if detail.contains("[durio 暂停恢复磁盘核对]") && detail.contains("durio-marker.txt")
        ),
        "refused tool call must be NotStarted with replanNote detail: {refused_tool:?}"
    );
    assert!(
        refused_tool.result_request_id.is_some(),
        "Model Request #3 must link to the durably recorded NotStarted tool call: {refused_tool:?}"
    );
    assert_eq!(
        detail.change_batches.len(),
        1,
        "refusing stale pre-pause write must NOT open ChangeBatch #2: {:?}",
        detail.change_batches
    );
    fx.shutdown().await;
}

/// 票 172（S1.3 扩展边界矩阵）：
/// 1. 单助手轮次并行多工具 `[write, edit, bash]` 在 `beforeToolCall` 暂停 + 磁盘漂移：全部三项均以 `NotStarted(replanNote)`
///    落库且零磁盘副作用、零提前建批次；重规划后的新 `write` 正常执行并原地升级裸 `WriteLease` 打开全新 `ChangeBatch #2`；
/// 2. `beforeToolCall` 暂停 + **无磁盘漂移**（`replanNote = None`）：恢复后 `held-gated-write` 正常落盘并开 `ChangeBatch #2`；
/// 3. `OUTSIDE_WRITE` 在 `beforeToolCall` 暂停 + 磁盘漂移：拒绝前绝不登记或复用审批（`approvals.is_empty()`），零副作用完成。
#[tokio::test]
async fn before_tool_call_multi_tool_pause_drift_records_all_refused_and_opens_new_batch_on_replan()
{
    // ── (1) 多工具 [write, edit, bash] 暂停漂移 + 重规划后新写入开 ChangeBatch #2 ──
    {
        let fx = fx().await;
        let run1 = fx.start("durio-fake:pause-multi-tool-replan");
        for _ in 0..400 {
            if fx.upstream_requests().await >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(fx.upstream_requests().await, 2);

        let pause_id = pausing(fx.pause(&run1.id));
        while fx.upstream.release().await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        fx.until_paused(&run1.id).await;

        // 暂停期间由 Run 2 改写 durio-marker.txt 触发磁盘漂移。
        let RunAcceptance::Accepted { run: run2, .. } = fx
            .manager
            .start_run(&new_turn(
                &fx.workspace_id,
                "durio-fake:git-file-observation",
                &key(),
            ))
            .unwrap()
        else {
            panic!("Run 2 must acquire released WriteLease");
        };
        assert_eq!(fx.finished(&run2.id).await.run.status, RunStatus::Completed);
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "DURIO_WORKSPACE_EDITED\n"
        );

        assert_eq!(
            fx.resume(&run1.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        let detail = fx.finished(&run1.id).await;
        assert_eq!(
            detail.run.status,
            RunStatus::Completed,
            "multi-tool replan run must complete cleanly: status={:?}, trace_gap={:?}",
            detail.run.status,
            detail.run.trace_gap
        );
        assert_eq!(detail.run.trace_gap, None);
        assert_eq!(
            detail.run.output.as_deref(),
            Some("SYNTHETIC_MULTI_REPLAN_DONE")
        );
        // 三个暂停前过期工具调用必须零副作用，且全部在 core.db 记为 NotStarted(replanNote)。
        assert!(!fx.workspace.join("stale-multi-write.txt").exists());
        assert!(!fx.workspace.join("stale-multi-bash.txt").exists());
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "DURIO_WORKSPACE_EDITED\n"
        );
        // 重规划后的新 write 必须成功落盘并打开全新 ChangeBatch #2。
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("replanned-fresh.txt")).unwrap(),
            "FRESH_AFTER_REPLAN\n"
        );
        assert_eq!(
            detail.tool_calls.len(),
            5,
            "expected 1 pre-pause write + 3 refused stale calls + 1 fresh post-replan write: {:?}",
            detail.tool_calls
        );
        for stale_id in [
            "call_synthetic_pause-multi-write",
            "call_synthetic_pause-multi-edit",
            "call_synthetic_pause-multi-bash",
        ] {
            let tc = detail
                .tool_calls
                .iter()
                .find(|t| t.model_call_id == stale_id)
                .unwrap_or_else(|| panic!("missing recorded stale tool call {stale_id}"));
            assert!(
                matches!(
                    &tc.state,
                    ToolCallState::NotStarted { detail }
                        if detail.contains("[durio 暂停恢复磁盘核对]")
                            && detail.contains("durio-marker.txt")
                ),
                "stale tool call {stale_id} must end as NotStarted with replanNote: {tc:?}"
            );
            assert!(
                tc.result_request_id.is_some(),
                "stale tool call {stale_id} must link to replan model request"
            );
        }
        let fresh = detail
            .tool_calls
            .iter()
            .find(|t| t.model_call_id == "call_synthetic_pause-multi-tool-fresh")
            .expect("fresh post-replan write recorded");
        assert_eq!(
            fresh.state,
            ToolCallState::Exited {
                exit_code: 0,
                signal: None
            }
        );
        assert_eq!(
            detail.change_batches.len(),
            2,
            "post-replan write must lazily upgrade bare WriteLease into ChangeBatch #2: {:?}",
            detail.change_batches
        );
        assert_eq!(
            (detail.change_batches[0].seq, detail.change_batches[1].seq),
            (1, 2)
        );
        for batch in &detail.change_batches {
            assert_eq!(batch.state, durio_protocol::app::ChangeBatchState::Released);
        }
        fx.shutdown().await;
    }

    // ── (2) beforeToolCall 暂停且无磁盘漂移（replanNote = None）：恢复后正常执行并开 ChangeBatch #2 ──
    {
        let fx = fx().await;
        let run = fx.start("durio-fake:two-file-writes");
        for _ in 0..400 {
            if fx.upstream_requests().await >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let pause_id = pausing(fx.pause(&run.id));
        while fx.upstream.release().await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        fx.until_paused(&run.id).await;

        assert_eq!(
            fx.resume(&run.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        let detail = fx.finished(&run.id).await;
        assert_eq!(detail.run.status, RunStatus::Completed);
        assert_eq!(detail.run.trace_gap, None);
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "WRITTEN_BY_DURIO\n",
            "without disk drift, beforeToolCall-paused write must proceed normally after resume"
        );
        assert_eq!(detail.change_batches.len(), 2);
        assert_eq!(
            (detail.change_batches[0].seq, detail.change_batches[1].seq),
            (1, 2)
        );
        fx.shutdown().await;
    }

    // ── (3) OUTSIDE_WRITE 在 beforeToolCall 暂停 + 磁盘漂移：零审批弹窗、零命令执行、忠实落库完成 ──
    {
        let fx = fx().await;
        let outside = fx.outside();
        let run = fx.start_in(&outside, "durio-fake:outside-write-held");
        fx.model_streaming().await;

        let pause_id = pausing(fx.pause(&run.id));
        while fx.upstream.release().await == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        fx.until_paused(&run.id).await;

        // 暂停期间改写 workspace 内文件引发磁盘漂移。
        std::fs::write(
            outside.workspace.join("durio-marker.txt"),
            "CHANGED_BEFORE_OUTSIDE_TOOL\n",
        )
        .unwrap();

        assert_eq!(
            fx.resume(&run.id, &pause_id).outcome,
            RunControlOutcome::Applied
        );
        let detail = fx.finished(&run.id).await;
        assert_eq!(
            detail.run.status,
            RunStatus::Completed,
            "outside-write paused at beforeToolCall + drift must complete without trace_gap: {:?}",
            detail.run
        );
        assert_eq!(detail.run.trace_gap, None);
        assert_eq!(outside.written(), None);
        assert!(!outside.ran());
        assert!(
            detail.approvals.is_empty(),
            "stale pre-pause outside tool call must NOT create an approval prompt: {:?}",
            detail.approvals
        );
        let tool = fx.only_tool(&run.id);
        assert!(
            matches!(
                &tool.state,
                ToolCallState::NotStarted { detail }
                    if detail.contains("[durio 暂停恢复磁盘核对]")
            ),
            "stale outside tool call must be recorded as NotStarted with replanNote: {tool:?}"
        );
        fx.shutdown().await;
    }
}
