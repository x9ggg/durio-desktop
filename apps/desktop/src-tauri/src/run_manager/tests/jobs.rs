//! 票 66：把 Run 的开发服务器接管为 Background Job。服务由 Agent 经 `dev_server` 在一个停在模型调用上的 Run 里启动
//! （直接交给宿主的请求，提议已登记），服务是 Workspace 里的合成 `serve.pl`。
//!
//! - 接管只在原 Run 仍在执行时成立（临时授权到期前）：同一事务写下作业与它自己的授权，再把实例的监督归属改为作业；
//!   之后 Run 结束不再收束它。
//! - 未接管或接管记录失败时按原 Run 收束；核心库连停止请求也写不下时，Run 结束仍停止它的服务（票 10 第 137 行：
//!   收束已有活动在可用路径上仍要尝试），不留下只靠已到期临时授权存活的进程。

use durio_protocol::app::{AccessSource, GrantedAccess};
use durio_protocol::control::{AccessAction, ServiceRequest};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{InstanceOwner, ServiceState, TerminalAnswer, TerminalView};

use super::approvals::approve;
use super::services::{Asking, collected, serving};
use super::*;
use crate::test_support::{SERVE_PL, free_port};
use crate::write_lease::WriteScope;

/// 核心库写不下终端实例的停止请求（其余写入不受影响）。
const REFUSE_STOP_REQUESTS: &str = "CREATE TRIGGER refuse_stop_requests
    BEFORE UPDATE OF stop_requested_at ON terminal_instance
    BEGIN SELECT RAISE(ABORT, 'synthetic: the stop request cannot be written'); END;";

/// 等进程消失（一次停止的宽限、强制终止与余量之内）。
async fn gone(pid: u32) -> bool {
    for _ in 0..400 {
        if !alive(pid) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}

#[tokio::test]
async fn when_the_stop_of_a_runs_server_cannot_be_recorded_the_run_end_still_takes_it_down() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let started = asking.started(&run, port).await;
    let leader = started.instance.leader.expect("the server's leader");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test(REFUSE_STOP_REQUESTS);

    fx.manager.stop_run(&run.0).unwrap();

    assert!(
        gone(leader).await,
        "the run's server {leader} outlived its run on the run's expired grant"
    );
    assert!(!serving(port), "nothing serves {port} after the run");
    fx.shutdown().await;
}

/// 核心库写不下作业记录（其余写入不受影响）。
const REFUSE_JOBS: &str = "CREATE TRIGGER refuse_jobs BEFORE INSERT ON background_job
    BEGIN SELECT RAISE(ABORT, 'synthetic: the job cannot be written'); END;";

impl Fx {
    /// 以 SQL 为该 Workspace 保存一条读取规则（不经审批流程）。
    fn read_rule(&self, workspace_id: &str, path: &std::path::Path) {
        self.store.lock().unwrap().inject_failure_for_test(&format!(
            "PRAGMA foreign_keys = OFF;
             INSERT INTO workspace_rule (workspace_id, path, action, purpose, approval_id, saved_at)
             VALUES ('{workspace_id}', '{}', 'read', 'synthetic', 'synthetic-approval', 0);
             INSERT INTO workspace_rule_set (workspace_id, version) VALUES ('{workspace_id}', 1)
             ON CONFLICT (workspace_id) DO UPDATE SET version = version + 1;
             PRAGMA foreign_keys = ON;",
            path.display()
        ));
    }

    /// 此刻宿主记下的这个实例（经终端的读取路径，含待重启的核对）。
    fn instance(&self, instance_id: &str) -> TerminalView {
        let session = self
            .store
            .lock()
            .unwrap()
            .terminal_instance(instance_id)
            .unwrap()
            .expect("the instance reads back")
            .view
            .session_id;
        self.terminals
            .list()
            .unwrap()
            .into_iter()
            .find(|t| t.session_id == session)
            .expect("the current workspace lists the session")
    }

    /// 等这个实例满足 `done`。
    async fn instance_until(
        &self,
        instance_id: &str,
        done: impl Fn(&TerminalView) -> bool,
    ) -> TerminalView {
        for _ in 0..600 {
            let view = self.instance(instance_id);
            if done(&view) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "the instance never got there: {:?}",
            self.instance(instance_id)
        );
    }

