//! 票 61：Pi 的编码工具经宿主执行。真实 Pi 经假上游提出 write／edit／read／ls／grep／find 与 bash；文件动作经 Pi 的
//! Operations 一步一步交给宿主，宿主以与 shell 命令同一条路径（登记、授权、写入保护、派发点、记录）交给本 Run 的
//! 执行监督器，在 Seatbelt 边界内执行。暂停、停止、撤销、过时审批与记录失败对每一步同样生效。

use std::os::unix::fs::OpenOptionsExt;

use durio_protocol::app::{
    ApprovalAnswer, ApprovalDecision, ApprovalState, BufferDraft, BufferGateEvent, FileVersion,
    GateChoice, LineEnding, RunPause, TextEncoding, ToolCallView,
};

use super::approvals::approve;
use super::pause::pausing;
use super::*;

const FIFO_CONTENT: &str = "DURIO_FIFO_CONTENT\n";

/// The first edit reply has reached the real Gateway, which is waiting for its Blob;
/// a different Run's actual read is still executing. A real disconnect must distinguish them.
#[tokio::test]
async fn git_effects_close_waiting_file_calls_without_replacing_an_inflight_read_after_gateway_loss()
 {
    close_waiting_file_calls(false).await;
    close_waiting_file_calls(true).await;
}

async fn close_waiting_file_calls(another_read: bool) {
    use futures_util::FutureExt;
    use std::io::Write;

    let fx = fx().await;
    let git = super::git_effects::repository(&fx);
    let held = fx.manager.hold_next_tool_result_for_test();
    let waiting = fx.start("durio-fake:git-file-observation");
    tokio::time::timeout(Duration::from_secs(10), held.reached())
        .await
        .expect("the real first edit step reached its recorded result");
    let edit = fx.tools_of(&waiting.id).remove(0);
    let blobs = fx
        .store
        .lock()
        .unwrap()
        .recorded_tool_output(&waiting.id, &edit.provider_call_id)
        .unwrap()
        .unwrap();
    assert_eq!(blobs.len(), 1, "only the completed first read is recorded");
    let path = fx.manager.blobs.path_for_test(&blobs[0]);
    let saved = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    mkfifo(&path);
    let outcome = std::panic::AssertUnwindSafe(async {
        held.release();
        // A FIFO writer can open only once the actual Gateway output request has reached
        // the host's Blob reader. The edit reply/hand-back therefore already happened.
        let output_writer = FifoWriter::when_read(&path).await;
        let inflight = if another_read {
            let fifo = fx.workspace.join("durio-fifo");
            mkfifo(&fifo);
            let run = fx.start("durio-fake:fifo-read");
            let writer = FifoWriter::when_read(&fifo).await;
            let call = fx.tools_of(&run.id).remove(0);
            Some((run, writer, call))
        } else {
            None
        };
        git.git_at(&fx.workspace, &["branch", "during-output-delivery"]);
        let status = fx
            .gateway
            .as_ref()
            .unwrap()
            .status()
            .borrow()
            .status
            .clone();
        let GatewayStatus::Connected { pid, .. } = status else {
            panic!("the owned real Gateway is connected");
        };
        assert_eq!(unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) }, 0);
        fx.finished(&waiting.id).await;
        let edit = fx.tools_of(&waiting.id).remove(0);
        assert!(
            matches!(edit.state, ToolCallState::NotStarted { .. }),
            "the waiting edit has no later step: {edit:?}"
        );
        let effect = serde_json::to_value(&edit).unwrap()["gitEffects"].clone();
        assert_eq!(
            effect["state"], "changed",
            "the waiting call must close its original Git window: {effect}"
        );
        assert_eq!(effect["effects"][0]["name"], "during-output-delivery");
        if let Some((run, writer, call)) = inflight {
            fx.finished(&run.id).await;
            let read = fx.tool_ended(&run.id, &call.id).await;
            assert!(
                matches!(
                    read.state,
                    ToolCallState::Exited {
                        signal: Some(_),
                        ..
                    }
                ),
                "the other Run's actual in-flight read keeps its real signal exit: {read:?}"
            );
            drop(writer);
        }
        assert_eq!(
            std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
            "DURIO_WORKSPACE_MARKER\n"
        );
        assert_eq!(
            fx.upstream.captured().await.len(),
            if another_read { 2 } else { 1 },
            "no proposal is repeated after the disconnect"
        );
        drop(output_writer);
    })
    .catch_unwind()
    .await;
    // Also release a possible blocked open on assertion failure before restoring the real Blob.
    if let Ok(mut unblock) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(&path)
    {
        let _ = unblock.write_all(&saved);
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&path, saved).unwrap();
    fx.shutdown().await;
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

/// 只读不写的另一端：命名管道的写入端，打开时读取方（`cat`）已在读它。
pub(super) struct FifoWriter(std::fs::File);

