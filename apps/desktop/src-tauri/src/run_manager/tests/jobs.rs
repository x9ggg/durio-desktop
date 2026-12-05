//! 票 66：把 Run 的开发服务器接管为 Background Job。服务由 Agent 经 `dev_server` 在一个停在模型调用上的 Run 里启动
//! （直接交给宿主的请求，提议已登记），服务是 Workspace 里的合成 `serve.pl`。
//!
//! - 接管只在原 Run 仍在执行时成立（临时授权到期前）：同一事务写下作业与它自己的授权，再把实例的监督归属改为作业；
//!   之后 Run 结束不再收束它。
//! - 未接管或接管记录失败时按原 Run 收束；核心库连停止请求也写不下时，Run 结束仍停止它的服务（票 10 第 137 行：
//!   收束已有活动在可用路径上仍要尝试），不留下只靠已到期临时授权存活的进程。

use durio_protocol::app::{AccessSource, GrantedAccess, ToolCallView};
use durio_protocol::control::{AccessAction, ServiceRequest};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{InstanceOwner, ServiceState, TerminalAnswer, TerminalView};

use super::approvals::approve;
use super::services::{Asking, collected, serving};
use super::*;
use crate::test_support::{SERVE_PL, free_port};
use crate::write_lease::WriteScope;

/// 核心库写不下终端实例的停止请求（其余写入不受影响）。
pub(super) const REFUSE_STOP_REQUESTS: &str = "CREATE TRIGGER refuse_stop_requests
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
        } => (
            job_id.clone(),
            source_run_id.clone().unwrap_or_default(),
            access.clone(),
        ),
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
    (service_on(fx, asking, run, port).await, approval)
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
    // 先登记无关目录，再登记本 Run 的 Workspace（使其保持为当前 Workspace 供终端列表查询）。
    let other_dir = tempfile::tempdir().unwrap();
    let other_asking = Asking::elsewhere(&fx, other_dir.path());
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
            workspace_id: fx.workspace_id.clone(),
            command: "exec /bin/sleep 30".into(),
            mode: durio_protocol::terminal::TerminalMode::Pipes,
            service_port: None,
            read_only: None,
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
    // 因已接管的作业仍持有原目录写入归属，在新目录启动另一个 Run 验证跨 Run / 作业隔离。
    let run2 = other_asking.live_run().await;
    let stop = other_asking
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
    service_on(fx, asking, run, port).await
}

/// 本 Run 在 `port` 上的服务实例，等它的命令进程已启动。
async fn service_on(
    fx: &Fx,
    asking: &Asking<'_>,
    run: &(String, String),
    port: u16,
) -> TerminalView {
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

/// 裁定 Q3：撤销连带的停止（删除 Workspace 规则、撤销批准）在停止请求写不下时也照样执行并报告缺口，与 Run 结束
/// 一致：被撤销的授权不能让服务继续存活。
#[tokio::test]
async fn revoking_what_a_server_runs_on_stops_it_even_when_the_stop_cannot_be_recorded() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let (ruled, approved) = (free_port(), free_port());
    asking.rule_for(ruled);
    let run = asking.live_run().await;
    let by_rule = started_on(&fx, &asking, &run, ruled).await;
    let (by_approval, approval) = approved_service(&fx, &asking, &run, approved).await;
    let exception = format!("localhost:{ruled}");
    let rule = by_rule
        .instance
        .access
        .iter()
        .find_map(|a| match a.source {
            AccessSource::Rule { rule_id, .. } if a.path == exception => Some(rule_id),
            _ => None,
        })
        .expect("the server runs on the listen rule");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test(REFUSE_STOP_REQUESTS);

    fx.manager.remove_workspace_rule(rule).unwrap();
    let _ = fx.manager.revoke_approval(&approval);

    for (view, port) in [(&by_rule, ruled), (&by_approval, approved)] {
        let leader = view.instance.leader.expect("the server's leader");
        assert!(
            gone(leader).await,
            "the server {leader} outlived the revocation of what it ran on"
        );
        assert!(!serving(port));
    }
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;
}

