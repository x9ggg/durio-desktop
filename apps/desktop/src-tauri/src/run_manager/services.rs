//! 开发服务器工具 `dev_server`（票 65 方案 A；票 10 长期服务、票 08／25 本机例外、票 16 工具目录）。
//!
//! - 启动：声明它要监听的 loopback 端口（`localhost:<端口>` 的 `listen`），超出有效授权时按端口审批（票 57，不默认
//!   授予，可保存为 Workspace 规则）。之后与 shell 命令同一条路径：暂停、取得本 Run 的写入归属（票 10 第 78 行：
//!   `dev server` 的名称不能证明它只读）、授权核对、派发点；交出的是归属本 Run 的服务实例（[`Terminals`]，它自己的
//!   执行监督器，授权为本 Run 的有效授权、监听只放行该端口）。端口已被其他进程占用时不启动，也不终止或接管那个进程。
//! - 回复：实例就绪、失败、已退出或未确认（核对期限已过、监听越出例外、控制丢失）时回复实例身份与实际地址或原因，
//!   服务继续运行；等待期间该 ToolCall 不能再继续（Provider 取消、Run 停止或结束、撤销）时不再等。
//! - 停止与查看：只作用于本 Run 启动的实例；同样经派发点的核对（暂停、停止）。
//!
//! [`Terminals`]: crate::terminal::Terminals

use base64::Engine;
use durio_protocol::control::{AccessAction, RequestedAccess, ServiceRequest, ToolExecResult};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{ServiceState, TerminalInstanceView, TerminalState, TerminalView};

use std::path::Path;

use super::{
    Done, PreparedTool, ReadyTool, RunManager, SupervisorSlot, ToolKey, ToolRequest, Undispatched,
};
use crate::approvals::{self, Resource};
use crate::shared::unpoisoned;
use crate::store::ToolEnd;
use crate::terminal::{RunService, Terminals};

/// 记入 ToolCall 的工具名。
pub(super) const SERVICE_TOOL: &str = "dev_server";
/// Pi 收到的输出里附带的实例输出末尾（字节）。
const OUTPUT_TAIL: usize = 2000;

/// 工具结果：成功、未确认、失败（退出码 0／2／1）。
const READY: i32 = 0;
const FAILED: i32 = 1;
const UNCONFIRMED: i32 = 2;

/// 交出这次请求的执行监督器与拉起它时的身份：开发服务器的启动是一个新实例（它自己的执行监督器），其余沿用本 Run 的。
pub(super) fn supervisor_for(
    request: &ToolRequest,
    run: SupervisorSlot,
) -> (SupervisorSlot, String) {
    match request.service {
        Some(ServiceRequest::Start { .. }) => {
            (SupervisorSlot::default(), uuid::Uuid::now_v7().to_string())
        }
        _ => (run, request.run_id.clone()),
    }
}

/// 这次请求要不要取得本 Run 的写入归属：停止、查看与保留不写入。
pub(super) fn writes(request: &ToolRequest) -> bool {
    !matches!(
        request.service,
        Some(
            ServiceRequest::Stop { .. }
                | ServiceRequest::Status { .. }
                | ServiceRequest::Keep { .. }
        )
    )
}

impl RunManager {
    /// 命令声明的资源（[`approvals::resolve`]）；监听例外只能由开发服务器的启动请求（宿主按 `dev_server` 的端口
    /// 提出）。保留（票 66 裁定 Q1）的资源是本 Run 的那个实例，写明作业将持有的授权与占用；已由本 Run 保留的不再
    /// 需要批准，不是本 Run 启动的实例不发起审批。
    pub(super) fn declared(
        &self,
        request: &ToolRequest,
        root: &Path,
        denied: &[String],
    ) -> Result<Vec<Resource>, String> {
        if let Some(ServiceRequest::Keep { instance_id }) = &request.service {
            let kept = self.terminals.keepable(instance_id, &request.run_id)?;
            return Ok(kept.map(|view| keep_resource(&view)).into_iter().collect());
        }
        let listens = request
            .access
            .iter()
            .any(|a| a.action == AccessAction::Listen);
        if listens && request.service.is_none() {
            return Err("监听例外只能经 dev_server 启动开发服务器时请求".into());
        }
        approvals::resolve(&request.access, root, denied)
    }

