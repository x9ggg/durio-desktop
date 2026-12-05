//! 票 65 方案 A：Agent 经宿主内置工具 `dev_server` 在 Run 内启动开发服务器。端到端用真实 Pi 与假上游（假上游提出
//! `dev_server` 调用），停止、查看与撤销用直接交给宿主的请求（提议已登记）。服务是 Workspace 里的合成 `serve.pl`。
//!
//! - 监听例外按端口走越界审批（票 57）：不默认授予；批准只放行这一个端口，期限到 Run 结束；可保存为 Workspace 规则。
//! - 启动在就绪、失败或期限到达时返回实例身份与实际地址（或原因），服务继续运行，归属该 Run，持有该 Run 的写入归属。
//! - Run 结束且未被接管时按原 Run 收束（收束未确认时写入归属保持，见终端的用例）。停止与查看只作用于本 Run 的实例。

use durio_protocol::app::{
    AccessSource, ApprovalAnswer, ApprovalResource, GrantedAccess, ToolCallView,
};
use durio_protocol::control::{AccessAction, ServiceRequest};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{InstanceOwner, TerminalState, TerminalView};

use super::approvals::{Outside, approve};
use super::*;
use crate::store::TerminalRecord;
use crate::test_support::{SERVE_PL, free_port};

impl Fx {
    /// 以 SQL 为该 Workspace 保存一条该端口的监听规则（不经审批流程）。
    pub(super) fn listen_rule(&self, workspace_id: &str, port: u16) {
        self.store.lock().unwrap().inject_failure_for_test(&format!(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             VALUES ('{workspace_id}', 'localhost:{port}', 'listen', 'synthetic', 'synthetic-approval', 0);
             INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{workspace_id}', 1)
             ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1;
             PRAGMA foreign_keys = ON;"
        ));
    }

    /// 该 Workspace 里的终端记录（含 Agent 启动的服务实例）。
    pub(super) fn terminal_records(&self, workspace_id: &str) -> Vec<TerminalRecord> {
        self.store.lock().unwrap().terminals(workspace_id).unwrap()
    }

    /// 等该 Run 启动的服务实例满足 `done`。
    pub(super) async fn run_service(
        &self,
        workspace_id: &str,
        run_id: &str,
        done: impl Fn(&TerminalView) -> bool,
    ) -> TerminalView {
        let owner = InstanceOwner::Run {
            run_id: run_id.to_owned(),
        };
        for _ in 0..600 {
            let found = self
                .terminal_records(workspace_id)
                .into_iter()
                .find(|r| r.view.instance.owner == owner)
                .map(|r| {
                    self.terminals
                        .run_instance(&r.view.instance.instance_id, run_id)
                });
            if let Some(Ok(view)) = found.filter(|v| v.as_ref().is_ok_and(&done)) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the service of {run_id} never got there: {:?}",
            self.terminal_records(workspace_id)
        );
    }

    fn dev_server_call(&self, run_id: &str) -> ToolCallView {
        let detail = self.manager.run_detail(run_id).unwrap().unwrap();
        detail
            .tool_calls
            .into_iter()
            .find(|t| t.tool == "dev_server")
            .expect("a dev_server ToolCall")
    }
}

pub(super) fn collected(view: &TerminalView) -> bool {
    matches!(
        view.instance.collection,
        Some(ProcessCollection::Collected { .. })
    )
}

/// 端口上此刻有没有进程接受连接。
pub(super) fn serving(port: u16) -> bool {
    std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
}