    /// 等 Run 本身记为结束（停在模型调用上的尝试不一定记下结局）。
    async fn run_ended(&self, run_id: &str) -> RunDetail {
        for _ in 0..600 {
            let detail = self.manager.run_detail(run_id).unwrap().unwrap();
            if !matches!(detail.run.status, RunStatus::Accepted | RunStatus::Running) {
                return detail;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the run {run_id} never ended");
    }

    /// 该 Workspace 的写入归属此刻是否被别人持有（短时间内取不到）。
    async fn write_held(&self, root: &std::path::Path) -> bool {
        let writes = self.manager.writes();
        let acquire = writes.acquire(WriteScope::new(root, None));
        tokio::time::timeout(Duration::from_millis(300), acquire)
            .await
            .is_err()
    }
}

fn job_of(view: &TerminalView) -> (String, String, Vec<GrantedAccess>) {
    match &view.instance.owner {
        InstanceOwner::Job {
            job_id,
            source_run_id,
            access,
            ..
        } => (job_id.clone(), source_run_id.clone(), access.clone()),
        other => panic!("not a background job: {other:?}"),
    }
}

/// 一个经批准（不是规则）监听 `port` 的 Run 服务，返回它与那次批准。
async fn approved_service(
    fx: &Fx,
    asking: &Asking<'_>,
    run: &(String, String),
    port: u16,
) -> (TerminalView, String) {
    let (tool, approval) = tokio::join!(asking.ask(run, Asking::start(port)), async {
        let approval = fx.approval_requested(&run.0, 1).await;
        fx.answer(&approval.id, approve());
        approval.id
    });
    assert!(
        matches!(tool.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{tool:?}"
    );
    let view = fx
        .run_service(&asking.outside.workspace_id, &run.0, |v| {
            v.instance.ended_at.is_none()
        })
        .await;
    (view, approval)
}

/// 验收 ①②：接管在原 Run 仍在执行时完成——作业自己的授权与实例启动时的边界相同，来源 Run 的批准改由作业授权；
/// Run 结束后服务仍以作业的身份运行、可在列表中重新找到、输出仍在、写入归属仍由它持有，不把 Run 的结束当作服务
/// 已停止；之后撤销那次已到期的 Run 批准不影响作业；授权扩大后显示待重启；用户停止它时按登记的实例收束。
#[tokio::test]
async fn a_kept_server_becomes_a_background_job_with_its_own_grant_and_outlives_its_run() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    let run = asking.live_run().await;
    let (service, approval) = approved_service(&fx, &asking, &run, port).await;
    let instance_id = service.instance.instance_id.clone();

    let kept = fx
        .manager
        .keep_service(&instance_id)
        .expect("kept as a job");

    let (job_id, source, access) = job_of(&kept);
    assert_eq!(source, run.0, "the job names the run it came from");
    let exception = format!("localhost:{port}");
    assert_eq!(
        access,
        [GrantedAccess {
            path: exception,
            action: AccessAction::Listen,
            source: AccessSource::Job {
                job_id: job_id.clone()
            },
        }],
        "the run's temporary approval is replaced by the job's own grant"
    );
    let record = fx
        .store
        .lock()
        .unwrap()
        .terminal_instance(&instance_id)
        .unwrap()
        .unwrap();
    let jobs = fx.store.lock().unwrap().background_jobs_for_test();
    assert_eq!(
        jobs,
        [(job_id.clone(), instance_id.clone(), record.grant.clone())],
        "the job's grant is the instance's actual boundary"
    );
    assert_eq!(record.grant.listen, [port]);

    fx.manager.stop_run(&run.0).unwrap();
    let ended = fx.run_ended(&run.0).await;
    assert!(
        matches!(ended.run.status, RunStatus::Aborted { .. }),
        "{ended:?}"
    );

    let after = fx.instance(&instance_id);
    assert_eq!(job_of(&after).0, job_id, "still the same job after its run");
    assert_eq!(
        after.instance.ended_at, None,
        "the run's end did not stop it"
    );
    assert_eq!(after.instance.stop_reason, None);
    assert!(serving(port), "the job still serves {port}");
    assert!(
        !fx.terminals.output(&instance_id).chunks.is_empty(),
        "its output is still there"
    );
    assert!(
        fx.write_held(&asking.outside.workspace).await,
        "the job keeps the write ownership its run held"
    );

    // 来源 Run 的批准已随 Run 到期；撤销它不触及作业自己的授权。
    let _ = fx.manager.revoke_approval(&approval);
    assert_eq!(fx.instance(&instance_id).instance.stop_reason, None);

    // 授权扩大不进入运行中的作业：显示待重启（票 57）。
    assert!(!fx.instance(&instance_id).instance.restart_pending);
    fx.read_rule(&asking.outside.workspace_id, &asking.outside.dir);
    assert!(
        fx.instance(&instance_id).instance.restart_pending,
        "a widened grant waits for a restart of the running job"
    );

    assert_eq!(fx.terminals.stop(&instance_id), TerminalAnswer::Accepted);
    let stopped = fx.instance_until(&instance_id, collected).await;
    assert_eq!(
        stopped.instance.stop_reason.as_deref(),
        Some("用户请求停止")
    );
    assert!(!serving(port));
    assert!(
        !fx.write_held(&asking.outside.workspace).await,
        "the write ownership goes once the job is collected"
    );
    fx.shutdown().await;
}

/// 验收 ②：Run 正常完成也不当作服务已停止。Agent 经真实 Pi 与 `dev_server` 启动服务，Run 停在下一次模型调用上时
/// 用户把服务保留为作业；放行后 Run 完成，作业仍在服务，停止它要经作业自己的入口。
#[tokio::test]
async fn a_server_kept_while_its_run_works_on_keeps_serving_after_the_run_completes() {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), SERVE_PL).unwrap();
    let port = free_port();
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