// ---- 裁定 Q1：Agent 经 `dev_server keep` 请求保留，用户在审批卡片上批准后接管 ----

fn keep(instance_id: &str) -> ServiceRequest {
    ServiceRequest::Keep {
        instance_id: instance_id.to_owned(),
    }
}

/// 交给宿主一次 keep，同时等它的审批（第 `n` 个）出现并以 `decide` 答复；返回 ToolCall 与那次审批。
async fn keep_answered(
    fx: &Fx,
    asking: &Asking<'_>,
    run: &(String, String),
    instance_id: &str,
    n: usize,
    decide: impl FnOnce(&durio_protocol::app::ApprovalView),
) -> (ToolCallView, durio_protocol::app::ApprovalView) {
    tokio::join!(asking.ask(run, keep(instance_id)), async {
        let approval = fx.approval_requested(&run.0, n).await;
        decide(&approval);
        approval
    })
}

/// keep 的审批写明作业将持有的授权与占用；端口已由 Workspace 规则放行时仍要审批（保留的是作业授权，不是监听例外），
/// 也不能保存为规则。批准后同一接管入口成立：Run 结束后作业仍在服务；撤销这次批准即撤销作业的授权，作业随之停止。
#[tokio::test]
async fn an_agents_keep_is_approved_by_the_user_and_hands_the_server_over_as_a_job() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let server = started_on(&fx, &asking, &run, port).await;
    let instance_id = server.instance.instance_id.clone();
    assert!(
        fx.manager
            .run_detail(&run.0)
            .unwrap()
            .unwrap()
            .approvals
            .is_empty(),
        "the port itself needed no approval"
    );

    let (tool, approval) = keep_answered(&fx, &asking, &run, &instance_id, 1, |approval| {
        let saved = fx.manager.answer_approval(
            &approval.id,
            &durio_protocol::app::ApprovalDecision::Approve { save_as_rule: true },
        );
        assert!(
            saved.as_ref().is_err_and(|e| e.contains("规则")),
            "a keep is never saved as a rule: {saved:?}"
        );
        fx.answer(&approval.id, approve());
    })
    .await;

    let [resource] = &approval.resources[..] else {
        panic!("one resource: {:?}", approval.resources);
    };
    assert_eq!(resource.action, AccessAction::Keep);
    assert_eq!(resource.requested, instance_id);
    for said in [format!("localhost:{port}"), "写入归属".into()] {
        assert!(
            resource.resolved.contains(&said),
            "{said}: {}",
            resource.resolved
        );
    }
    assert!(
        matches!(tool.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{tool:?}"
    );
    let kept = fx.instance(&instance_id);
    let (job_id, source, _) = job_of(&kept);
    assert_eq!(source, run.0);
    assert!(asking.output(&tool).await.contains(&job_id));
    // 这次批准只是作业的授权：本 Run 之后的命令不因它获得任何东西。
    let later = asking
        .hand(&run, |call_id, model_call_id| {
            super::services::shell(&run.0, call_id, model_call_id, "true", vec![])
        })
        .await;
    assert!(
        later.access.iter().all(|a| a.action != AccessAction::Keep),
        "{:?}",
        later.access
    );

    fx.manager.stop_run(&run.0).unwrap();
    fx.run_ended(&run.0).await;
    assert!(serving(port), "the job outlives its run");
    assert_eq!(fx.instance(&instance_id).instance.ended_at, None);

    fx.manager.revoke_approval(&approval.id).unwrap();
    let revoked = fx.instance_until(&instance_id, collected).await;
    assert_eq!(revoked.instance.stop_reason.as_deref(), Some("授权已撤销"));
    assert!(!serving(port));
    fx.shutdown().await;
}