impl FifoWriter {
    /// 等读取方打开管道（此时文件动作已交给监督器、正在执行），并保持写入端打开：读取方一直等内容。
    pub(super) async fn when_read(path: &std::path::Path) -> Self {
        for _ in 0..400 {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(path);
            if let Ok(file) = opened {
                return Self(file);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("nobody ever read {}", path.display());
    }

    /// 写入内容并关闭：读取方读完结束。
    fn finish(mut self) {
        use std::io::Write;
        self.0.write_all(FIFO_CONTENT.as_bytes()).unwrap();
    }
}

pub(super) fn mkfifo(path: &std::path::Path) {
    let status = std::process::Command::new("/usr/bin/mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success());
}

impl Fx {
    fn tools_of(&self, run_id: &str) -> Vec<ToolCallView> {
        self.manager.run_detail(run_id).unwrap().unwrap().tool_calls
    }

    /// 等 UI 收到第一个宿主写入门控。
    pub(super) async fn gate_asked(&self) -> durio_protocol::app::BufferGateRequest {
        for _ in 0..400 {
            let asked = self.events.lock().unwrap().iter().find_map(|e| match e {
                UiEvent::BufferGate(BufferGateEvent::Asked { request }) => Some(request.clone()),
                _ => None,
            });
            if let Some(request) = asked {
                return request;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the host never asked about the unsaved buffer");
    }

    /// 为 Workspace 里的文件留下一份未保存缓冲的草稿（依据此刻的磁盘内容）。
    pub(super) fn leave_draft(&self, name: &str, text: &str) -> String {
        let target = self.workspace.join(name);
        let disk = std::fs::read(&target).unwrap();
        let sha = {
            use sha2::{Digest, Sha256};
            crate::blob_store::hex(&Sha256::digest(&disk))
        };
        let target = target.to_str().unwrap().to_owned();
        self.buffers
            .put_draft(&BufferDraft {
                workspace_id: self.workspace_id.clone(),
                path: name.to_owned(),
                target: target.clone(),
                base: FileVersion {
                    sha256: sha,
                    size: disk.len() as u64,
                },
                encoding: TextEncoding::Utf8,
                eol: LineEnding::Lf,
                text: text.to_owned(),
            })
            .unwrap();
        target
    }
}

#[path = "file_gate_record_failures.rs"]
mod gate_record_failures;

fn exited(tool: &ToolCallView) -> i32 {
    match tool.state {
        ToolCallState::Exited { exit_code, .. } => exit_code,
        ref other => panic!("{} {} exited: {other:?}", tool.tool, tool.command),
    }
}

/// 生成／修改／命令闭环：Pi 在受保护的非 Git Workspace 里写下一个文件、编辑它、读回、列目录、搜索、查找，再运行
/// 命令（命令找不到包管理器而非 0 退出）。每一步都是宿主登记、经监督器执行的 ToolCall，Pi 收到的是各自的实际
/// 结果；首次写入之前已有 Change Batch 的完整基线。
#[tokio::test]
async fn pi_builds_and_changes_a_small_project_through_the_host_and_goes_on_from_each_real_result()
{
    let fx = fx().await;

    let run = fx.start("durio-fake:files-project");
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_PROJECT_DONE"));
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("app/greet.js")).unwrap(),
        "export const greet = (name) => `Hi, ${name}!`;\n",
        "write created the file and edit changed it, both on disk"
    );
    let tools: Vec<(&str, &str)> = detail
        .tool_calls
        .iter()
        .map(|t| (t.tool.as_str(), t.command.as_str()))
        .collect();
    assert_eq!(
        tools,
        [
            ("write", "write app/greet.js"),
            ("edit", "edit app/greet.js"),
            ("read", "read app/greet.js"),
            ("ls", "ls app"),
            ("grep", "grep Hi in app"),
            ("find", "find *.js in ."),
            ("bash", "node app/greet.js; pnpm install"),
        ]
    );
    for tool in &detail.tool_calls {
        assert_eq!(tool.executor, "executionSupervisor", "{tool:?}");
        assert!(tool.supervisor_pid.is_some(), "{tool:?}");
        let grant = tool.grant.as_ref().expect("each step ran under a grant");
        assert!(
            grant
                .read_write
                .contains(&fx.workspace.to_str().unwrap().to_owned()),
            "{grant:?}"
        );
        assert!(tool.result_request_id.is_some(), "{tool:?}");
    }
    let codes: Vec<i32> = detail.tool_calls.iter().map(exited).collect();
    assert_eq!(codes, [0, 0, 0, 0, 0, 0, 127]);

    // 读取的完整结果是磁盘上的内容；模型看到的是 Pi 据此给出的结果。
    let read = fx.records(&detail.tool_calls[2].id);
    assert_eq!(
        read.output.as_deref(),
        Some("export const greet = (name) => `Hi, ${name}!`;\n")
    );
    assert!(read.model_view.unwrap().output.contains("Hi, ${name}!"));

    // 首次写入之前取得写入归属并捕获了基线：原有的标记文件在基线里，新文件不在。
    let [batch] = &detail.change_batches[..] else {
        panic!("one change batch for the run: {:?}", detail.change_batches);
    };
    let baseline = batch.baseline.as_ref().expect("the baseline was recorded");
    assert_eq!(baseline.gaps, [], "{baseline:?}");
    assert_eq!(
        baseline.files, 1,
        "only what was there before the first write"
    );

    // 每次模型发送都经中继并留有记录。
    let upstream = fx.upstream.captured().await;
    assert_eq!(upstream.len(), 8);
    assert_eq!(Fx::attempts(&detail).len(), 8);
    fx.shutdown().await;
}

/// 读取／编辑冲突：edit 读到文件之后、写回之前文件被改动；宿主不覆盖，Pi 收到冲突的实际结果。
#[tokio::test]
async fn an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict() {
    let fx = fx().await;
    let marker = fx.workspace.join("durio-marker.txt");
    let steps = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = steps.clone();
    let changed = marker.clone();
    assert!(
        fx.manager
            .authorized_seam
            .set(Box::new(move |_key| {
                // 第二步（写回）交出之前，用户在别处改了这个文件。
                if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                    std::fs::write(&changed, "DURIO_WORKSPACE_MARKER\nUSER_LINE\n").unwrap();
                }
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:edit-conflict");
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_CONFLICT_SEEN")
    );
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        "DURIO_WORKSPACE_MARKER\nUSER_LINE\n",
        "the user's change is kept, nothing overwrote it"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("one edit: {:?}", detail.tool_calls);
    };
    assert_eq!(tool.tool, "edit");
    assert_ne!(exited(tool), 0, "the write was refused: {tool:?}");
    let output = fx.records(&tool.id).output.unwrap();
    assert!(output.contains("changed since it was read"), "{output}");
    assert_eq!(steps.load(std::sync::atomic::Ordering::SeqCst), 2);
    fx.shutdown().await;
}

/// edit 找不到要替换的文本：Pi 在写入之前放弃，宿主不写入、不取得写入归属，ToolCall 以未写入结束。
#[tokio::test]
async fn an_edit_pi_gives_up_on_writes_nothing_and_its_call_ends_unwritten() {
    let fx = fx().await;

    let run = fx.start("durio-fake:edit-unmatched");
    let detail = fx.finished(&run.id).await;

    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_UNMATCHED_SEEN")
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap(),
        "DURIO_WORKSPACE_MARKER\n"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("one edit: {:?}", detail.tool_calls);
    };
    match &tool.state {
        ToolCallState::NotStarted { detail } => {
            assert!(detail.contains("Could not find"), "{detail}")
        }
        other => panic!("the edit ended without a write: {other:?}"),
    }
    assert_eq!(detail.change_batches, [], "a read takes no write ownership");
    fx.shutdown().await;
}

/// Workspace 之外的文件：读取须经用户批准，批准的是解析出的那个文件；拒绝时不读。
#[tokio::test]
async fn a_read_outside_the_workspace_waits_for_approval_and_reads_only_once_approved() {
    let fx = fx().await;
    let outside = fx.outside();

    let run = fx.start_in(&outside, "durio-fake:read-outside");
    let approval = fx.approval_requested(&run.id, 1).await;
    let [resource] = &approval.resources[..] else {
        panic!("one resource: {approval:?}");
    };
    assert_eq!(
        resource.resolved,
        outside.dir.join("secret.txt").to_str().unwrap()
    );
    assert!(
        matches!(
            fx.answer(&approval.id, approve()),
            ApprovalAnswer::Applied { .. }
        ),
        "the pending approval applies"
    );
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_OUTSIDE_SEEN"));
    let tool = &detail.tool_calls[0];
    assert_eq!((tool.tool.as_str(), exited(tool)), ("read", 0));

    let denied = fx.start_in(&outside, "durio-fake:read-outside");
    let asked = fx.approval_requested(&denied.id, 1).await;
    fx.answer(&asked.id, ApprovalDecision::Deny);
    let detail = fx.finished(&denied.id).await;
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_OUTSIDE_REFUSED")
    );
    assert!(
        matches!(detail.tool_calls[0].state, ToolCallState::NotStarted { .. }),
        "{:?}",
        detail.tool_calls[0]
    );
    fx.shutdown().await;
}

/// 等审批的文件动作所属 Run 被停止：审批过时，迟到的批准不再交出它。
#[tokio::test]
async fn a_file_step_waiting_for_approval_goes_stale_when_its_run_stops() {
    let fx = fx().await;
    let outside = fx.outside();

    let run = fx.start_in(&outside, "durio-fake:read-outside");
    let approval = fx.approval_requested(&run.id, 1).await;
    fx.manager.stop_run(&run.id).unwrap();
    let detail = fx.finished(&run.id).await;
    let late = fx.answer(&approval.id, approve());

    assert!(
        matches!(
            fx.approval(&run.id, &approval.id).state,
            ApprovalState::Stale { .. }
        ),
        "{:?}",
        fx.approval(&run.id, &approval.id)
    );
    assert!(matches!(late, ApprovalAnswer::Refused { .. }), "{late:?}");
    assert!(
        matches!(detail.tool_calls[0].state, ToolCallState::NotStarted { .. }),
        "{:?}",
        detail.tool_calls[0]
    );
    fx.shutdown().await;
}

/// 停止一个在途的文件动作：先协作后强制，记下它的真实结局与宿主为何停止它；之后不再有模型请求。
#[tokio::test]
async fn stopping_a_run_mid_read_stops_the_step_and_keeps_its_real_end() {
    let fx = fx().await;
    let fifo = fx.workspace.join("durio-fifo");
    mkfifo(&fifo);

    let run = fx.start("durio-fake:fifo-read");
    let writer = FifoWriter::when_read(&fifo).await;
    fx.manager.stop_run(&run.id).unwrap();
    let detail = fx.finished(&run.id).await;
    drop(writer);

    let [tool] = &detail.tool_calls[..] else {
        panic!("one read: {:?}", detail.tool_calls);
    };
    assert_eq!(tool.tool, "read");
    assert!(
        matches!(
            tool.state,
            ToolCallState::Exited {
                signal: Some(_),
                ..
            }
        ),
        "the read was stopped and its real end kept: {tool:?}"
    );
    assert_eq!(tool.host_stop.as_deref(), Some("用户请求停止"));
    assert!(!matches!(detail.run.status, RunStatus::Completed));
    assert_eq!(
        detail.run.stop_request.as_ref().unwrap().reason,
        "用户请求停止"
    );
    assert_eq!(fx.upstream.captured().await.len(), 1, "nothing followed");
    fx.shutdown().await;
}

/// 暂停一个在途的文件动作：它照常结束、结果先记下，但不交还 Pi；继续之后才交还，Run 照常完成。
#[tokio::test]
async fn a_pause_during_a_read_keeps_its_recorded_result_back_until_resumed() {
    let fx = fx().await;
    let fifo = fx.workspace.join("durio-fifo");
    mkfifo(&fifo);

    let run = fx.start("durio-fake:fifo-read");
    let writer = FifoWriter::when_read(&fifo).await;
    let pause = pausing(fx.pause(&run.id));
    writer.finish();
    let paused = fx.until_paused(&run.id).await;
    let ended = fx.tools_of(&run.id);
    let before_resume = fx.upstream.captured().await.len();
    fx.resume(&run.id, &pause);
    let detail = fx.finished(&run.id).await;

    assert!(matches!(paused, RunPause::Paused { .. }));
    assert_eq!(
        exited(&ended[0]),
        0,
        "the read ended and was recorded while paused"
    );
    assert_eq!(
        before_resume, 1,
        "its result was not handed back while paused"
    );
    assert_eq!(detail.run.output.as_deref(), Some("SYNTHETIC_FIFO_READ"));
    fx.shutdown().await;
}

/// 撤销批准：依赖它的、在 Workspace 之外的在途读取被停止。
#[tokio::test]
async fn revoking_the_approval_stops_an_outside_read_in_flight() {
    let fx = fx().await;
    let outside = fx.outside();
    let fifo = outside.dir.join("fifo");
    mkfifo(&fifo);

    let run = fx.start_in(&outside, "durio-fake:outside-fifo");
    let approval = fx.approval_requested(&run.id, 1).await;
    fx.answer(&approval.id, approve());
    let writer = FifoWriter::when_read(&fifo).await;
    let revoked = fx.manager.revoke_approval(&approval.id).unwrap();
    let tool = fx.tool_ended(&run.id, &fx.only_tool(&run.id).id).await;
    drop(writer);

    assert!(
        matches!(&revoked, ApprovalAnswer::Applied { approval } if matches!(approval.state, ApprovalState::Revoked { .. })),
        "{revoked:?}"
    );
    assert!(
        matches!(
            tool.state,
            ToolCallState::Exited {
                signal: Some(_),
                ..
            }
        ),
        "{tool:?}"
    );
    assert!(
        tool.host_stop
            .as_deref()
            .unwrap_or_default()
            .contains("授权已撤销"),
        "{:?}",
        tool.host_stop
    );
    fx.shutdown().await;
}

/// 必要记录失败：写入已执行但结果记不下来，按缺口停止 Run；结果不交给 Pi，也不重新执行。
#[tokio::test]
async fn when_a_file_steps_result_cannot_be_recorded_it_never_reaches_pi_and_is_not_redone() {
    let fx = fx().await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_result BEFORE UPDATE OF state ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected tool result failure'); END",
    );

    let run = fx.start("durio-fake:files-project");
    let detail = fx.finished(&run.id).await;

    assert!(
        fx.workspace.join("app/greet.js").exists(),
        "the write ran once"
    );
    let [tool] = &detail.tool_calls[..] else {
        panic!("only the first step: {:?}", detail.tool_calls);
    };
    assert_eq!(tool.tool, "write");
    assert_eq!(tool.state, ToolCallState::Running, "no made-up result");
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .unwrap_or_default()
            .contains("injected tool result failure"),
        "{:?}",
        detail.run
    );
    assert_eq!(fx.upstream.captured().await.len(), 1, "nothing followed");
    fx.shutdown().await;
}