    let kept = fx.manager.keep_service(&instance_id).expect("kept");
    let (job_id, source, _) = job_of(&kept);
    assert_eq!(source, run.id);
    while fx.upstream.release().await == 0 {
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{:?}", detail.run);
    assert_eq!(
        detail.run.output.as_deref(),
        Some("SYNTHETIC_DEV_SERVER_KEPT")
    );
    let after = fx.instance(&instance_id);
    assert_eq!(job_of(&after).0, job_id);
    assert_eq!(
        after.instance.ended_at, None,
        "the completed run did not stop it"
    );
    assert!(serving(port));
    assert_eq!(fx.terminals.stop(&instance_id), TerminalAnswer::Accepted);
    fx.instance_until(&instance_id, collected).await;
    assert!(!serving(port));
    fx.shutdown().await;
}

/// 验收 ⑤（重复接管）与接管和 Run 结束的先后：同一实例再次接管返回同一个作业、只登记一次；用户启动的终端不需要
/// 接管；Run 结束之后它的服务已按原 Run 收束，不能再接管。
#[tokio::test]
async fn a_server_is_kept_once_and_only_while_its_run_still_runs() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let (first, second) = (free_port(), free_port());
    asking.rule_for(first);
    asking.rule_for(second);
    let run = asking.live_run().await;
    let kept = started_on(&fx, &asking, &run, first).await;
    let late = started_on(&fx, &asking, &run, second).await;
    let id = |v: &TerminalView| v.instance.instance_id.clone();

    let once = fx.manager.keep_service(&id(&kept)).expect("kept");
    let twice = fx.manager.keep_service(&id(&kept)).expect("kept again");
    assert_eq!(job_of(&once).0, job_of(&twice).0, "the same job");
    assert_eq!(fx.store.lock().unwrap().background_jobs_for_test().len(), 1);

    let mine = fx
        .terminals
        .start(&durio_protocol::terminal::StartTerminal {
            command: "exec /bin/sleep 30".into(),
            mode: durio_protocol::terminal::TerminalMode::Pipes,
            service_port: None,
        })
        .await
        .unwrap();
    let refused = fx.manager.keep_service(&id(&mine));
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("用户")),
        "{refused:?}"
    );

    fx.manager.stop_run(&run.0).unwrap();
    fx.run_ended(&run.0).await;
    let collected_late = fx.instance_until(&id(&late), collected).await;
    assert_eq!(
        collected_late.instance.owner,
        InstanceOwner::Run {
            run_id: run.0.clone()
        }
    );
    let after = fx.manager.keep_service(&id(&late));
    assert!(after.is_err(), "{after:?}");
    assert!(!serving(second));
    assert!(serving(first), "the job kept before the run's end lives on");
    assert_eq!(fx.store.lock().unwrap().background_jobs_for_test().len(), 1);

    // Agent 的 dev_server 不再能停止或查看已接管的作业（它不再归属该 Run）。
    let run2 = asking.live_run().await;
    let stop = asking
        .ask(
            &run2,
            ServiceRequest::Stop {
                instance_id: id(&kept),
            },
        )
        .await;
    assert!(matches!(
        stop.state,
        ToolCallState::Exited { exit_code: 1, .. }
    ));
    assert!(serving(first));

    fx.terminals.stop(&id(&mine));
    fx.terminals.stop(&id(&kept));
    fx.instance_until(&id(&kept), collected).await;
    fx.manager.stop_run(&run2.0).unwrap();
    fx.shutdown().await;
}