#[tokio::test]
async fn an_agent_starts_a_dev_server_on_an_approved_port_and_the_run_end_collects_it() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), SERVE_PL).unwrap();
    let port = free_port();
    let run = fx.start(&format!("durio-fake:dev-server durio-port={port}"));

    let approval = fx.approval_requested(&run.id, 1).await;
    let exception = format!("localhost:{port}");
    assert_eq!(
        approval.resources,
        [ApprovalResource {
            requested: exception.clone(),
            resolved: exception.clone(),
            action: AccessAction::Listen,
        }],
        "the listen exception is asked for by port; it is not granted by default"
    );
    assert!(matches!(
        fx.answer(&approval.id, approve()),
        ApprovalAnswer::Applied { .. }
    ));
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_DEV_SERVER_READY")
    );
    let call = fx.dev_server_call(&run.id);
    assert!(
        matches!(call.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{call:?}"
    );
    let grant = call.grant.clone().expect("the instance's grant");
    assert_eq!(grant.listen, [port], "only the approved port");
    assert_eq!(
        call.access,
        [GrantedAccess {
            path: exception,
            action: AccessAction::Listen,
            source: AccessSource::Approval {
                approval_id: approval.id.clone()
            },
        }]
    );
    assert_eq!(
        detail.change_batches.len(),
        1,
        "the service took this run's write ownership"
    );
    // Pi 收到的结果：实例身份与实际地址，服务继续运行。
    let requests = fx.upstream.captured().await;
    let result = requests.last().unwrap()["toolResult"]["output"]
        .as_str()
        .unwrap()
        .to_owned();
    let service = fx.run_service(&fx.workspace_id, &run.id, collected).await;
    assert!(result.contains("已就绪"), "{result}");
    assert!(
        result.contains(&format!("http://127.0.0.1:{port}/")),
        "{result}"
    );
    assert!(result.contains(&service.instance.instance_id), "{result}");

    // Run 结束、没有被接管：按原 Run 收束。
    assert!(!service.pty, "the run's server runs through pipes");
    assert_eq!(service.service.as_ref().unwrap().port, port);
    assert_eq!(
        service.service.as_ref().unwrap().ready_address.as_deref(),
        Some(format!("127.0.0.1:{port}").as_str())
    );
    assert_eq!(service.instance.stop_reason.as_deref(), Some("Run 已结束"));
    assert!(matches!(
        service.instance.state,
        TerminalState::Exited { .. }
    ));
    assert!(!serving(port), "nothing serves the port after the run");
    // 宿主给界面的 Run 通知都指向这个 Run（启动服务之后的那次也是）。
    let events = fx.events.lock().unwrap().clone();
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, UiEvent::RunChanged(c) if c.run_id != run.id)),
        "a run notice named something else: {events:?}"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_listen_rule_saved_with_the_approval_lets_a_later_run_serve_the_same_port_without_asking()
{
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), SERVE_PL).unwrap();
    let port = free_port();
    let input = format!("durio-fake:dev-server durio-port={port}");
    let first = fx.start(&input);
    let approval = fx.approval_requested(&first.id, 1).await;
    fx.answer(
        &approval.id,
        ApprovalDecision::Approve { save_as_rule: true },
    );
    assert_eq!(
        fx.finished(&first.id).await.run.status,
        RunStatus::Completed
    );
    fx.run_service(&fx.workspace_id, &first.id, collected).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;

    let second = fx.start(&input);
    let detail = fx.finished(&second.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    assert!(
        detail.approvals.is_empty(),
        "the saved rule was revalidated"
    );
    let call = fx.dev_server_call(&second.id);
    assert!(
        matches!(
            call.access.as_slice(),
            [GrantedAccess {
                action: AccessAction::Listen,
                source: AccessSource::Rule { .. },
                ..
            }]
        ),
        "{:?}",
        call.access
    );
    fx.run_service(&fx.workspace_id, &second.id, collected)
        .await;
    fx.shutdown().await;
}

#[tokio::test]
async fn a_server_listening_beyond_loopback_is_reported_unconfirmed_to_the_agent_and_still_collected()
 {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), SERVE_PL).unwrap();
    let port = free_port();
    let run = fx.start(&format!("durio-fake:unready-dev-server durio-port={port}"));
    let approval = fx.approval_requested(&run.id, 1).await;
    fx.answer(&approval.id, approve());
    let detail = fx.finished(&run.id).await;

    let reply = detail.run.output.unwrap_or_default();
    assert!(reply.starts_with("SYNTHETIC_DEV_SERVER_RESULT"), "{reply}");
    assert!(reply.contains("未确认"), "{reply}");
    assert!(reply.contains("0.0.0.0"), "{reply}");
    let call = fx.dev_server_call(&run.id);
    assert!(
        matches!(call.state, ToolCallState::Exited { exit_code: 2, .. }),
        "{call:?}"
    );
    let service = fx.run_service(&fx.workspace_id, &run.id, collected).await;
    assert_eq!(service.service.unwrap().ready_address, None);
    fx.shutdown().await;
}