/// 已批准的接管若没能写下作业，重试须以自己的批准接管同一实例；撤销重试的批准会收束该作业。
#[tokio::test]
async fn revoking_the_approval_of_a_keep_retry_collects_its_job() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let server = started_on(&fx, &asking, &run, port).await;
    let instance_id = server.instance.instance_id;
    let leader = server.instance.leader.expect("the server's leader");
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test(REFUSE_JOBS);

    let (first, a) = keep_answered(&fx, &asking, &run, &instance_id, 1, |a| {
        fx.answer(&a.id, approve());
    })
    .await;
    assert_eq!(a.tool_call_id, first.id);
    assert!(
        matches!(first.state, ToolCallState::Exited { exit_code: 1, .. }),
        "{first:?}"
    );
    assert!(
        asking
            .output(&first)
            .await
            .contains("synthetic: the job cannot be written")
    );
    assert_eq!(
        fx.instance(&instance_id).instance.owner,
        InstanceOwner::Run {
            run_id: run.0.clone()
        }
    );
    assert!(serving(port));
    fx.store
        .lock()
        .unwrap()
        .inject_failure_for_test("DROP TRIGGER refuse_jobs");

    let (retry, b) = keep_answered(&fx, &asking, &run, &instance_id, 2, |b| {
        fx.answer(&b.id, approve());
    })
    .await;
    assert_ne!(a.id, b.id);
    assert_eq!(b.tool_call_id, retry.id);
    assert!(matches!(
        fx.approval(&run.0, &a.id).state,
        ApprovalState::Approved { .. }
    ));
    assert!(
        matches!(retry.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{retry:?}"
    );
    let kept = fx.instance(&instance_id);
    assert!(matches!(kept.instance.owner, InstanceOwner::Job { .. }));
    assert_eq!(kept.instance.leader, Some(leader));
    assert!(serving(port));

    let revoked = fx.manager.revoke_approval(&b.id).unwrap();
    assert!(matches!(
        revoked,
        ApprovalAnswer::Applied { approval } if matches!(approval.state, ApprovalState::Revoked { .. })
    ));
    let observed = fx.instance(&instance_id);
    let leader_alive = alive(leader);
    let listening = serving(port);
    if observed.instance.stop_reason.is_none() {
        // RED 时先正常清理，再断言撤销后的观测结果。
        let _ = fx.terminals.stop(&instance_id);
    }
    fx.instance_until(&instance_id, collected).await;
    assert!(!serving(port));
    fx.manager.stop_run(&run.0).unwrap();
    fx.shutdown().await;

    assert_eq!(
        observed.instance.stop_reason.as_deref(),
        Some("授权已撤销"),
        "revoking the retry's approval left job instance {instance_id} without a stop request; first approval {}, retry approval {}; original leader {leader} alive: {leader_alive}, listener on {port} accepting connections: {listening}",
        a.id,
        b.id
    );
}

/// 拒绝或审批超时：不接管，keep 以未执行结束，服务仍归属原 Run，Run 结束时随之收束。
#[tokio::test]
async fn a_denied_or_expired_keep_leaves_the_server_to_its_run() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let (denied, expired) = (free_port(), free_port());
    asking.rule_for(denied);
    asking.rule_for(expired);
    let run = asking.live_run().await;
    let first = started_on(&fx, &asking, &run, denied).await;
    let second = started_on(&fx, &asking, &run, expired).await;

    let (tool, _) = keep_answered(&fx, &asking, &run, &first.instance.instance_id, 1, |a| {
        fx.answer(&a.id, durio_protocol::app::ApprovalDecision::Deny);
    })
    .await;
    assert!(
        matches!(tool.state, ToolCallState::NotStarted { .. }),
        "{tool:?}"
    );
    *fx.manager.approval_ttl.lock().unwrap() = Duration::from_millis(300);
    let late = asking.ask(&run, keep(&second.instance.instance_id)).await;
    assert!(
        matches!(late.state, ToolCallState::NotStarted { .. }),
        "{late:?}"
    );
    for server in [&first, &second] {
        assert_eq!(
            fx.instance(&server.instance.instance_id).instance.owner,
            InstanceOwner::Run {
                run_id: run.0.clone()
            }
        );
    }
    assert!(
        fx.store
            .lock()
            .unwrap()
            .background_jobs_for_test()
            .is_empty()
    );

    fx.manager.stop_run(&run.0).unwrap();
    for (server, port) in [(&first, denied), (&second, expired)] {
        fx.instance_until(&server.instance.instance_id, collected)
            .await;
        assert!(!serving(port));
    }
    fx.shutdown().await;
}

