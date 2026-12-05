//! 调用 future 只等结果；Hub 的受管任务独立持有尚未握手的 Child、token 与收束记录。
use super::*;
use tokio::process::Child;

pub(super) async fn start(
    hub: &SupervisorHub,
    run_id: &str,
    admission: crate::lifecycle::Admission,
    detachable: bool,
) -> Result<Supervisor, String> {
    let owner = LaunchOwner {
        area: hub.area.clone(),
        launch: hub.launch.clone(),
        socket_path: hub.socket_path.clone(),
        pending: hub.pending.clone(),
        completion: hub.completion.clone(),
        closing: hub.closing.clone(),
        execution_gate: hub.execution_gate.clone(),
        heartbeat: hub.heartbeat_config(),
        live_supervisors: hub.live_supervisors.clone(),
        detachable,
        #[cfg(test)]
        test_processes: hub.test_processes.clone(),
    };
    let (reply, result) = oneshot::channel();
    let id = run_id.to_owned();
    let task = tokio::spawn(async move {
        owner.run(id, admission, reply).await;
    });
    unpoisoned(&hub.completion)
        .waiting
        .push(OwnedTask::Launch(run_id.to_owned(), task));
    result
        .await
        .map_err(|_| "执行监督器启动任务未能交回结果".to_owned())?
}

struct LaunchOwner {
    area: Arc<AppDataArea>,
    launch: SupervisorLaunch,
    socket_path: PathBuf,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    completion: Arc<Mutex<Completion>>,
    closing: tokio::sync::watch::Sender<bool>,
    execution_gate: Arc<crate::execution_gate::ExecutionGate>,
    heartbeat: SupervisorHeartbeatConfig,
    live_supervisors: LiveSupervisors,
    detachable: bool,
    #[cfg(test)]
    test_processes: TestProcesses,
}

struct Failed {
    detail: String,
    collected: Option<Collected>,
}

impl Failed {
    fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
            collected: None,
        }
    }
}

impl LaunchOwner {
    async fn run(
        self,
        run_id: String,
        admission: crate::lifecycle::Admission,
        mut reply: oneshot::Sender<Result<Supervisor, String>>,
    ) {
        let result = self.launch(&run_id, &admission, &mut reply).await;
        // 接收者已离开时 Supervisor 在这里 Drop；已登记的 Channel 仍负责实际收束。
        let _ = reply.send(result);
    }

    async fn launch(
        &self,
        run_id: &str,
        admission: &crate::lifecycle::Admission,
        reply: &mut oneshot::Sender<Result<Supervisor, String>>,
    ) -> Result<Supervisor, String> {
        let token = mint_token();
        let (tx, rx) = oneshot::channel();
        let spawned = self.spawn(run_id, &token, tx, admission, reply);
        let mut child = match spawned {
            Ok(child) => child,
            Err(detail) => {
                self.forget(run_id, &token);
                return Err(detail);
            }
        };
        let pid = child.id().expect("刚拉起的子进程有 pid");
        let identity = durio_platform::current()
            .running_process(pid)
            .ok()
            .flatten()
            .map(|process| process.identity);
        self.own_log(&mut child, pid, &token);
        let connected = self.connection(&mut child, pid, rx, admission, reply).await;
        self.forget(run_id, &token);
        let ready = connected.and_then(|connection| {
            self.verify_connection(run_id, admission, reply)?;
            Ok(connection)
        });
        self.finish(run_id, pid, identity, child, ready).await
    }