/// 直接交给宿主的 `dev_server` 请求（提议已登记）。
pub(super) struct Asking<'a> {
    fx: &'a Fx,
    pub(super) outside: Outside,
    next: std::sync::atomic::AtomicUsize,
}

impl<'a> Asking<'a> {
    pub(super) fn new(fx: &'a Fx) -> Self {
        Self::with(fx, fx.outside())
    }

    /// 另一个 Workspace（与 `fx` 的不重叠：两个 Run 的写入归属互不等待）。
    pub(super) fn elsewhere(fx: &'a Fx, dir: &std::path::Path) -> Self {
        let workspace = dir.canonicalize().unwrap();
        let workspace_id = fx
            .store
            .lock()
            .unwrap()
            .register_workspace(workspace.to_str().unwrap())
            .unwrap()
            .id;
        let outside = Outside {
            workspace_id,
            dir: workspace.join("unused"),
            workspace,
        };
        Self::with(fx, outside)
    }

    fn with(fx: &'a Fx, outside: Outside) -> Self {
        std::fs::write(outside.workspace.join("serve.pl"), SERVE_PL).unwrap();
        Self {
            fx,
            outside,
            next: Default::default(),
        }
    }

    pub(super) fn rule_for(&self, port: u16) {
        self.fx.listen_rule(&self.outside.workspace_id, port);
    }

    /// 一个停在模型调用上的 Run，返回它与那次模型调用。
    pub(super) async fn live_run(&self) -> (String, String) {
        self.fx.held_run(&self.outside).await
    }

    /// 交给宿主一次 `dev_server` 请求，等它的 ToolCall 有结局。
    pub(super) async fn ask(
        &self,
        run: &(String, String),
        request: ServiceRequest,
    ) -> ToolCallView {
        self.hand(run, |call_id, model_call_id| {
            self.fx
                .manager
                .service_request(&run.0, call_id, model_call_id, request)
        })
        .await
    }