    /// 在派发点接管；作业的授权依赖本次请求的批准。已由本 Run 保留的实例无需再批准，直接返回原作业。
    async fn keep_approved(
        &self,
        key: &ToolKey,
        instance_id: &str,
        approval_id: Option<&str>,
    ) -> Result<(i32, String), String> {
        let kept = self
            .dispatch_control(key, || {
                self.terminals.hand_over(
                    instance_id,
                    |run_id| self.still_running(run_id),
                    approval_id,
                )
            })
            .await?;
        Ok(match kept {
            Ok(view) => kept_answer(&view),
            Err(why) => (FAILED, why),
        })
    }

    /// `dev_server` 的一次请求成为宿主的请求：启动声明它要监听的 loopback 端口（监听例外，票 57 审批）；
    /// 停止与查看不声明资源。
    pub(super) fn service_request(
        &self,
        run_id: &str,
        call_id: String,
        model_call_id: String,
        request: ServiceRequest,
    ) -> ToolRequest {
        let (command, access, purpose) = match &request {
            ServiceRequest::Start {
                command,
                port,
                purpose,
            } => (
                command.clone(),
                vec![RequestedAccess {
                    path: format!("localhost:{port}"),
                    action: AccessAction::Listen,
                }],
                purpose.clone(),
            ),
            ServiceRequest::Stop { instance_id } => (
                format!("dev_server stop {instance_id}"),
                vec![],
                String::new(),
            ),
            ServiceRequest::Status { instance_id } => (
                format!("dev_server status {instance_id}"),
                vec![],
                String::new(),
            ),
            ServiceRequest::Keep { instance_id } => (
                format!("dev_server keep {instance_id}"),
                vec![RequestedAccess {
                    path: instance_id.clone(),
                    action: AccessAction::Keep,
                }],
                "保留为后台作业：本 Run 结束后服务继续运行".to_owned(),
            ),
        };
        ToolRequest {
            run_id: run_id.to_owned(),
            call_id,
            model_call_id,
            tool: SERVICE_TOOL,
            command,
            access,
            purpose,
            file: None,
            service: Some(request),
        }
    }

    /// 已准备好的 `dev_server` 请求：启动、停止或查看本 Run 的实例。
    pub(super) async fn run_service_tool(
        &self,
        request: &ToolRequest,
        prepared: PreparedTool,
    ) -> ToolExecResult {
        let key = (request.run_id.clone(), request.call_id.clone());
        let done = Done {
            tool_call_id: &prepared.tool_call_id,
            redactor: &prepared.redactor,
        };
        let answer = match request.service.as_ref().expect("dev_server 的请求") {
            ServiceRequest::Start { command, port, .. } => {
                match self
                    .start_service(&key, &prepared, command, port.get())
                    .await
                {
                    Ok(answer) => Ok(answer),
                    Err(refused) => return refused,
                }
            }
            ServiceRequest::Keep { instance_id } => {
                self.keep_approved(&key, instance_id, prepared.approval_id.as_deref())
                    .await
            }
            ServiceRequest::Stop { instance_id } | ServiceRequest::Status { instance_id } => {
                let stop = matches!(request.service, Some(ServiceRequest::Stop { .. }));
                self.answer_instance(&key, instance_id, stop).await
            }
        };
        let (exit_code, output) = match answer {
            Ok(answer) => answer,
            Err(why) => {
                let end = ToolEnd::NotStarted { detail: why };
                return self.finish_tool(&key, &done, end, None, &None);
            }
        };
        let end = ToolEnd::Exited {
            exit_code,
            signal: None,
        };
        self.finish_tool(&key, &done, end, Some(&output), &None)
    }

    /// 在最终派发点同步执行控制动作；暂停时等用户继续后重新核对。
    async fn dispatch_control<T>(&self, key: &ToolKey, act: impl Fn() -> T) -> Result<T, String> {
        loop {
            match self.dispatch_with(key, |tool| {
                if let Some(run) = unpoisoned(&self.live).get(&key.0) {
                    tool.observe_git(&run.write_scope.registered_root().path);
                }
                act()
            }) {
                Ok(answer) => return Ok(answer),
                Err(Undispatched::Halted(why)) => return Err(why),
                Err(Undispatched::Paused) => self.until_resumed(key).await?,
                Err(Undispatched::PowerGated) => self.until_power_awake(key).await?,
            }
        }
    }