/// 验收 ③：接管记录写不下时接管不成立，服务仍归属原 Run；该 Run 结束时按原 Run 收束——核心库此时连停止请求也写不
/// 下，也不留下只靠已到期临时授权存活的进程。
#[tokio::test]
async fn a_takeover_that_cannot_be_recorded_leaves_the_server_to_its_run_which_collects_it() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    let run = asking.live_run().await;
    let (service, _) = approved_service(&fx, &asking, &run, port).await;
    let instance_id = service.instance.instance_id.clone();
    let leader = service.instance.leader.expect("the server's leader");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test(REFUSE_JOBS);

    let refused = fx.manager.keep_service(&instance_id);

    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.contains("接管记录没能写下")),
        "{refused:?}"
    );
    assert_eq!(
        fx.instance(&instance_id).instance.owner,
        InstanceOwner::Run {
            run_id: run.0.clone()
        },
        "still the run's server"
    );
    assert!(
        fx.store
            .lock()
            .unwrap()
            .background_jobs_for_test()
            .is_empty()
    );
    assert!(serving(port));

    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test(REFUSE_STOP_REQUESTS);
    fx.manager.stop_run(&run.0).unwrap();
    assert!(gone(leader).await, "the server {leader} outlived its run");
    assert!(!serving(port));
    fx.shutdown().await;
}

/// 验收 ④：作业停止与授权撤销（删除它依赖的 Workspace 规则）都按登记的实例与进程组收束：组里的子进程一并结束，
/// 同一端口上别的地址的无关监听者照常服务。
#[tokio::test]
async fn stopping_a_job_or_removing_its_rule_collects_its_own_tree_and_spares_another_listener_on_the_port()
 {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let (stopped_port, revoked_port) = (free_port(), free_port());
    asking.rule_for(stopped_port);
    asking.rule_for(revoked_port);
    let run = asking.live_run().await;
    let mut jobs = Vec::new();
    for port in [stopped_port, revoked_port] {
        // 组长是 sh，服务是它的子进程（同一进程组）。
        let command = format!("/usr/bin/perl serve.pl 127.0.0.1 {port} & wait");
        let view = start_command(&fx, &asking, &run, port, command).await;
        jobs.push(
            fx.manager
                .keep_service(&view.instance.instance_id)
                .expect("kept"),
        );
    }
    fx.manager.stop_run(&run.0).unwrap();
    fx.run_ended(&run.0).await;
    // 无关的监听者：测试进程自己，在同一端口的 IPv6 loopback 上。
    let other =
        std::net::TcpListener::bind(("::1", stopped_port)).expect("::1 is free on that port");

    let first = jobs[0].instance.instance_id.clone();
    assert_eq!(fx.terminals.stop(&first), TerminalAnswer::Accepted);
    let stopped = fx.instance_until(&first, collected).await;
    let group = stopped.instance.leader.unwrap();
    assert!(
        durio_platform::running_members(&durio_platform::current(), group)
            .is_ok_and(|m| m.is_empty()),
        "the job's whole group is gone"
    );
    assert!(!serving(stopped_port));
    other.set_nonblocking(false).unwrap();
    let probe = std::thread::spawn(move || other.accept().map(drop));
    std::net::TcpStream::connect(("::1", stopped_port)).expect("the other listener still serves");
    probe.join().unwrap().unwrap();

    let second = jobs[1].instance.instance_id.clone();
    let exception = format!("localhost:{revoked_port}");
    let rule = job_of(&jobs[1])
        .2
        .iter()
        .find_map(|a| match a.source {
            AccessSource::Rule { rule_id, .. } if a.path == exception => Some(rule_id),
            _ => None,
        })
        .expect("the job depends on the listen rule for its port");
    fx.manager.remove_workspace_rule(rule).unwrap();
    fx.terminals.revoke_rule(rule);
    let revoked = fx.instance_until(&second, collected).await;
    assert_eq!(revoked.instance.stop_reason.as_deref(), Some("授权已撤销"));
    assert!(!serving(revoked_port));
    fx.shutdown().await;
}