/// 等审批期间 Run 被停止：审批失效、不接管，服务随 Run 收束。
#[tokio::test]
async fn a_keep_still_waiting_when_the_run_stops_hands_nothing_over() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let server = started_on(&fx, &asking, &run, port).await;
    let (tool, approval) =
        keep_answered(&fx, &asking, &run, &server.instance.instance_id, 1, |_| {
            fx.manager.stop_run(&run.0).unwrap();
        })
        .await;

    assert!(
        matches!(tool.state, ToolCallState::NotStarted { .. }),
        "{tool:?}"
    );
    assert!(
        matches!(
            fx.approval(&run.0, &approval.id).state,
            durio_protocol::app::ApprovalState::Stale { .. }
        ),
        "{:?}",
        fx.approval(&run.0, &approval.id)
    );
    // 之后迟到的批准不再生效。
    assert!(!matches!(
        fx.manager.answer_approval(&approval.id, &approve()),
        Ok(durio_protocol::app::ApprovalAnswer::Applied { .. })
    ));
    let collected_server = fx
        .instance_until(&server.instance.instance_id, collected)
        .await;
    assert!(matches!(
        collected_server.instance.owner,
        InstanceOwner::Run { .. }
    ));
    assert!(!serving(port));
    fx.shutdown().await;
}

/// 等审批期间 Gateway 断开：Run 随之结束，不接管，服务随 Run 收束。
#[tokio::test]
async fn a_keep_still_waiting_when_the_gateway_is_lost_hands_nothing_over() {
    let fx = fx().await;
    let asking = Asking::new(&fx);
    let port = free_port();
    asking.rule_for(port);
    let run = asking.live_run().await;
    let server = started_on(&fx, &asking, &run, port).await;
    let instance_id = server.instance.instance_id.clone();
    let asked = {
        let fx = &fx;
        let run = run.clone();
        let instance_id = instance_id.clone();
        async move {
            fx.store.lock().unwrap().inject_failure_for_test(&format!(
                "INSERT INTO tool_call_proposal VALUES ('{}', 'call_keep_lost', '{}')",
                run.0, run.1
            ));
            fx.manager.receive_tool(fx.manager.service_request(
                &run.0,
                "call_keep_lost|fc_keep".into(),
                "call_keep_lost".into(),
                keep(&instance_id),
            ));
        }
    };
    asked.await;
    fx.approval_requested(&run.0, 1).await;

    std::process::Command::new("/bin/kill")
        .args(["-9", &fx.gateway_pid().to_string()])
        .status()
        .unwrap();

    let ended = fx.instance_until(&instance_id, collected).await;
    assert_eq!(
        ended.instance.stop_reason.as_deref(),
        Some("Gateway 已断开")
    );
    assert!(matches!(ended.instance.owner, InstanceOwner::Run { .. }));
    assert!(
        fx.store
            .lock()
            .unwrap()
            .background_jobs_for_test()
            .is_empty()
    );
    assert!(!serving(port));
    fx.shutdown().await;
}