    /// 交给宿主 `make` 给出的一次请求（提议已登记），等它的 ToolCall 有结局。
    pub(super) async fn hand(
        &self,
        (run_id, proposed_by): &(String, String),
        make: impl FnOnce(String, String) -> ToolRequest,
    ) -> ToolCallView {
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let model_call_id = format!("call_service_{n}");
        let call_id = format!("{model_call_id}|fc_service");
        self.fx.store.lock().unwrap().inject_failure_for_test(&format!(
            "INSERT INTO tool_call_proposal VALUES ('{run_id}', '{model_call_id}', '{proposed_by}')"
        ));
        self.fx
            .manager
            .receive_tool(make(call_id.clone(), model_call_id));
        for _ in 0..600 {
            let detail = self.fx.manager.run_detail(run_id).unwrap().unwrap();
            if let Some(tool) = detail
                .tool_calls
                .into_iter()
                .find(|t| t.provider_call_id == call_id)
                .filter(|t| !matches!(t.state, ToolCallState::Running))
            {
                return tool;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the dev_server call {call_id} never ended");
    }

    pub(super) async fn output(&self, tool: &ToolCallView) -> String {
        let records = self.fx.manager.tool_call_records(&tool.id).unwrap();
        records
            .output
            .unwrap_or_else(|| panic!("the call's output is absent: {tool:?}"))
    }

    pub(super) fn start(port: u16) -> ServiceRequest {
        ServiceRequest::Start {
            command: format!("exec /usr/bin/perl serve.pl 127.0.0.1 {port}"),
            port: std::num::NonZeroU16::new(port).unwrap(),
            purpose: "serve".into(),
        }
    }

    pub(super) async fn started(&self, run: &(String, String), port: u16) -> TerminalView {
        let tool = self.ask(run, Self::start(port)).await;
        // 失败说明不能再 panic：NotStarted 没有输出，原因只在状态的 detail 里。
        assert!(
            matches!(tool.state, ToolCallState::Exited { exit_code: 0, .. }),
            "state {:?}; output {:?}; {tool:?}",
            tool.state,
            self.fx
                .manager
                .tool_call_records(&tool.id)
                .map(|records| records.output)
        );
        self.fx
            .run_service(&self.outside.workspace_id, &run.0, |v| {
                v.instance.ended_at.is_none()
            })
            .await
    }
}

#[tokio::test]
async fn stop_and_status_reach_only_the_runs_own_server_and_the_workbench_cannot_restart_it() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let dir = tempfile::tempdir().unwrap();
    let there = Asking::elsewhere(&fx, dir.path());
    let (mine, theirs) = (free_port(), free_port());
    asking.rule_for(mine);
    there.rule_for(theirs);
    let run = asking.live_run().await;
    let other = there.live_run().await;
    let own = asking.started(&run, mine).await;
    let foreign = there.started(&other, theirs).await;
    let id = |v: &TerminalView| v.instance.instance_id.clone();

    let status = asking
        .ask(
            &run,
            ServiceRequest::Status {
                instance_id: id(&own),
            },
        )
        .await;
    assert!(matches!(
        status.state,
        ToolCallState::Exited { exit_code: 0, .. }
    ));
    let said = asking.output(&status).await;
    assert!(
        said.contains(&id(&own)) && said.contains("已就绪"),
        "{said}"
    );

    for request in [
        ServiceRequest::Status {
            instance_id: id(&foreign),
        },
        ServiceRequest::Stop {
            instance_id: id(&foreign),
        },
    ] {
        let refused = asking.ask(&run, request).await;
        assert!(matches!(
            refused.state,
            ToolCallState::Exited { exit_code: 1, .. }
        ));
        let said = asking.output(&refused).await;
        assert!(said.contains("不是本 Run 启动的"), "{said}");
    }
    assert!(serving(theirs), "the other run's server was not touched");
    let restart = fx.terminals.restart(&own.session_id, None).await;
    assert!(
        restart.as_ref().is_err_and(|e| e.contains("Run")),
        "{restart:?}"
    );

    let stop = asking
        .ask(
            &run,
            ServiceRequest::Stop {
                instance_id: id(&own),
            },
        )
        .await;
    assert!(matches!(
        stop.state,
        ToolCallState::Exited { exit_code: 0, .. }
    ));
    assert!(asking.output(&stop).await.contains("已停止"));
    let stopped = fx
        .run_service(&asking.outside.workspace_id, &run.0, collected)
        .await;
    assert_eq!(
        stopped.instance.stop_reason.as_deref(),
        Some("Agent 请求停止")
    );
    assert!(!serving(mine));
    assert!(serving(theirs));

    fx.manager.stop_run(&run.0).unwrap();
    fx.manager.stop_run(&other.0).unwrap();
    fx.run_service(&there.outside.workspace_id, &other.0, collected)
        .await;
    fx.shutdown().await;
}

#[tokio::test]
async fn revoking_the_listen_approval_stops_the_runs_server() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    // 本用例的诊断复现有独立硬截止；自然到期必须失败，不能被当作撤销收束。
    std::fs::write(asking.outside.workspace.join("serve.pl"), format!(
        "$SIG{{ALRM}} = sub {{ open my $f, '>', 'serve-deadline-expired'; print $f 'expired'; close $f; exit 91; }}; alarm 20;\n{SERVE_PL}"
    )).unwrap();
    let port = free_port();
    let run = asking.live_run().await;
    let start = {
        let asked = asking.ask(&run, Asking::start(port));
        let approving = async {
            let approval = fx.approval_requested(&run.0, 1).await;
            fx.answer(&approval.id, approve());
            approval.id
        };
        tokio::join!(asked, approving)
    };
    let start_output = asking.output(&start.0).await;
    assert!(
        matches!(start.0.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{:?}; output={start_output}",
        start.0
    );
    assert!(
        !asking
            .outside
            .workspace
            .join("serve-deadline-expired")
            .exists(),
        "fixture deadline is not readiness or collection"
    );
    assert!(serving(port));
    // 批准的是开发服务器实例的监听：同一 Run 的 shell 命令不因此得到监听。
    let shell = asking
        .hand(&run, |call_id, model_call_id| {
            shell(&run.0, call_id, model_call_id, "true", vec![])
        })
        .await;
    assert!(
        matches!(shell.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{shell:?}"
    );
    assert_eq!(shell.grant.unwrap().listen, Vec::<u16>::new());

    fx.manager.revoke_approval(&start.1).unwrap();

    let stopped = fx
        .run_service(&asking.outside.workspace_id, &run.0, collected)
        .await;
    assert_eq!(stopped.instance.stop_reason.as_deref(), Some("授权已撤销"));
    assert!(!serving(port));
    assert!(
        !asking
            .outside
            .workspace
            .join("serve-deadline-expired")
            .exists(),
        "fixture deadline is not revocation collection"
    );
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;
}

#[tokio::test]
async fn a_port_held_by_another_process_or_a_server_that_exits_early_is_reported_and_nothing_is_taken_over()
 {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let (held, early) = (free_port(), free_port());
    asking.rule_for(held);
    asking.rule_for(early);
    let unrelated = std::net::TcpListener::bind(("127.0.0.1", held)).unwrap();
    let run = asking.live_run().await;

    let taken = asking.ask(&run, Asking::start(held)).await;
    match &taken.state {
        ToolCallState::NotStarted { detail } => {
            assert!(detail.contains("已被其他进程占用"), "{detail}");
        }
        other => panic!("started on a held port: {other:?}"),
    }
    assert!(unrelated.local_addr().is_ok());
    assert!(serving(held), "the unrelated listener is untouched");

    let exits = ServiceRequest::Start {
        command: "echo SYNTHETIC_BOOT_ERROR >&2; exit 3".into(),
        port: std::num::NonZeroU16::new(early).unwrap(),
        purpose: "serve".into(),
    };
    let failed = asking.ask(&run, exits).await;
    assert!(
        matches!(failed.state, ToolCallState::Exited { exit_code: 1, .. }),
        "{failed:?}"
    );
    let said = asking.output(&failed).await;
    assert!(
        said.contains("失败") && said.contains("SYNTHETIC_BOOT_ERROR"),
        "{said}"
    );
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;
}

/// 核对期限到达时服务仍没有监听：启动以未确认返回（实例身份与原因），服务继续运行、归属本 Run，Run 结束时收束。
#[tokio::test]
async fn a_server_not_listening_by_the_deadline_is_reported_unconfirmed_and_keeps_running_for_the_run()
 {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let silent = ServiceRequest::Start {
        command: "exec /bin/sleep 30".into(),
        port: std::num::NonZeroU16::new(port).unwrap(),
        purpose: "serve".into(),
    };

    let tool = asking.ask(&run, silent).await;

    assert!(
        matches!(tool.state, ToolCallState::Exited { exit_code: 2, .. }),
        "{tool:?}"
    );
    let said = asking.output(&tool).await;
    let running = fx
        .run_service(&asking.outside.workspace_id, &run.0, |v| {
            v.instance.ended_at.is_none()
        })
        .await;
    assert!(
        said.contains("未确认就绪") && said.contains(&format!("没有在端口 {port} 上监听")),
        "{said}"
    );
    assert!(said.contains(&running.instance.instance_id), "{said}");
    assert!(matches!(running.instance.state, TerminalState::Running));
    fx.manager.stop_run(&run.0).unwrap();
    let stopped = fx
        .run_service(&asking.outside.workspace_id, &run.0, collected)
        .await;
    assert!(stopped.instance.stop_reason.is_some(), "{stopped:?}");
    fx.shutdown().await;
}

/// 服务实例已交出、等它有结论时它的记录读不出来（记录损坏；写入仍可用）：记录不可靠，按缺口停止本 Run，服务随 Run
/// 收束。
#[tokio::test]
async fn when_the_servers_record_cannot_be_read_while_waiting_the_run_stops_for_the_gap() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "INSERT INTO tool_call_proposal VALUES ('{}', 'call_gap', '{}')",
        run.0, run.1
    ));
    let silent = ServiceRequest::Start {
        command: "exec /bin/sleep 30".into(),
        port: std::num::NonZeroU16::new(port).unwrap(),
        purpose: "serve".into(),
    };
    fx.manager.receive_tool(fx.manager.service_request(
        &run.0,
        "call_gap|fc_gap".into(),
        "call_gap".into(),
        silent,
    ));
    let running = fx
        .run_service(&asking.outside.workspace_id, &run.0, |v| {
            v.instance.leader.is_some()
        })
        .await;
    fx.store.lock().unwrap().inject_failure_for_test(&format!(
        "UPDATE terminal_instance SET execution_grant = 'unreadable' WHERE id = '{}'",
        running.instance.instance_id
    ));

    // 缺口之后模型调用的尝试也不再记下结局（记录不可靠），所以只等 Run 本身结束。
    let mut ended = None;
    for _ in 0..600 {
        let detail = fx.manager.run_detail(&run.0).unwrap().unwrap();
        if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
            ended = Some(detail.run);
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    let ended = ended.expect("the run stopped");
    assert!(
        ended
            .trace_gap
            .as_deref()
            .is_some_and(|gap| gap.contains("终端记录")),
        "the run stopped for the gap: {ended:?}"
    );
    let leader = running.instance.leader.unwrap();
    for _ in 0..200 {
        if !alive(leader) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(!alive(leader), "the server went down with its run");
    fx.shutdown().await;
}

/// 监听例外只由 `dev_server` 的启动提出：shell 命令自己声明监听时不审批、不执行。
#[tokio::test]
async fn a_shell_command_that_declares_a_listen_exception_is_not_run() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let run = asking.live_run().await;
    let trace = asking.outside.workspace.join("listened.txt");
    let command = format!("echo ran > '{}'", trace.display());
    let listen = vec![durio_protocol::control::RequestedAccess {
        path: "localhost:4173".into(),
        action: AccessAction::Listen,
    }];
    let tool = asking
        .hand(&run, |call_id, model_call_id| {
            shell(&run.0, call_id, model_call_id, &command, listen)
        })
        .await;

    match tool.state {
        ToolCallState::NotStarted { detail } => {
            assert!(detail.contains("只能经 dev_server"), "{detail}");
        }
        other => panic!("ran: {other:?}"),
    }
    assert!(
        fx.manager
            .run_detail(&run.0)
            .unwrap()
            .unwrap()
            .approvals
            .is_empty()
    );
    assert!(!trace.exists());
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;
}