/// 受管写入要覆盖一个有未保存缓冲的文件：先登记并通知 UI，等用户选择（不超时）；等待期间该文件显示为 durio 正在
/// 修改。用户选择让 durio 先写后才写入，缓冲（草稿）保留待合并。
#[tokio::test]
async fn a_write_over_an_unsaved_buffer_waits_for_the_users_choice_and_the_file_shows_busy_meanwhile()
 {
    let fx = fx().await;
    let target = fx.leave_draft("durio-marker.txt", "MY_UNSAVED_TEXT\n");

    let run = fx.start("durio-fake:gated-write");
    let asked = fx.gate_asked().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let busy = fx.manager.busy_files(&fx.workspace_id);
    let untouched = std::fs::read_to_string(&target).unwrap();
    fx.buffers
        .answer(&asked.id, GateChoice::WriteFirst)
        .unwrap();
    let detail = fx.finished(&run.id).await;

    assert_eq!(asked.run_id.as_deref(), Some(run.id.as_str()));
    assert_eq!(asked.files[0].target, target);
    assert_eq!(busy, ["durio-marker.txt"]);
    assert_eq!(
        untouched, "DURIO_WORKSPACE_MARKER\n",
        "nothing written before the choice"
    );
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "WRITTEN_BY_DURIO\n"
    );
    assert_eq!(
        fx.manager.busy_files(&fx.workspace_id),
        Vec::<String>::new(),
        "not busy once the write has ended"
    );
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_GATED_WRITE_DONE")
    );
    fx.shutdown().await;
}

/// 迟到或重放的文件动作不再执行：已结束的 ToolCall 再来一次写入步，宿主回复它没有执行，文件不被再写。
#[tokio::test]
async fn a_file_step_that_arrives_after_its_call_ended_is_answered_but_never_run() {
    let fx = fx().await;
    let run = fx.start("durio-fake:gated-write");
    let detail = fx.finished(&run.id).await;
    let [tool] = &detail.tool_calls[..] else {
        panic!("one write: {:?}", detail.tool_calls);
    };
    let target = fx.workspace.join("durio-marker.txt");
    std::fs::write(&target, "USER_AFTER\n").unwrap();
    let late = |step: u32| {
        let step = super::super::files::FileStep {
            tool: durio_protocol::control::FileTool::Write,
            step,
            last: true,
            op: durio_protocol::control::FileOp::Write {
                path: target.to_str().unwrap().to_owned(),
                content: "LATE\n".into(),
            },
        };
        let call_id = tool.provider_call_id.clone();
        let request = fx
            .manager
            .file_request(&run.id, call_id, tool.model_call_id.clone(), step);
        fx.manager.receive_tool(request);
    };

    late(0);
    late(1);
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(std::fs::read_to_string(&target).unwrap(), "USER_AFTER\n");
    let after = fx.manager.run_detail(&run.id).unwrap().unwrap();
    assert_eq!(after.tool_calls.len(), 1);
    assert_eq!(after.tool_calls[0].state, tool.state);
    fx.shutdown().await;
}

impl Fx {
    /// 在 `outside` 的 Workspace 里让 Pi 读取 `path`，需要审批时按 `answer` 答复；返回模型收到的结果与是否问过用户。
    async fn read_seen_by_pi(
        &self,
        outside: &super::approvals::Outside,
        path: &std::path::Path,
        answer: Option<ApprovalDecision>,
    ) -> (String, bool) {
        let input = format!("durio-fake:read-path durio-path={}", path.display());
        let run = self.start_in(outside, &input);
        let asked = match answer {
            Some(decision) => {
                let approval = self.approval_requested(&run.id, 1).await;
                self.answer(&approval.id, decision);
                true
            }
            None => false,
        };
        let detail = self.finished(&run.id).await;
        let tool = &detail.tool_calls[0];
        let seen = self.records(&tool.id).model_view.unwrap().output;
        (seen, asked || !detail.approvals.is_empty())
    }
}

/// 票 08 范围边界：Workspace 之外的路径在用户批准之前，模型收到的结果不随那里是否存在文件而不同——禁区里的路径
/// 不经审批即被拒绝、措辞相同；其他位置都先问用户，拒绝后措辞相同。
#[tokio::test]
async fn whether_something_exists_outside_the_workspace_never_shows_in_what_pi_is_told() {
    let fx = fx().await;
    let outside = fx.outside();
    let in_zone = fx.data.join("durio-probe").join("probe.txt");
    let elsewhere = outside.dir.join("probe").join("probe.txt");

    let zone_absent = fx.read_seen_by_pi(&outside, &in_zone, None).await;
    let elsewhere_absent = fx
        .read_seen_by_pi(&outside, &elsewhere, Some(ApprovalDecision::Deny))
        .await;
    for path in [&in_zone, &elsewhere] {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "SYNTHETIC_PROBE\n").unwrap();
    }
    let zone_present = fx.read_seen_by_pi(&outside, &in_zone, None).await;
    let elsewhere_present = fx
        .read_seen_by_pi(&outside, &elsewhere, Some(ApprovalDecision::Deny))
        .await;

    assert_eq!(
        zone_present, zone_absent,
        "a protected zone looks the same either way"
    );
    assert!(
        !zone_present.1,
        "a protected zone is refused without asking"
    );
    assert_eq!(
        elsewhere_present, elsewhere_absent,
        "a denied read looks the same either way"
    );
    assert!(elsewhere_present.1);
    assert!(
        !zone_present.0.contains("SYNTHETIC_PROBE")
            && !elsewhere_present.0.contains("SYNTHETIC_PROBE")
    );
    fx.shutdown().await;
}