/// keep 只作用于本 Run 启动的实例：别的 Run 的实例与不存在的实例都不发起审批、以未执行结束。已保留的再 keep 返回同一
/// 个作业，不再审批。
#[tokio::test]
async fn keep_reaches_only_this_runs_servers_and_a_repeated_keep_returns_the_same_job() {
    let fx = fx().await;
    let dir = tempfile::tempdir().unwrap();
    let there = Asking::elsewhere(&fx, dir.path());
    // 本 Run 的 Workspace 最后登记，是当前 Workspace（终端列表读它）。
    let asking = Asking::new(&fx);
    let (mine, theirs) = (free_port(), free_port());
    asking.rule_for(mine);
    there.rule_for(theirs);
    let run = asking.live_run().await;
    let other = there.live_run().await;
    let own = started_on(&fx, &asking, &run, mine).await;
    let foreign = there.started(&other, theirs).await;

    for instance_id in [foreign.instance.instance_id.as_str(), "no-such-instance"] {
        let refused = asking.ask(&run, keep(instance_id)).await;
        match &refused.state {
            ToolCallState::NotStarted { detail } => {
                assert!(detail.contains("不是本 Run 启动的"), "{detail}");
            }
            other => panic!("{instance_id}: {other:?}"),
        }
    }
    assert!(
        fx.manager
            .run_detail(&run.0)
            .unwrap()
            .unwrap()
            .approvals
            .is_empty()
    );

    let own_id = own.instance.instance_id.clone();
    let (first, _) = keep_answered(&fx, &asking, &run, &own_id, 1, |a| {
        fx.answer(&a.id, approve());
    })
    .await;
    assert!(
        matches!(first.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{first:?}"
    );
    let job = job_of(&fx.instance(&own_id)).0;
    let again = asking.ask(&run, keep(&own_id)).await;
    assert!(
        matches!(again.state, ToolCallState::Exited { exit_code: 0, .. }),
        "{again:?}"
    );
    assert!(asking.output(&again).await.contains(&job));
    assert_eq!(
        fx.manager
            .run_detail(&run.0)
            .unwrap()
            .unwrap()
            .approvals
            .len(),
        1,
        "a repeated keep asks nothing again"
    );
    assert_eq!(fx.store.lock().unwrap().background_jobs_for_test().len(), 1);
    assert!(serving(theirs), "the other run's server was not touched");

    fx.terminals.stop(&own_id);
    fx.instance_until(&own_id, collected).await;
    fx.manager.stop_run(&run.0).unwrap();
    fx.manager.stop_run(&other.0).unwrap();
    fx.run_service(&there.outside.workspace_id, &other.0, collected)
        .await;
    fx.shutdown().await;
}

/// 裁定 Q1 端到端：真实 Pi 经 `dev_server` 启动服务（端口由规则放行），再以 `keep` 请求保留；keep 仍要用户审批，批准
/// 后 Run 正常完成，作业仍在服务，Pi 收到的结果写明已保留为后台作业。
#[tokio::test]
async fn through_real_pi_an_agent_keeps_its_server_after_approval_and_it_serves_after_the_run_completes()
 {
    let fx = fx().await;
    std::fs::write(fx.workspace.join("serve.pl"), SERVE_PL).unwrap();
    let port = free_port();
    fx.listen_rule(&fx.workspace_id, port);
    let run = fx.start(&format!(
        "durio-fake:agent-keeps-dev-server durio-port={port}"
    ));

    let approval = fx.approval_requested(&run.id, 1).await;
    assert_eq!(approval.resources[0].action, AccessAction::Keep);
    fx.answer(&approval.id, approve());
    let detail = fx.finished(&run.id).await;

    assert_eq!(detail.run.status, RunStatus::Completed, "{:?}", detail.run);
    let output = detail.run.output.unwrap_or_default();
    assert!(output.contains("已保留为后台作业"), "{output}");
    let record = fx
        .terminal_records(&fx.workspace_id)
        .into_iter()
        .find(|r| matches!(r.view.instance.owner, InstanceOwner::Job { .. }))
        .expect("the kept server");
    assert_eq!(record.view.instance.ended_at, None);
    assert!(serving(port), "the job outlives the completed run");
    let instance_id = record.view.instance.instance_id;
    assert_eq!(fx.terminals.stop(&instance_id), TerminalAnswer::Accepted);
    fx.instance_until(&instance_id, collected).await;
    assert!(!serving(port));
    fx.shutdown().await;
}