/// 一次 shell 命令的请求（提议已登记由调用方负责）。
pub(super) fn shell(
    run_id: &str,
    call_id: String,
    model_call_id: String,
    command: &str,
    access: Vec<durio_protocol::control::RequestedAccess>,
) -> ToolRequest {
    ToolRequest {
        run_id: run_id.to_owned(),
        call_id,
        model_call_id,
        tool: SHELL_TOOL,
        command: command.to_owned(),
        access,
        purpose: "serve".into(),
        file: None,
        service: None,
    }
}

/// Gateway 断开时 Run 随之结束：它的开发服务器同样按原 Run 收束。
#[tokio::test]
async fn when_the_gateway_is_lost_the_runs_server_is_taken_down_with_it() {
    let fx = fx().await;
    let (workspace_id, run, port) = {
        let asking = Asking::new(&fx);
        let port = free_port();
        asking.rule_for(port);
        let run = asking.live_run().await;
        asking.started(&run, port).await;
        (asking.outside.workspace_id.clone(), run, port)
    };
    assert!(serving(port));

    std::process::Command::new("/bin/kill")
        .args(["-9", &fx.gateway_pid().to_string()])
        .status()
        .unwrap();

    let stopped = fx.run_service(&workspace_id, &run.0, collected).await;
    assert_eq!(
        stopped.instance.stop_reason.as_deref(),
        Some("Gateway 已断开")
    );
    assert!(!serving(port));
    fx.shutdown().await;
}