/// 假上游提出真正的 Pi 文件写入，宿主登记后由 Pause 扣在写入前。编辑发生在同一写入真正恢复之前。
#[tokio::test]
async fn an_in_flight_pi_write_asks_about_a_new_edit_before_the_first_draft() {
    use crate::test_support::editor_bridge::EditorBridge;
    use durio_protocol::app::OpenFile;

    let fx = fx().await;
    fx.buffers.bind_editor();
    let editor = fx.file_editor();
    let OpenFile::Opened { file } = editor.open("durio-marker.txt", false).unwrap() else {
        panic!("fixture INVALID: the workspace marker must open");
    };
    let mut frontend = EditorBridge::start(&fx.workspace_id, &file);
    let run = fx.start("durio-fake:held-gated-write");
    tokio::time::timeout(Duration::from_secs(10), async {
        while fx.upstream.captured().await.is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("fixture INVALID: actual first request did not reach the upstream");
    let pause = pausing(fx.pause(&run.id));
    assert_eq!(
        fx.upstream.release().await,
        1,
        "fixture INVALID: an actual model stream was held"
    );
    fx.until_paused(&run.id).await;
    // 票 172：Gateway 在 beforeToolCall 步边界先停住并回发 PausedAtBoundary，故暂停态尚未发起 FileOpRequested
    // （极窄竞态下已到宿主时亦未交出监督器）。
    let tools = fx.tools_of(&run.id);
    assert!(
        tools.len() <= 1,
        "at most one proposed write tool call: {tools:?}"
    );
    if let Some(held) = tools.first() {
        assert_eq!(
            (&*held.tool, held.supervisor_pid),
            ("write", None),
            "fixture INVALID: a real write was registered but not dispatched"
        );
    }
    frontend.edit_without_a_draft("JUST_TYPED\n").await;
    assert!(
        fx.buffers
            .recover(&fx.workspace_id, &editor)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fx.resume(&run.id, &pause).outcome,
        durio_protocol::app::RunControlOutcome::Applied
    );

    let observed = || {
        fx.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                UiEvent::BufferGate(event) => Some(event.clone()),
                _ => None,
            })
            .collect()
    };
    let asked = tokio::select! {
        gate = frontend.drive_gate(&fx.buffers, observed) => Some(gate),
        finished = fx.finished(&run.id) => {
            assert_eq!(finished.run.output.as_deref(), Some("SYNTHETIC_GATED_WRITE_DONE"), "fixture INVALID: Pi did not receive the file result");
            None
        }
    };
    let before_choice = std::fs::read_to_string(&file.target).unwrap();
    if let Some(request) = &asked {
        fx.buffers
            .answer(&request.id, GateChoice::WriteFirst)
            .unwrap();
        tokio::select! {
            next = frontend.drive_gate(&fx.buffers, observed) => panic!("the exact permitted model should not ask again: {next:?}"),
            _ = fx.finished(&run.id) => (),
        }
    }
    let after_choice = std::fs::read_to_string(&file.target).unwrap();
    frontend.close().await;
    fx.shutdown().await;

    assert_eq!(after_choice, "WRITTEN_BY_DURIO\n", "the real Pi tool wrote");
    let asked = asked.unwrap_or_else(|| {
        panic!("Pi wrote over an unsaved live buffer without asking: {before_choice:?}")
    });
    assert_eq!(asked.run_id.as_deref(), Some(run.id.as_str()));
    assert_eq!(
        asked.files,
        [durio_protocol::app::GateFile {
            target: file.target,
            base: file.version.sha256
        }]
    );
    assert_eq!(
        before_choice, "DURIO_WORKSPACE_MARKER\n",
        "the disk stayed intact before the user chose"
    );
}

const LATE_EDIT: &str = "EDITED_BEFORE_FINAL_HANDOFF\n";

fn real_gate_events(fx: &Fx) -> Vec<BufferGateEvent> {
    fx.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            UiEvent::BufferGate(event) => Some(event.clone()),
            _ => None,
        })
        .collect()
}