    /// 启动本 Run 的开发服务器实例并等它有结论。端口被占用、派发点不交出或记录写不下来时以未执行结束（`Err`）。
    async fn start_service(
        &self,
        key: &ToolKey,
        prepared: &PreparedTool,
        command: &str,
        port: u16,
    ) -> Result<(i32, String), ToolExecResult> {
        let refuse =
            |why: String| self.not_started(key, &prepared.tool_call_id, &prepared.redactor, why);
        Terminals::port_free(port).await.map_err(refuse)?;
        let instance_id = &prepared.spawn_as;
        // 票 174：拉起专属单实例监督器前原子预约受管终端上限槽位，失败或取消时由 RAII Drop 自动归还。
        let reservation = self
            .terminals
            .reserve_terminal_slot(instance_id)
            .map_err(refuse)?;
        loop {
            let ready = self.ready_tool(key, prepared).await?;
            let launched = self.dispatch_ready_with(key, &ready, |_| {
                let service = run_service(key, prepared, &ready, command, port);
                self.terminals
                    .launch_for_run(instance_id, service, ready.supervisor.clone())
            });
            match launched {
                Ok(Ok(_session)) => {
                    reservation.commit();
                    break;
                }
                Ok(Err(why)) | Err(Undispatched::Halted(why)) => return Err(refuse(why)),
                Err(Undispatched::Paused) => {
                    self.until_resumed(key).await.map_err(refuse)?;
                    self.ensure_write_batch(
                        key,
                        &prepared.tool_call_id,
                        &prepared.redactor,
                        &prepared.write,
                    )
                    .await?;
                }
                Err(Undispatched::PowerGated) => {
                    self.until_power_awake(key).await.map_err(refuse)?;
                }
            }
        }
        self.changed(&key.0);
        let (view, halted) = self
            .terminals
            .service_concluded(instance_id, self.until_halted(key))
            .await
            .map_err(|e| self.refuse_for_gap(&key.0, &e))?;
        Ok(self.started_answer(&view, halted.as_deref()))
    }

    /// 启动的结论交给 Provider 的说明与退出码。
    fn started_answer(&self, view: &TerminalView, halted: Option<&str>) -> (i32, String) {
        let id = &view.instance.instance_id;
        let service = view.service.as_ref().expect("开发服务器实例");
        let kept = "服务在后台继续运行，归属本 Run，Run 结束时随之停止；查看或停止用 dev_server 的 status／stop 并给出 \
                    instanceId";
        match (&service.state, halted) {
            (ServiceState::Ready { url }, _) => (
                READY,
                format!(
                    "dev_server 实例 {id} 已就绪：{url}（本实例在 {} 上监听并已应答 HTTP）。{kept}={id}。",
                    service.ready_address.as_deref().unwrap_or_default()
                ),
            ),
            (ServiceState::Unconfirmed { detail }, _) => (
                UNCONFIRMED,
                format!("dev_server 实例 {id} 未确认就绪：{detail}。{kept}={id}。"),
            ),
            (ServiceState::Starting, Some(why)) => (
                UNCONFIRMED,
                format!("dev_server 实例 {id} 尚未就绪，不再等待：{why}。"),
            ),
            (state, _) => (
                FAILED,
                format!(
                    "dev_server 实例 {id} 失败：{}。实例输出末尾：\n{}",
                    state_text(state),
                    self.output_tail(id)
                ),
            ),
        }
    }

    /// 停止或查看本 Run 的实例。Stop 的归属检查、登记和交出都在派发点；只在离开派发锁后等待结果。
    async fn answer_instance(
        &self,
        key: &ToolKey,
        instance_id: &str,
        stop: bool,
    ) -> Result<(i32, String), String> {
        let found = if stop {
            #[cfg(test)]
            self.terminals
                .observe_agent_stop(crate::terminal::AgentStopBoundary::BeforeRequest);
            let requested = self
                .dispatch_control(key, || self.terminals.request_run_stop(instance_id, &key.0))
                .await?;
            match requested {
                Ok(ended) => self.terminals.run_stop_outcome(instance_id, ended).await,
                Err(why) => Err(why),
            }
        } else {
            self.dispatch_control(key, || self.terminals.run_instance(instance_id, &key.0))
                .await?
        };
        Ok(control_answer(instance_id, found, stop))
    }