/// 应用退出时 Run 仍在运行、它的开发服务器仍在服务：按 `Host::shutdown` 的顺序收束 Gateway、关闭执行监督器与
/// 终端实例，然后丢弃运行时（应用随即退出）。服务按原 Run 收束，不成为孤儿（票 65：不遗留隐藏后台进程）。
#[test]
fn a_runs_dev_server_still_running_when_the_app_quits_is_collected_not_orphaned() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (leader, port, fx) = runtime.block_on(async {
        let mut fx = fx().await;
        let (leader, port) = {
            let asking = Asking::new(&fx);
            let port = free_port();
            asking.rule_for(port);
            let run = asking.live_run().await;
            let started = asking.started(&run, port).await;
            (started.instance.leader.expect("the server's leader"), port)
        };
        assert!(serving(port));
        fx.stop_gateway().await;
        fx.manager.close_supervisors();
        fx.terminals.close().await;
        (leader, port, fx)
    });
    drop(runtime);
    let mut survived = true;
    for _ in 0..120 {
        if !alive(leader) {
            survived = false;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let still_serving = serving(port);
    // 仍在时由夹具按组长收回（`Fx` 的 `Drop`），不留孤儿。
    drop(fx);
    assert!(!survived, "the run's server {leader} outlived the host");
    assert!(
        !still_serving,
        "something still serves {port} after the quit"
    );
}