/// 验收 ④：作业的进程组收束不确定时保留未决，写入归属一直持有。作业的执行监督器先停住、组长被强杀成为僵尸，再强杀
/// 监督器：组里的后台成员成为孤儿，宿主无法证明组号仍属于这个组，不误杀它；它消失之后才记为已收束、放开写入归属。
#[tokio::test]
async fn a_job_whose_tree_is_not_confirmed_gone_stays_pending_and_keeps_its_write_ownership() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let command = format!(
        r#"/usr/bin/perl -e 'open(F, ">orphan.pid"); print F $$; close F; sleep 60' & exec /usr/bin/perl serve.pl 127.0.0.1 {port}"#
    );
    let view = start_command(&fx, &asking, &run, port, command).await;
    let instance_id = view.instance.instance_id.clone();
    fx.manager.keep_service(&instance_id).expect("kept");
    fx.manager.stop_run(&run.0).unwrap();
    fx.run_ended(&run.0).await;
    let orphan = pid_in(&asking.outside.workspace, "orphan.pid").await;
    let leader = view.instance.leader.expect("the job's leader");
    let supervisor = fx
        .terminals
        .supervisor_pid_for_test(&instance_id)
        .expect("the job's own supervisor");

    signal(supervisor, "-STOP");
    signal(leader, "-KILL");
    assert!(zombie(leader).await);
    signal(supervisor, "-KILL");
    let pending = fx
        .instance_until(&instance_id, |v| v.instance.ended_at.is_some())
        .await;

    assert!(
        matches!(
            pending.instance.collection,
            Some(ProcessCollection::Pending { .. })
        ),
        "{pending:?}"
    );
    assert_eq!(job_of(&pending).1, run.0, "still the job");
    assert!(
        alive(orphan),
        "a process the host cannot vouch for is not killed"
    );
    assert!(
        fx.write_held(&asking.outside.workspace).await,
        "still held while unconfirmed"
    );

    signal(orphan, "-KILL");
    fx.instance_until(&instance_id, collected).await;
    assert!(!fx.write_held(&asking.outside.workspace).await);
    fx.shutdown().await;
}

/// 本 Run 经 `dev_server` 启动 `command`（监听 `port`），等它的实例开始运行。
async fn start_command(
    fx: &Fx,
    asking: &Asking<'_>,
    run: &(String, String),
    port: u16,
    command: String,
) -> TerminalView {
    let start = ServiceRequest::Start {
        command,
        port: std::num::NonZeroU16::new(port).unwrap(),
        purpose: "serve".into(),
    };
    let tool = asking.ask(run, start).await;
    assert!(
        matches!(tool.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{tool:?}: {}",
        asking.output(&tool).await
    );
    let owner = InstanceOwner::Run {
        run_id: run.0.clone(),
    };
    let record = fx
        .terminal_records(&asking.outside.workspace_id)
        .into_iter()
        .find(|r| {
            r.view.instance.owner == owner && r.service.as_ref().is_some_and(|s| s.port == port)
        })
        .expect("the run's server on that port");
    fx.instance_until(&record.view.instance.instance_id, |v| {
        v.instance.leader.is_some()
    })
    .await
}

/// 本 Run 在 `port` 上启动的合成服务。
async fn started_on(
    fx: &Fx,
    asking: &Asking<'_>,
    run: &(String, String),
    port: u16,
) -> TerminalView {
    let command = format!("exec /usr/bin/perl serve.pl 127.0.0.1 {port}");
    start_command(fx, asking, run, port, command).await
}

/// 接管的前提逐项成立才算来源 Run 仍在执行：在执行中、没有停止请求、没有缺口。停止请求与缺口在 Run 移出执行中
/// 之前就已生效（派发锁内），这段时间里同样不能接管——Run 的临时授权已在收束。
#[tokio::test]
async fn a_run_still_running_for_a_takeover_has_neither_a_stop_request_nor_a_gap() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let run = asking.live_run().await;

    assert_eq!(fx.manager.still_running(&run.0), Ok(()));
    assert!(fx.manager.still_running("no-such-run").is_err());
    let marked = |table: &Mutex<HashMap<String, String>>, on: bool| {
        let mut table = table.lock().unwrap();
        match on {
            true => drop(table.insert(run.0.clone(), "synthetic".into())),
            false => drop(table.remove(&run.0)),
        }
    };
    marked(&fx.manager.gate.stops, true);
    assert!(fx.manager.still_running(&run.0).is_err(), "a stop request");
    marked(&fx.manager.gate.stops, false);
    marked(&fx.manager.gate.gaps, true);
    assert!(fx.manager.still_running(&run.0).is_err(), "a gap");
    marked(&fx.manager.gate.gaps, false);
    assert_eq!(fx.manager.still_running(&run.0), Ok(()));
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;
}