    /// 实例输出的末尾（stdout 与 stderr 合并，按字节截取）。
    fn output_tail(&self, instance_id: &str) -> String {
        let output = self.terminals.output(instance_id);
        let bytes: Vec<u8> = output
            .chunks
            .iter()
            .flat_map(|chunk| {
                base64::engine::general_purpose::STANDARD
                    .decode(&chunk.data)
                    .unwrap_or_default()
            })
            .collect();
        let tail = &bytes[bytes.len().saturating_sub(OUTPUT_TAIL)..];
        String::from_utf8_lossy(tail).into_owned()
    }
}

fn control_answer(
    instance_id: &str,
    found: Result<TerminalView, String>,
    stop: bool,
) -> (i32, String) {
    let view = match found {
        Ok(view) => view,
        Err(why) => return (FAILED, why),
    };
    let state = view.service.as_ref().map_or_else(
        || "不是开发服务器".to_owned(),
        |service| state_text(&service.state),
    );
    let (code, detail) = if stop {
        stop_status(&view.instance)
    } else {
        (READY, "此刻")
    };
    (
        code,
        format!("dev_server 实例 {instance_id}{detail}：{state}。"),
    )
}

fn stop_status(instance: &TerminalInstanceView) -> (i32, &'static str) {
    match (&instance.state, &instance.collection) {
        (TerminalState::Exited { exit: Some(_) }, Some(ProcessCollection::Collected { .. })) => {
            (READY, "已停止")
        }
        (TerminalState::StartFailed { .. }, None) => (FAILED, "未启动"),
        (_, Some(ProcessCollection::Pending { .. })) => (UNCONFIRMED, "停止后进程树收束未确认"),
        _ => (UNCONFIRMED, "停止结果未确认"),
    }
}

/// 交给终端实例的服务：本 Run 此刻的有效授权（监听只放行该端口）与本 Run 的写入归属。
fn run_service(
    key: &ToolKey,
    prepared: &PreparedTool,
    ready: &ReadyTool,
    command: &str,
    port: u16,
) -> RunService {
    RunService {
        run_id: key.0.clone(),
        workspace_id: prepared.scope.workspace_id.clone(),
        root: ready.workspace_root.path.clone(),
        command: command.to_owned(),
        port,
        authorized: ready.authorized.clone(),
        access: ready.access.clone(),
        hold: Box::new(ready.write.clone()),
    }
}

/// 服务状态的说明。
fn state_text(state: &ServiceState) -> String {
    match state {
        ServiceState::Starting => "启动中".into(),
        ServiceState::Ready { url } => format!("已就绪：{url}"),
        ServiceState::Unconfirmed { detail } => format!("未确认：{detail}"),
        ServiceState::Exited => "就绪之后已退出".into(),
        ServiceState::Failed { detail } => detail.clone(),
    }
}

/// 保留请求的资源：那个实例，写明作业将持有的授权（启动时的边界）与占用，供审批卡片展示。
fn keep_resource(view: &TerminalView) -> Resource {
    let id = &view.instance.instance_id;
    let extra: Vec<String> = view
        .instance
        .access
        .iter()
        .map(|a| format!("{:?} {}", a.action, a.path).to_lowercase())
        .collect();
    let port = view
        .service
        .as_ref()
        .map_or_else(String::new, |s| format!("端口 {}、", s.port));
    let terms = format!(
        "实例 {id} · 作业将持有的授权：默认范围（Workspace、执行侧数据区、登记的工具链）{} · 占用：{port}Workspace \
         写入归属，直到作业停止并收束 · 不随本 Run 结束",
        extra.iter().map(|e| format!("＋{e}")).collect::<String>()
    );
    Resource {
        requested: id.clone(),
        resolved: terms,
        action: AccessAction::Keep,
        identity: format!("instance:{id}"),
    }
}

/// 保留成立的说明（退出码 0）。
fn kept_answer(view: &TerminalView) -> (i32, String) {
    let id = &view.instance.instance_id;
    let job = match &view.instance.owner {
        durio_protocol::terminal::InstanceOwner::Job { job_id, .. } => job_id.as_str(),
        _ => "",
    };
    (
        READY,
        format!(
            "dev_server 实例 {id} 已保留为后台作业 {job}：本 Run 结束后继续运行，由用户在工作台停止；dev_server 的 \
             stop／status 不再作用于它。"
        ),
    )
}