async fn actual_probe(fx: &Fx, index: usize) -> BufferGateEvent {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(event) = real_gate_events(fx)
                .into_iter()
                .filter(|e| matches!(e, BufferGateEvent::Probe { .. }))
                .nth(index)
            {
                return event;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("fixture INVALID: the real Pi write never reached its editor probe")
}

struct LateWrite {
    fx: Fx,
    editor: crate::editor::Editor,
    frontend: crate::test_support::editor_bridge::EditorBridge,
    file: durio_protocol::app::OpenedFile,
    run: RunSummary,
    supervisor: GatedSupervisor,
}

impl LateWrite {
    async fn at_supervisor_start() -> Self {
        use crate::test_support::editor_bridge::EditorBridge;
        use durio_protocol::app::{EditorProbeAnswer, OpenFile};

        let supervisor = GatedSupervisor::new();
        let fx = fx_supervised(
            Model::Fake,
            GatewayLaunch::development,
            supervisor.program(),
        )
        .await;
        fx.buffers.bind_editor();
        let editor = fx.file_editor();
        let OpenFile::Opened { file } = editor.open("durio-marker.txt", false).unwrap() else {
            panic!("fixture INVALID: the workspace marker must open");
        };
        let mut frontend = EditorBridge::start(&fx.workspace_id, &file);
        let run = fx.start("durio-fake:gated-write");
        let first = actual_probe(&fx, 0).await;
        assert_eq!(
            frontend.answer_probe(&fx.buffers, &first).await,
            EditorProbeAnswer::Checked { files: vec![] },
            "fixture INVALID: the first real reply is clean"
        );
        frontend.wait_for_release(&first).await;
        supervisor.started().await;
        Self {
            fx,
            editor,
            frontend,
            file,
            run,
            supervisor,
        }
    }

    async fn before_handoff(edit_before_release: bool) -> Self {
        let mut test = Self::at_supervisor_start().await;
        if edit_before_release {
            test.frontend.edit_without_a_draft(LATE_EDIT).await;
        }
        assert!(
            test.fx
                .buffers
                .recover(&test.fx.workspace_id, &test.editor)
                .unwrap()
                .is_empty()
        );
        test.supervisor.open();
        test
    }

    async fn ask(&mut self) -> Option<durio_protocol::app::BufferGateRequest> {
        let fx = &self.fx;
        tokio::select! {
            gate = self.frontend.drive_gate(&fx.buffers, || real_gate_events(fx)) => Some(gate),
            finished = fx.finished(&self.run.id) => {
                assert_eq!(finished.run.output.as_deref(), Some("SYNTHETIC_GATED_WRITE_DONE"), "fixture INVALID: Pi did not receive the real file result");
                None
            }
        }
    }

    async fn finished(&mut self) -> RunDetail {
        let fx = &self.fx;
        tokio::select! {
            next = self.frontend.drive_gate(&fx.buffers, || real_gate_events(fx)) => panic!("the exact permitted model should not ask again: {next:?}"),
            done = fx.finished(&self.run.id) => done,
        }
    }

    fn disk(&self) -> String {
        std::fs::read_to_string(&self.file.target).unwrap()
    }

    async fn shutdown(self) {
        self.frontend.close().await;
        self.fx.shutdown().await;
    }
}

#[tokio::test]
async fn a_pi_write_rechecks_an_edit_made_while_the_supervisor_starts() {
    let mut test = LateWrite::before_handoff(true).await;
    let asked = test.ask().await;
    let before_choice = test.disk();
    if let Some(request) = &asked {
        test.fx
            .buffers
            .answer(&request.id, GateChoice::WriteFirst)
            .unwrap();
        test.finished().await;
    }
    let after_choice = test.disk();
    let target = test.file.target.clone();
    test.shutdown().await;

    assert_eq!(
        before_choice, "DURIO_WORKSPACE_MARKER\n",
        "the early clean answer must not authorize the later dirty overwrite"
    );
    let asked = asked.expect("the actual write waits for a choice about the newly edited file");
    assert_eq!(asked.files[0].target, target);
    assert_eq!(after_choice, "WRITTEN_BY_DURIO\n");
}

#[tokio::test]
async fn a_late_save_and_continue_is_in_the_first_batch_baseline() {
    use durio_protocol::app::{SaveFile, SaveOutcome};
    use serde_json::json;

    let mut test = LateWrite::before_handoff(true).await;
    let asked = test
        .ask()
        .await
        .expect("the newer model requires the real gate");
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");
    let outgoing = test
        .frontend
        .invoke(json!({ "kind": "startSave", "fromGate": true }))
        .await;
    let request: SaveFile =
        serde_json::from_value(outgoing["outgoing"][0]["request"].clone()).unwrap();
    assert_eq!(request.decision.as_deref(), Some(asked.id.as_str()));
    assert_eq!(request.text, LATE_EDIT);
    let result = test.editor.save(&request).unwrap();
    assert!(matches!(result, SaveOutcome::Saved { .. }));
    assert_eq!(
        test.disk(),
        LATE_EDIT,
        "the actual user save preceded the Agent handoff"
    );
    let finished = test
        .frontend
        .invoke(json!({ "kind": "finishSave", "result": result }))
        .await;
    assert_eq!(finished["dirty"], false);
    assert_eq!(
        finished["outgoing"],
        json!([{ "kind":"answer", "id":asked.id, "choice":"save" }])
    );
    test.fx.buffers.answer(&asked.id, GateChoice::Save).unwrap();
    let detail = test.finished().await;
    assert_eq!(test.disk(), "WRITTEN_BY_DURIO\n");
    let [batch] = detail.change_batches.as_slice() else {
        panic!("one real first batch: {detail:?}")
    };
    assert_eq!(
        test.fx.baseline_file(batch, "durio-marker.txt").as_deref(),
        Some(LATE_EDIT.as_bytes())
    );
    test.shutdown().await;
}

#[tokio::test]
async fn a_stop_at_the_final_probe_never_seals_or_writes_the_new_batch() {
    let mut test = LateWrite::before_handoff(false).await;
    let final_probe = actual_probe(&test.fx, 1).await;
    let opened = test.fx.manager.run_detail(&test.run.id).unwrap().unwrap();
    assert_eq!(opened.change_batches.len(), 1);
    assert!(opened.change_batches[0].baseline.is_none());
    test.fx.manager.stop_run(&test.run.id).unwrap();
    test.frontend
        .answer_probe(&test.fx.buffers, &final_probe)
        .await;
    let detail = test.fx.finished(&test.run.id).await;
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");
    assert!(matches!(
        detail.tool_calls[0].state,
        ToolCallState::NotStarted { .. }
    ));
    let [batch] = detail.change_batches.as_slice() else {
        panic!("one prepared batch: {detail:?}")
    };
    assert_eq!(batch.id, opened.change_batches[0].id);
    assert_eq!(batch.state, durio_protocol::app::ChangeBatchState::Released);
    assert!(
        batch.baseline.is_none(),
        "no baseline was sealed for a never handed over writer"
    );
    test.frontend.wait_for_release(&final_probe).await;
    test.frontend
        .edit_without_a_draft("EDIT_AFTER_STOP\n")
        .await;
    test.shutdown().await;
}

fn hold_file_dispatch(
    fx: &Fx,
    run_id: &str,
) -> (
    tokio::sync::oneshot::Receiver<()>,
    std::sync::mpsc::Sender<()>,
) {
    let (reached, at_dispatch) = tokio::sync::oneshot::channel();
    let (release, proceed) = std::sync::mpsc::channel();
    let seam = std::sync::Mutex::new(Some((reached, proceed)));
    let run_id = run_id.to_owned();
    assert!(
        fx.manager
            .dispatch_checked
            .set(Box::new(move |key| {
                if key.0 == run_id
                    && let Some((reached, proceed)) = seam.lock().unwrap().take()
                {
                    reached.send(()).unwrap();
                    tokio::task::block_in_place(|| proceed.recv_timeout(Duration::from_secs(10)))
                        .expect("fixture INVALID: did not release the real dispatch");
                }
            }))
            .is_ok()
    );
    (at_dispatch, release)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clean_editor_handoff_orders_typing_after_the_pi_write() {
    use futures_util::FutureExt;

    let mut test = LateWrite::before_handoff(false).await;
    let final_probe = actual_probe(&test.fx, 1).await;
    let (at_dispatch, release) = hold_file_dispatch(&test.fx, &test.run.id);
    test.frontend
        .answer_probe(&test.fx.buffers, &final_probe)
        .await;
    tokio::time::timeout(Duration::from_secs(5), at_dispatch)
        .await
        .expect("fixture INVALID: the write did not reach actual dispatch")
        .unwrap();
    let during = test.frontend.type_text("TYPED_AT_DISPATCH\n").await;
    let buffers = test.fx.buffers.clone();
    let mut reconnecting = Box::pin(buffers.await_editor_writes());
    assert!(
        reconnecting.as_mut().now_or_never().is_none(),
        "a replacement editor cannot start while the old editor's handoff is still in use"
    );
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");
    release.send(()).unwrap();
    test.finished().await;
    tokio::time::timeout(Duration::from_secs(5), reconnecting)
        .await
        .expect("reconnecting must not keep editing blocked after the host write ends");
    let after = test.disk();
    test.frontend
        .edit_without_a_draft("TYPED_AFTER_WRITE\n")
        .await;
    test.shutdown().await;

    assert_eq!(after, "WRITTEN_BY_DURIO\n", "the real write completed");
    assert_eq!(
        during["text"], "DURIO_WORKSPACE_MARKER\n",
        "the actual editor accepted typing after its clean reply and before the unapproved overwrite"
    );
}

impl Fx {
    fn file_editor(&self) -> crate::editor::Editor {
        crate::editor::Editor::new(
            Arc::new(crate::workspace::Workbench::new(
                self.store.clone(),
                crate::workspace::ProtectedDirs::new(
                    &self.data.join("synthetic-account-home"),
                    &self.data,
                ),
            )),
            self.manager.writes(),
        )
    }
}

async fn save_as_from_editor(
    fx: &Fx,
    editor: &crate::editor::Editor,
    frontend: &mut crate::test_support::editor_bridge::EditorBridge,
    path: &str,
) -> serde_json::Value {
    let request = start_save_as(frontend, path).await;
    let result = editor.save_as(&request, &fx.buffers).unwrap();
    finish_save_as(fx, frontend, result).await
}

async fn start_save_as(
    frontend: &mut crate::test_support::editor_bridge::EditorBridge,
    path: &str,
) -> durio_protocol::app::SaveAs {
    let outgoing = frontend
        .invoke(serde_json::json!({ "kind": "startSaveAs", "path": path }))
        .await;
    serde_json::from_value(outgoing["outgoing"][0]["request"].clone()).unwrap()
}

async fn finish_save_as(
    fx: &Fx,
    frontend: &mut crate::test_support::editor_bridge::EditorBridge,
    result: durio_protocol::app::SaveAsOutcome,
) -> serde_json::Value {
    let returned = frontend
        .invoke(serde_json::json!({ "kind": "finishSaveAs", "result": result }))
        .await;
    if let Some(drop) = returned["outgoing"].as_array().unwrap().first() {
        assert_eq!(drop["kind"], "drop");
        fx.buffers
            .drop_draft(
                drop["workspaceId"].as_str().unwrap(),
                drop["target"].as_str().unwrap(),
            )
            .unwrap();
    }
    returned
}

async fn nested_save_as_draft(
    fx: &Fx,
    text: &str,
) -> (
    crate::editor::Editor,
    crate::test_support::editor_bridge::EditorBridge,
    durio_protocol::app::OpenedFile,
    String,
) {
    use crate::test_support::editor_bridge::EditorBridge;
    use durio_protocol::app::{CheckFile, OpenFile};
    use serde_json::json;

    let nested = fx.workspace.join("notes");
    std::fs::create_dir(&nested).unwrap();
    std::fs::write(nested.join("source.txt"), "ON_DISK\n").unwrap();
    let nested_id = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(nested.to_str().unwrap())
        .unwrap()
        .id;
    assert_ne!(nested_id, fx.workspace_id);

    let editor = fx.file_editor();
    let OpenFile::Opened { file } = editor.open("source.txt", false).unwrap() else {
        panic!("fixture INVALID: source must open in the nested Workspace");
    };
    let mut frontend = EditorBridge::start(&nested_id, &file);
    frontend.edit_without_a_draft(text).await;
    let flush = frontend.invoke(json!({ "kind": "flushDrafts" })).await;
    let draft: BufferDraft = serde_json::from_value(flush["outgoing"][0]["draft"].clone()).unwrap();
    fx.buffers.put_draft(&draft).unwrap();
    std::fs::write(&file.target, "EXTERNAL_EDIT\n").unwrap();
    let disk = editor.check(&CheckFile {
        path: file.path.clone(),
        target: file.target.clone(),
    });
    frontend
        .invoke(json!({ "kind": "diskChanged", "disk": disk }))
        .await;

    (editor, frontend, file, nested_id)
}

async fn restore_whole_file_batch(
    fx: &Fx,
    frontend: &mut crate::test_support::editor_bridge::EditorBridge,
    batch_id: &str,
) -> durio_protocol::app::RestoreOutcome {
    use durio_protocol::app::{AcceptScope, ConflictChoice, RestoreChanges};

    let writes = fx.manager.writes();
    let settled = writes.acquire(crate::write_lease::WriteScope::new(&fx.workspace, None));
    drop(
        tokio::time::timeout(Duration::from_secs(5), settled)
            .await
            .expect("fixture INVALID: the actual batch result must settle before Restore"),
    );
    let restore = crate::restore::Restore::new(
        fx.store.clone(),
        fx.manager.blobs.clone(),
        fx.buffers.clone(),
        writes,
    );
    let request = RestoreChanges {
        batch_id: batch_id.to_owned(),
        scope: AcceptScope::Batch,
        paths: vec![],
        on_conflict: ConflictChoice::HoldBatch,
    };
    tokio::select! {
        result = restore.restore(&request) => result.unwrap(),
        gate = frontend.drive_gate(&fx.buffers, || real_gate_events(fx)) => {
            panic!("fixture INVALID: restored targets were already saved: {gate:?}")
        },
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_as_in_an_overlapping_workspace_is_complete_in_the_first_pi_baseline_and_survives_restore()
 {
    use durio_protocol::app::{EditorProbeAnswer, RestoreOutcome, RestoreState, SaveAsOutcome};

    const USER_TEXT: &str = "USER_SAVED_IN_NESTED_WORKSPACE\n";
    let fx = fx().await;
    fx.buffers.bind_editor();
    let (editor, mut frontend, file, nested_id) = nested_save_as_draft(&fx, USER_TEXT).await;
    let editor = Arc::new(editor);

    let (created, at_create) = tokio::sync::oneshot::channel();
    let (publish, publish_allowed) = std::sync::mpsc::channel();
    let save_gate = Mutex::new(Some((created, publish_allowed)));
    assert!(
        editor
            .save_as_created
            .set(Box::new(move |path| {
                let (created, allowed) = save_gate.lock().unwrap().take().unwrap();
                created
                    .send(std::fs::metadata(path).unwrap().len())
                    .unwrap();
                allowed
                    .recv_timeout(Duration::from_secs(20))
                    .expect("fixture INVALID: Save As was not released");
            }))
            .is_ok()
    );
    let (captured, mut at_capture) = tokio::sync::oneshot::channel();
    let (handoff, handoff_allowed) = std::sync::mpsc::channel();
    let capture_gate = Mutex::new(Some((captured, handoff_allowed)));
    assert!(
        fx.manager
            .file_baseline_captured
            .set(Box::new(move |_| {
                let (captured, allowed) = capture_gate.lock().unwrap().take().unwrap();
                captured.send(()).unwrap();
                tokio::task::block_in_place(|| allowed.recv_timeout(Duration::from_secs(20)))
                    .expect("fixture INVALID: the actual capture was not released");
            }))
            .is_ok()
    );
    let (waiting, at_wait) = tokio::sync::oneshot::channel();
    let waiting = Mutex::new(Some(waiting));
    assert!(
        fx.manager
            .writes()
            .capture_waiting_for_publication
            .set(Box::new(move || {
                if let Some(waiting) = waiting.lock().unwrap().take() {
                    waiting.send(()).unwrap();
                }
            }))
            .is_ok()
    );

    let request = start_save_as(&mut frontend, "saved.txt").await;
    let (saving_editor, buffers) = (editor.clone(), fx.buffers.clone());
    let save = tokio::task::spawn_blocking(move || saving_editor.save_as(&request, &buffers));
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), at_create)
            .await
            .expect("fixture INVALID: Save As did not create the real file")
            .unwrap(),
        0,
        "fixture INVALID: Save As must stop before writing the user bytes"
    );
    let held = fx.buffers.recover(&nested_id, &editor).unwrap();
    assert_eq!(held[0].target, file.target);

    let run = fx.start("durio-fake:gated-write");
    for index in 0..2 {
        assert_eq!(
            frontend
                .answer_probe(&fx.buffers, &actual_probe(&fx, index).await)
                .await,
            EditorProbeAnswer::Checked { files: vec![] }
        );
    }
    // 旧产品到达实际捕获，新产品先确认正等待已有发布。超时只判夹具无效。
    let already_captured = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            captured = &mut at_capture => { captured.unwrap(); true },
            waiting = at_wait => { waiting.unwrap(); false },
        }
    })
    .await
    .expect("fixture INVALID: Pi neither captured nor waited for Save As");

    publish.send(()).unwrap();
    let result = save.await.unwrap().unwrap();
    assert!(matches!(result, SaveAsOutcome::Saved { .. }), "{result:?}");
    let saved = finish_save_as(&fx, &mut frontend, result).await;
    assert_eq!(saved["dirty"], false);
    assert!(fx.buffers.recover(&nested_id, &editor).unwrap().is_empty());
    let user_file = fx.workspace.join("notes/saved.txt");
    assert_eq!(std::fs::read_to_string(&user_file).unwrap(), USER_TEXT);

    if !already_captured {
        tokio::time::timeout(Duration::from_secs(5), at_capture)
            .await
            .expect("the actual Pi capture should proceed after Save As")
            .unwrap();
    }
    handoff.send(()).unwrap();
    let detail = fx.finished(&run.id).await;
    let [batch] = detail.change_batches.as_slice() else {
        panic!("fixture INVALID: one actual Pi batch: {detail:?}");
    };
    let baseline = fx.baseline_file(batch, "notes/saved.txt");
    let agent_file = fx.workspace.join("durio-marker.txt");
    assert_eq!(
        std::fs::read_to_string(&agent_file).unwrap(),
        "WRITTEN_BY_DURIO\n"
    );

    let restored = restore_whole_file_batch(&fx, &mut frontend, &batch.id).await;
    let agent_after = std::fs::read_to_string(&agent_file).unwrap();
    let user_after = std::fs::read(&user_file).unwrap();
    frontend.close().await;
    fx.shutdown().await;

    assert!(
        matches!(restored, RestoreOutcome::Done { ref restore } if restore.state == RestoreState::Restored),
        "{restored:?}"
    );
    assert_eq!(agent_after, "DURIO_WORKSPACE_MARKER\n");
    assert_eq!(
        (baseline.as_deref(), user_after.as_slice()),
        (Some(USER_TEXT.as_bytes()), USER_TEXT.as_bytes()),
        "an unrelated Save As was adopted before Pi wrote, so its complete user bytes must be in the baseline and survive whole-batch Restore"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whole_batch_restore_preserves_an_unrelated_save_as_after_the_first_pi_capture() {
    use durio_protocol::app::{EditorProbeAnswer, RestoreOutcome, RestoreState};

    const USER_TEXT: &str = "USER_SAVED_AFTER_COMPLETE_CAPTURE\n";
    let fx = fx().await;
    fx.buffers.bind_editor();
    let (editor, mut frontend, _, nested_id) = nested_save_as_draft(&fx, USER_TEXT).await;
    let (captured, at_capture) = tokio::sync::oneshot::channel();
    let (release, proceed) = std::sync::mpsc::channel();
    let seam = Mutex::new(Some((captured, proceed)));
    assert!(
        fx.manager
            .file_baseline_captured
            .set(Box::new(move |capture| {
                let (captured, proceed) = seam.lock().unwrap().take().unwrap();
                assert!(
                    capture.complete(),
                    "fixture INVALID: the first capture must be complete"
                );
                captured.send(()).unwrap();
                tokio::task::block_in_place(|| proceed.recv_timeout(Duration::from_secs(20)))
                    .expect("fixture INVALID: the completed capture was not released");
            }))
            .is_ok()
    );

    let run = fx.start("durio-fake:gated-write");
    for index in 0..2 {
        assert_eq!(
            frontend
                .answer_probe(&fx.buffers, &actual_probe(&fx, index).await)
                .await,
            EditorProbeAnswer::Checked { files: vec![] }
        );
    }
    tokio::time::timeout(Duration::from_secs(5), at_capture)
        .await
        .expect("fixture INVALID: no completed first Pi capture")
        .unwrap();
    let user_file = fx.workspace.join("notes/saved.txt");
    let agent_file = fx.workspace.join("durio-marker.txt");
    assert!(!user_file.exists());
    assert_eq!(
        std::fs::read_to_string(&agent_file).unwrap(),
        "DURIO_WORKSPACE_MARKER\n"
    );
    let saved = save_as_from_editor(&fx, &editor, &mut frontend, "saved.txt").await;
    assert_eq!(saved["dirty"], false);
    assert_eq!(saved["text"], USER_TEXT);
    assert!(fx.buffers.recover(&nested_id, &editor).unwrap().is_empty());
    assert_eq!(std::fs::read_to_string(&user_file).unwrap(), USER_TEXT);

    release.send(()).unwrap();
    let detail = fx.finished(&run.id).await;
    let [batch] = detail.change_batches.as_slice() else {
        panic!("fixture INVALID: one actual Pi batch: {detail:?}");
    };
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_GATED_WRITE_DONE")
    );
    assert_eq!(
        std::fs::read_to_string(&agent_file).unwrap(),
        "WRITTEN_BY_DURIO\n"
    );

    let restored = restore_whole_file_batch(&fx, &mut frontend, &batch.id).await;
    let user_after = std::fs::read_to_string(&user_file).ok();
    let agent_after = std::fs::read_to_string(&agent_file).unwrap();
    frontend.close().await;
    fx.shutdown().await;

    assert_eq!(
        user_after.as_deref(),
        Some(USER_TEXT),
        "whole-batch Restore removed the completed Save As on the unrelated path: {restored:?}"
    );
    assert!(
        matches!(restored, RestoreOutcome::Done { restore } if restore.state == RestoreState::Restored)
    );
    assert_eq!(agent_after, "DURIO_WORKSPACE_MARKER\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn save_as_keeps_the_source_draft_while_the_real_pi_target_is_held() {
    use crate::test_support::editor_bridge::EditorBridge;
    use durio_protocol::app::{CheckFile, EditorProbeAnswer, OpenFile};
    use serde_json::json;

    let fx = fx().await;
    fx.buffers.bind_editor();
    let target = fx.workspace.join("durio-marker.txt");
    std::fs::rename(&target, fx.workspace.join("source.txt")).unwrap();
    std::os::unix::fs::symlink(".", fx.workspace.join("alias")).unwrap();
    let case_probe = fx.workspace.join("case-probe.txt");
    std::fs::write(&case_probe, []).unwrap();
    let case_aliases = fx.workspace.join("CASE-PROBE.txt").exists();
    std::fs::remove_file(&case_probe).unwrap();
    let editor = fx.file_editor();
    let OpenFile::Opened { file } = editor.open("source.txt", false).unwrap() else {
        panic!("fixture INVALID: source must open");
    };
    let mut frontend = EditorBridge::start(&fx.workspace_id, &file);
    frontend.edit_without_a_draft("USER_SAVE_AS\n").await;
    let flush = frontend.invoke(json!({ "kind": "flushDrafts" })).await;
    let draft: BufferDraft = serde_json::from_value(flush["outgoing"][0]["draft"].clone()).unwrap();
    fx.buffers.put_draft(&draft).unwrap();
    std::fs::write(&file.target, "EXTERNAL_EDIT\n").unwrap();
    let disk = editor.check(&CheckFile {
        path: file.path.clone(),
        target: file.target.clone(),
    });
    frontend
        .invoke(json!({ "kind": "diskChanged", "disk": disk }))
        .await;

    let run = fx.start("durio-fake:gated-write");
    let first = actual_probe(&fx, 0).await;
    assert_eq!(
        frontend.answer_probe(&fx.buffers, &first).await,
        EditorProbeAnswer::Checked { files: vec![] }
    );
    let final_probe = actual_probe(&fx, 1).await;
    let (at_dispatch, release) = hold_file_dispatch(&fx, &run.id);
    assert_eq!(
        frontend.answer_probe(&fx.buffers, &final_probe).await,
        EditorProbeAnswer::Checked { files: vec![] }
    );
    tokio::time::timeout(Duration::from_secs(5), at_dispatch)
        .await
        .expect("fixture INVALID: the write did not reach actual dispatch")
        .unwrap();
    assert!(
        !target.exists(),
        "fixture INVALID: the target started missing"
    );

    let blocked = save_as_from_editor(&fx, &editor, &mut frontend, "alias/durio-marker.txt").await;
    let disk_while_held = std::fs::read_to_string(&target).ok();
    let drafts_while_held = fx.buffers.recover(&fx.workspace_id, &editor).unwrap();
    let case_path = "alias/DURIO-MARKER.txt";
    let case_attempt = if case_aliases && blocked["dirty"] == true {
        let attempted = save_as_from_editor(&fx, &editor, &mut frontend, case_path).await;
        let disk = std::fs::read_to_string(&target).ok();
        let drafts = fx.buffers.recover(&fx.workspace_id, &editor).unwrap();
        Some((attempted, disk, drafts))
    } else {
        None
    };
    let unrelated = if blocked["dirty"] == true
        && case_attempt
            .as_ref()
            .is_none_or(|(attempted, _, _)| attempted["dirty"] == true)
    {
        let path = if case_aliases {
            "unrelated.txt"
        } else {
            case_path
        };
        let saved = save_as_from_editor(&fx, &editor, &mut frontend, path).await;
        Some((saved, std::fs::read_to_string(fx.workspace.join(path)).ok()))
    } else {
        None
    };
    release.send(()).unwrap();
    let detail = fx.finished(&run.id).await;
    let written = std::fs::read_to_string(&target).unwrap();
    frontend.close().await;
    fx.shutdown().await;

    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_GATED_WRITE_DONE")
    );
    assert_eq!(written, "WRITTEN_BY_DURIO\n", "the real Pi write completed");
    assert_eq!(
        blocked["dirty"],
        true,
        "Save As retired the only recoverable source while the clean Pi handoff was held: during={disk_while_held:?}, after={written:?}, drafts={}",
        drafts_while_held.len()
    );
    assert!(
        blocked["saveAsProblem"]
            .as_str()
            .unwrap()
            .contains("正在写入")
    );
    assert_eq!(blocked["text"], "USER_SAVE_AS\n");
    assert_eq!(disk_while_held, None);
    assert_eq!(drafts_while_held[0].target, file.target);
    if let Some((attempted, disk, drafts)) = case_attempt {
        assert_eq!(
            attempted["dirty"],
            true,
            "Save As retired the source through a case alias during the held Pi write: during={disk:?}, after={written:?}, drafts={}",
            drafts.len()
        );
        assert!(
            attempted["saveAsProblem"]
                .as_str()
                .unwrap()
                .contains("正在写入")
        );
        assert_eq!(
            disk, None,
            "no empty target is left after a refused Save As"
        );
        assert_eq!(drafts[0].target, file.target);
    }
    let (unrelated, disk) = unrelated.expect("a distinct target can be saved during the handoff");
    assert_eq!(unrelated["dirty"], false);
    assert_eq!(disk.as_deref(), Some("USER_SAVE_AS\n"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_removed_save_as_placeholder_cannot_be_sealed_as_the_first_pi_baseline() {
    use durio_protocol::app::EditorProbeAnswer;

    let fx = fx().await;
    let target = fx.workspace.join("durio-marker.txt");
    let alias = target
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .join("DURIO-MARKER.txt");
    if !alias.exists() {
        fx.shutdown().await;
        return; // 这两个名字在此卷上各有一个独立的目录项。
    }
    std::fs::remove_file(&target).unwrap();
    fx.buffers.bind_editor();
    let (reached, at_capture) = tokio::sync::oneshot::channel();
    let (release, proceed) = std::sync::mpsc::channel();
    let seam = std::sync::Mutex::new(Some((reached, proceed)));
    assert!(
        fx.manager
            .file_baseline_captured
            .set(Box::new(move |capture| {
                if let Some((reached, proceed)) = seam.lock().unwrap().take() {
                    let contains_placeholder = capture
                        .entries
                        .iter()
                        .any(|entry| entry.path == "DURIO-MARKER.txt");
                    reached.send(contains_placeholder).unwrap();
                    tokio::task::block_in_place(|| proceed.recv_timeout(Duration::from_secs(10)))
                        .expect("fixture INVALID: did not release the captured baseline");
                }
            }))
            .is_ok()
    );
    let clean = |event| {
        let BufferGateEvent::Probe { request } = event else {
            unreachable!()
        };
        fx.buffers
            .answer_probe(
                &request.id,
                &request.workspace_id,
                EditorProbeAnswer::Checked { files: vec![] },
            )
            .unwrap();
    };
    let run = fx.start("durio-fake:gated-write");
    clean(actual_probe(&fx, 0).await);
    let final_probe = actual_probe(&fx, 1).await;
    // 与另存宿主共用真实的保留和对象检查，只把空文件的两步分开以固定采集窗口。
    let reservation = fx
        .buffers
        .reserve_save_as(alias.display().to_string())
        .unwrap();
    let empty = std::fs::File::create_new(&alias).unwrap();
    let opened = rustix::fs::fstat(&empty).unwrap();
    clean(final_probe);
    assert!(
        tokio::time::timeout(Duration::from_secs(5), at_capture)
            .await
            .expect("fixture INVALID: Pi did not capture its first baseline")
            .unwrap(),
        "fixture INVALID: the actual first capture must include the empty alias"
    );
    assert!(reservation.conflicts_after_create(&opened));
    std::fs::remove_file(&alias).unwrap();
    drop(reservation);
    release.send(()).unwrap();
    let detail = fx.finished(&run.id).await;
    let remained_missing = !target.exists();
    fx.shutdown().await;

    assert!(
        matches!(&detail.tool_calls[0].state,
        ToolCallState::NotStarted { detail } if detail.contains("目标在写入准备期间曾被创建")),
        "the captured placeholder must invalidate the file handoff"
    );
    assert!(detail.change_batches[0].baseline.is_none());
    assert!(remained_missing);
}

#[tokio::test]
async fn a_save_during_supervisor_start_is_in_the_first_pi_write_baseline() {
    use durio_protocol::app::{EditorProbeAnswer, SaveFile, SaveOutcome};
    use serde_json::json;

    let mut test = LateWrite::at_supervisor_start().await;
    test.frontend
        .edit_without_a_draft("USER_SAVED_DURING_START\n")
        .await;
    let outgoing = test.frontend.invoke(json!({ "kind": "startSave" })).await;
    let request: SaveFile =
        serde_json::from_value(outgoing["outgoing"][0]["request"].clone()).unwrap();
    let result = test.editor.save(&request).unwrap();
    assert!(matches!(result, SaveOutcome::Saved { .. }));
    let saved = test
        .frontend
        .invoke(json!({ "kind": "finishSave", "result": result }))
        .await;
    assert_eq!(saved["dirty"], false);
    assert_eq!(test.disk(), "USER_SAVED_DURING_START\n");

    test.supervisor.open();
    let final_probe = actual_probe(&test.fx, 1).await;
    assert_eq!(
        test.frontend
            .answer_probe(&test.fx.buffers, &final_probe)
            .await,
        EditorProbeAnswer::Checked { files: vec![] }
    );
    let detail = test.finished().await;
    let [batch] = detail.change_batches.as_slice() else {
        panic!("fixture INVALID: expected the first real write batch");
    };
    let baseline = test.fx.baseline_file(batch, "durio-marker.txt");
    let written = test.disk();
    test.shutdown().await;

    assert_eq!(written, "WRITTEN_BY_DURIO\n", "the real Pi write completed");
    assert_eq!(
        baseline
            .as_deref()
            .map(std::str::from_utf8)
            .transpose()
            .unwrap(),
        Some("USER_SAVED_DURING_START\n"),
        "the first baseline must restore the user save accepted before the final clean handoff"
    );
}

#[tokio::test]
async fn an_actual_handoff_commit_failure_neither_seals_nor_sends_the_write() {
    let mut test = LateWrite::before_handoff(false).await;
    let final_probe = actual_probe(&test.fx, 1).await;
    test.fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TABLE test_handoff_parent (id INTEGER PRIMARY KEY);
         CREATE TABLE test_handoff_child (id INTEGER REFERENCES test_handoff_parent(id)
                                          DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER reject_file_handoff_commit AFTER UPDATE OF handed_over_at ON tool_call
         WHEN NEW.handed_over_at IS NOT NULL
         BEGIN INSERT INTO test_handoff_child VALUES (1); END;",
    );
    test.frontend
        .answer_probe(&test.fx.buffers, &final_probe)
        .await;
    let detail = test.fx.finished(&test.run.id).await;
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");
    assert!(matches!(
        detail.tool_calls[0].state,
        ToolCallState::NotStarted { .. }
    ));
    assert!(
        detail
            .run
            .trace_gap
            .as_deref()
            .unwrap()
            .contains("FOREIGN KEY constraint failed")
    );
    let [batch] = detail.change_batches.as_slice() else {
        panic!("one prepared batch: {detail:?}")
    };
    assert!(
        batch.baseline.is_none(),
        "the failed COMMIT rolled back the first checkpoint"
    );
    assert_eq!(batch.state, durio_protocol::app::ChangeBatchState::Released);
    test.frontend.wait_for_release(&final_probe).await;
    test.frontend
        .edit_without_a_draft("EDIT_AFTER_FAILED_COMMIT\n")
        .await;
    test.shutdown().await;
}

#[tokio::test]
async fn resuming_a_write_paused_at_its_final_probe_rechecks_the_new_edit() {
    let mut test = LateWrite::before_handoff(false).await;
    let final_probe = actual_probe(&test.fx, 1).await;
    let pause = pausing(test.fx.pause(&test.run.id));
    test.fx.until_paused(&test.run.id).await;
    test.frontend
        .answer_probe(&test.fx.buffers, &final_probe)
        .await;
    test.frontend.wait_for_release(&final_probe).await;
    // 等 Undispatched::Paused 回滚未封存批次、补记暂停释锁并重新停驻在 until_resumed 边界。
    let before = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let detail = test.fx.manager.run_detail(&test.run.id).unwrap().unwrap();
            let batch_released = detail
                .change_batches
                .first()
                .is_some_and(|b| b.state == durio_protocol::app::ChangeBatchState::Released);
            let lease_released = matches!(
                detail.run.pause.as_deref(),
                Some(durio_protocol::app::RunPause::Paused {
                    lease_released_at: Some(_),
                    lease_hold_reason: None,
                    ..
                })
            );
            if batch_released && lease_released {
                break detail;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|e| {
        let current = test.fx.manager.run_detail(&test.run.id);
        panic!("pausing before dispatch must roll back unsealed batch and release WriteLease: {e:?}, detail={current:?}")
    });
    assert!(before.change_batches[0].baseline.is_none());
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");

    test.frontend
        .edit_without_a_draft("AFTER_PAUSE_CHECK\n")
        .await;
    assert_eq!(
        test.fx.resume(&test.run.id, &pause).outcome,
        durio_protocol::app::RunControlOutcome::Applied
    );
    let gate = test
        .ask()
        .await
        .expect("the resume rechecks the new editor revision");
    assert_eq!(test.disk(), "DURIO_WORKSPACE_MARKER\n");
    test.fx
        .buffers
        .answer(&gate.id, GateChoice::WriteFirst)
        .unwrap();
    let detail = test.finished().await;
    let [rolled_back, applied] = detail.change_batches.as_slice() else {
        panic!(
            "expected pre-pause rolled-back unsealed batch and post-resume applied batch: {:?}",
            detail.change_batches
        )
    };
    assert_eq!(rolled_back.id, before.change_batches[0].id);
    assert!(rolled_back.baseline.is_none());
    assert_eq!(
        rolled_back.state,
        durio_protocol::app::ChangeBatchState::Released
    );
    assert!(applied.baseline.is_some());
    assert_eq!(
        applied.state,
        durio_protocol::app::ChangeBatchState::Released
    );
    assert_eq!(test.disk(), "WRITTEN_BY_DURIO\n");
    test.shutdown().await;
}

#[tokio::test]
async fn stopping_a_rechecked_second_write_preserves_the_existing_batch_and_first_effect() {
    use crate::test_support::editor_bridge::EditorBridge;
    use durio_protocol::app::{EditorProbeAnswer, OpenFile};

    let fx = fx().await;
    fx.buffers.bind_editor();
    let editor = fx.file_editor();
    let OpenFile::Opened { file } = editor.open("durio-marker.txt", false).unwrap() else {
        panic!("fixture INVALID: the workspace marker must open");
    };
    let mut frontend = EditorBridge::start(&fx.workspace_id, &file);
    let run = fx.start("durio-fake:two-file-writes");
    let first_events = || {
        real_gate_events(&fx)
            .into_iter()
            .filter(|event| match event {
                BufferGateEvent::Probe { request } => request
                    .targets
                    .iter()
                    .any(|target| target.ends_with("/first-effect.txt")),
                _ => true,
            })
            .collect()
    };
    tokio::select! {
        ask = frontend.drive_gate(&fx.buffers, first_events) => panic!("fixture INVALID: first write had no dirty target: {ask:?}"),
        held = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if fx.upstream.release().await == 1 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }) => held.expect("fixture INVALID: second actual write was not held after the first"),
    }
    let first = fx.manager.run_detail(&run.id).unwrap().unwrap();
    let [batch] = first.change_batches.as_slice() else {
        panic!("one batch after the actual first write")
    };
    let first_effect = fx.workspace.join("first-effect.txt");
    assert_eq!(
        std::fs::read_to_string(&first_effect).unwrap(),
        "FIRST_AGENT_EFFECT\n"
    );
    let first_probe = actual_probe(&fx, 2).await;
    let BufferGateEvent::Probe { request } = &first_probe else {
        unreachable!()
    };
    assert_eq!(
        request.targets.as_slice(),
        std::slice::from_ref(&file.target)
    );
    assert_eq!(
        frontend.answer_probe(&fx.buffers, &first_probe).await,
        EditorProbeAnswer::Checked { files: vec![] }
    );
    frontend.wait_for_release(&first_probe).await;
    frontend
        .edit_without_a_draft("NEW_DIRTY_BEFORE_SECOND_WRITE\n")
        .await;
    let gate = frontend
        .drive_gate(&fx.buffers, || real_gate_events(&fx))
        .await;
    assert_eq!(gate.files[0].target, file.target);
    fx.manager.stop_run(&run.id).unwrap();
    let detail = fx.finished(&run.id).await;
    assert_eq!(
        std::fs::read_to_string(&file.target).unwrap(),
        "DURIO_WORKSPACE_MARKER\n"
    );
    assert_eq!(
        std::fs::read_to_string(&first_effect).unwrap(),
        "FIRST_AGENT_EFFECT\n"
    );
    let [after] = detail.change_batches.as_slice() else {
        panic!("the earlier batch remains the only batch")
    };
    assert_eq!(after.id, batch.id);
    assert_eq!(after.baseline, batch.baseline);
    assert!(matches!(
        detail.tool_calls[1].state,
        ToolCallState::NotStarted { .. }
    ));
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let review = fx
                .store
                .lock()
                .unwrap()
                .review_batch(&batch.id)
                .unwrap()
                .unwrap();
            if let Some((checkpoint, _)) = review.result {
                let bytes = crate::baseline::file_content(
                    &fx.store,
                    &fx.manager.blobs,
                    &checkpoint,
                    "first-effect.txt",
                )
                .unwrap();
                assert_eq!(bytes.as_deref(), Some(b"FIRST_AGENT_EFFECT\n".as_slice()));
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the actual first effect remains in the original batch result");
    frontend.close().await;
    fx.shutdown().await;
}

#[tokio::test]
async fn a_stopped_pi_write_cannot_be_released_by_a_late_editor_probe_answer() {
    use durio_protocol::app::EditorProbeAnswer;

    let fx = fx().await;
    fx.buffers.bind_editor();
    let run = fx.start("durio-fake:gated-write");
    let request = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let found = fx
                .events
                .lock()
                .unwrap()
                .iter()
                .find_map(|event| match event {
                    UiEvent::BufferGate(BufferGateEvent::Probe { request }) => {
                        Some(request.clone())
                    }
                    _ => None,
                });
            if let Some(request) = found {
                return request;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("fixture INVALID: the real Pi write never reached the probe");
    let answer = EditorProbeAnswer::Checked { files: vec![] };
    assert!(
        fx.buffers
            .answer_probe(&request.id, "other-workspace", answer.clone())
            .is_err(),
        "a wrong-owner reply cannot release the real writer"
    );
    fx.manager.stop_run(&run.id).unwrap();
    let detail = fx.finished(&run.id).await;
    let released = fx
        .buffers
        .answer_probe(&request.id, &request.workspace_id, answer)
        .unwrap();
    assert!(
        released.has_changed().is_err(),
        "the stopped write no longer protects the editor"
    );
    let contents = std::fs::read_to_string(fx.workspace.join("durio-marker.txt")).unwrap();
    fx.shutdown().await;

    assert_eq!(contents, "DURIO_WORKSPACE_MARKER\n");
    assert!(
        detail.change_batches.is_empty(),
        "a late probe answer may not start write ownership"
    );
    assert!(matches!(
        detail.tool_calls[0].state,
        ToolCallState::NotStarted { .. }
    ));
}