    fn spawn(
        &self,
        run_id: &str,
        token: &str,
        tx: oneshot::Sender<UnixStream>,
        admission: &crate::lifecycle::Admission,
        reply: &oneshot::Sender<Result<Supervisor, String>>,
    ) -> Result<Child, String> {
        let platform = durio_platform::current();
        let mut command = tokio::process::Command::new(&self.launch.program);
        command
            .env_clear()
            .env(ENV_SUPERVISOR_SOCKET, &self.socket_path)
            .env(ENV_SUPERVISOR_TOKEN, token)
            .env(ENV_SUPERVISOR_RUN, run_id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(!self.detachable);
        platform.own_process_group(&mut command);
        admission.commit(|| {
            if reply.is_closed() || *self.closing.borrow() {
                return Err("监督器调用已取消或控制入口已关闭".into());
            }
            unpoisoned(&self.pending).insert(
                run_id.to_owned(),
                Pending {
                    token: token.to_owned(),
                    connection: tx,
                },
            );
            command.spawn().map_err(|error| {
                format!(
                    "无法启动执行监督器 {}：{error}",
                    self.launch.program.display()
                )
            })
        })
    }

    fn own_log(&self, child: &mut Child, pid: u32, token: &str) {
        #[cfg(test)]
        unpoisoned(&self.test_processes).push(
            durio_platform::current()
                .running_process(pid)
                .map_err(|error| error.to_string())
                .and_then(|process| {
                    process.ok_or_else(|| format!("owned Supervisor {pid} missing"))
                }),
        );
        let log = write_log(
            child.stdout.take().expect("stdout 已设为 piped"),
            child.stderr.take().expect("stderr 已设为 piped"),
            pid,
            self.area.logs().supervisor.clone(),
            token.to_owned(),
        );
        unpoisoned(&self.completion)
            .waiting
            .push(OwnedTask::Log(pid, log));
    }

    fn verify_connection(
        &self,
        run_id: &str,
        admission: &crate::lifecycle::Admission,
        reply: &oneshot::Sender<Result<Supervisor, String>>,
    ) -> Result<(), Failed> {
        if reply.is_closed() || *self.closing.borrow() {
            return Err(Failed::new("监督器调用已取消或控制入口已关闭"));
        }
        admission.commit(|| Ok(())).map_err(Failed::new)?;
        prepare_run_dirs(&self.launch.exec_area, run_id)
            .map_err(|error| Failed::new(format!("无法准备执行侧数据区：{error}")))
    }

    async fn finish(
        &self,
        run_id: &str,
        pid: u32,
        identity: Option<ProcessIdentity>,
        mut child: Child,
        ready: Result<UnixStream, Failed>,
    ) -> Result<Supervisor, String> {
        match ready {
            Ok(connection) => {
                let (supervisor, handle, task) = Supervisor::serve(
                    connection,
                    SupervisorProcess::Owned(child),
                    pid,
                    identity,
                    Some(run_tmp(&self.launch.exec_area, run_id)),
                    self.execution_gate.clone(),
                    self.heartbeat,
                );
                register_live_supervisor(&self.live_supervisors, handle);
                unpoisoned(&self.completion)
                    .waiting
                    .push(OwnedTask::Channel(pid, task));
                Ok(supervisor)
            }
            Err(failed) => {
                // 已 observe/reap 时保留第一份结果，不能再 terminate 已失去 Child 所有权的 pid。
                let collection = match failed.collected {
                    Some(collection) => collection,
                    None => terminate(&durio_platform::current(), &mut child, pid).await,
                };
                let cleanup = cleanup_tmp(&run_tmp(&self.launch.exec_area, run_id));
                unpoisoned(&self.completion)
                    .report
                    .exits
                    .push(SupervisorExit {
                        pid,
                        collection,
                        cleanup,
                    });
                Err(failed.detail)
            }
        }
    }

    async fn connection(
        &self,
        child: &mut Child,
        pid: u32,
        rx: oneshot::Receiver<UnixStream>,
        admission: &crate::lifecycle::Admission,
        reply: &mut oneshot::Sender<Result<Supervisor, String>>,
    ) -> Result<UnixStream, Failed> {
        let platform = durio_platform::current();
        tokio::select! {
            biased;
            _ = reply.closed() => Err(Failed::new("监督器调用已取消")),
            _ = admission.invalidated() => Err(Failed::new("原受理已因确认退出失效")),
            _ = wait_closed(self.closing.subscribe()) => Err(Failed::new("监督器控制入口已关闭")),
            exit = observe_child_exit(&platform, pid) => {
                let (collection, exit) = collect_exited_child(&platform, child, pid, exit).await;
                Err(Failed { detail: format!("执行监督器在握手前退出（{exit:?}）"), collected: Some(collection) })
            }
            result = tokio::time::timeout(HANDSHAKE_TIMEOUT, rx) => match result {
                Ok(Ok(connection)) => Ok(connection),
                Ok(Err(_)) => Err(Failed::new("执行监督器握手被拒绝")),
                Err(_) => Err(Failed::new(format!("执行监督器 {}s 内未完成握手", HANDSHAKE_TIMEOUT.as_secs()))),
            },
        }
    }

    fn forget(&self, run_id: &str, token: &str) {
        let mut pending = unpoisoned(&self.pending);
        if pending
            .get(run_id)
            .is_some_and(|entry| constant_time_eq(entry.token.as_bytes(), token.as_bytes()))
        {
            pending.remove(run_id);
        }
    }
}

async fn wait_closed(mut closing: tokio::sync::watch::Receiver<bool>) {
    let _ = closing.wait_for(|closed| *closed).await;
}
