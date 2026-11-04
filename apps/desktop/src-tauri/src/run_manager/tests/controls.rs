//! 票 61 验收④：暂停、停止、撤销、过时审批与必要记录失败对七个工具（read、write、edit、ls、grep、find、bash）的每一条
//! 路径都生效；票 65 的 `dev_server`（启动）同样在表里，它在 Workspace「之内」时端口已有保存的监听规则，「之外」时
//! 监听例外要审批。用例按表驱动：在一个停在模型调用上的真实 Run（`model-held`）里直接交给宿主各工具的一次请求（提议已
//! 登记），在交出之前的同一处（授权形成之后、唯一派发点之前，`authorized_seam`）施加控制，核对命令没有交出、没有
//! 副作用。write／edit 另在写入边界（审批之后、取得写入归属之前）核对停止与暂停：没有建立批次、没有写入。

use std::collections::HashMap;

use durio_protocol::app::{
    ApprovalAnswer, ApprovalState, BufferDraft, BufferGateEvent, FileVersion, LineEnding,
    TextEncoding, ToolCallView,
};
use durio_protocol::control::{AccessAction, FileOp, FileTool, RequestedAccess, ServiceRequest};

use super::super::files::FileStep;
use super::approvals::{Outside, approve};
use super::pause::pausing;
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Read,
    Write,
    Edit,
    Ls,
    Grep,
    Find,
    Bash,
    DevServer,
}

const TOOLS: [Tool; 8] = [
    Tool::Read,
    Tool::Write,
    Tool::Edit,
    Tool::Ls,
    Tool::Grep,
    Tool::Find,
    Tool::Bash,
    Tool::DevServer,
];

type Action = Box<dyn FnOnce() + Send>;

/// 一个 Workspace（`outside.workspace`）与它之外的目录，派发前施加控制的接缝，以及注入请求的计数。
struct Table {
    fx: Fx,
    outside: Outside,
    /// 按 Provider 调用标识：该请求到达派发点之前（授权形成之后）要执行的控制。
    before_dispatch: Arc<Mutex<HashMap<String, Action>>>,
    next: std::sync::atomic::AtomicUsize,
}

/// 注入的一次请求：所属 Run、Provider 调用标识、工具，以及它若被执行会留下的痕迹。
struct Injected {
    run_id: String,
    call_id: String,
    tool: Tool,
    trace: PathBuf,
}

impl Table {
    async fn new() -> Self {
        let fx = fx().await;
        let outside = fx.outside();
        std::fs::write(outside.workspace.join("a.txt"), "INSIDE_A\n").unwrap();
        std::fs::write(
            outside.workspace.join("serve.pl"),
            crate::test_support::SERVE_PL,
        )
        .unwrap();
        let before_dispatch: Arc<Mutex<HashMap<String, Action>>> = Arc::default();
        let actions = before_dispatch.clone();
        assert!(
            fx.manager
                .authorized_seam
                .set(Box::new(move |key| {
                    let action = actions.lock().unwrap().remove(&key.1);
                    if let Some(action) = action {
                        action();
                    }
                }))
                .is_ok()
        );
        Self {
            fx,
            outside,
            before_dispatch,
            next: Default::default(),
        }
    }

    /// 一个停在模型调用上的 Run（Pi 在等响应），返回它与那次模型调用。
    async fn live_run(&self) -> (String, String) {
        let run = self.fx.start_in(&self.outside, "durio-fake:model-held");
        for _ in 0..400 {
            let detail = self.fx.manager.run_detail(&run.id).unwrap().unwrap();
            if let Some(request) = detail.model_requests.first() {
                return (run.id, request.id.clone());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the held model request was never recorded");
    }

    /// 把 `tool` 的一次请求交给宿主（Workspace 内，或 `outside` 时在它之外）。
    fn inject(
        &self,
        (run_id, proposed_by): &(String, String),
        tool: Tool,
        outside: bool,
    ) -> Injected {
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let model_call_id = format!("call_cell_{n}");
        let call_id = format!("{model_call_id}|fc_cell");
        self.fx.store.lock().unwrap().inject_failure_for_test(&format!(
            "INSERT INTO tool_call_proposal VALUES ('{run_id}', '{model_call_id}', '{proposed_by}')"
        ));
        let base = if outside {
            self.outside.dir.clone()
        } else {
            self.outside.workspace.clone()
        };
        let trace = base.join(format!("written-{n}.txt"));
        let request = self.request(run_id, &call_id, &model_call_id, tool, &base, &trace);
        self.fx.manager.receive_tool(request);
        Injected {
            run_id: run_id.clone(),
            call_id,
            tool,
            trace,
        }
    }

    fn request(
        &self,
        run_id: &str,
        call_id: &str,
        model_call_id: &str,
        tool: Tool,
        base: &std::path::Path,
        trace: &std::path::Path,
    ) -> ToolRequest {
        let at = |name: &str| base.join(name).display().to_string();
        let readable = if base == self.outside.dir {
            at("secret.txt")
        } else {
            at("a.txt")
        };
        let (file_tool, last, op) = match tool {
            Tool::Read => (FileTool::Read, true, FileOp::Read { path: readable }),
            Tool::Write => (
                FileTool::Write,
                true,
                FileOp::Write {
                    path: trace.display().to_string(),
                    content: "WRITTEN\n".into(),
                },
            ),
            // edit 的第一步（读取，不是最后一步）；写入步另见写入边界用例。
            Tool::Edit => (FileTool::Edit, false, FileOp::Read { path: readable }),
            Tool::Ls => (FileTool::Ls, true, FileOp::List { path: at("") }),
            Tool::Grep => (
                FileTool::Grep,
                true,
                FileOp::Grep {
                    pattern: "A".into(),
                    path: at(""),
                    glob: None,
                    ignore_case: false,
                    literal: true,
                    context: 0,
                    limit: 10,
                },
            ),
            Tool::Find => (
                FileTool::Find,
                true,
                FileOp::Find {
                    pattern: "*".into(),
                    path: at(""),
                    limit: 10,
                },
            ),
            Tool::DevServer => {
                let port = crate::test_support::free_port();
                if base != self.outside.dir {
                    self.fx.listen_rule(&self.outside.workspace_id, port);
                }
                let request = ServiceRequest::Start {
                    command: format!(
                        "echo WRITTEN > '{}'; exec /usr/bin/perl serve.pl 127.0.0.1 {port}",
                        trace.display()
                    ),
                    port: std::num::NonZeroU16::new(port).unwrap(),
                    purpose: "cell".into(),
                };
                return self.fx.manager.service_request(
                    run_id,
                    call_id.to_owned(),
                    model_call_id.to_owned(),
                    request,
                );
            }
            Tool::Bash => {
                let access = if base == self.outside.dir {
                    vec![RequestedAccess {
                        path: base.display().to_string(),
                        action: AccessAction::Write,
                    }]
                } else {
                    vec![]
                };
                return ToolRequest {
                    run_id: run_id.to_owned(),
                    call_id: call_id.to_owned(),
                    model_call_id: model_call_id.to_owned(),
                    tool: SHELL_TOOL,
                    command: format!("echo WRITTEN > '{}'", trace.display()),
                    access,
                    purpose: "cell".into(),
                    file: None,
                    service: None,
                };
            }
        };
        let step = FileStep {
            tool: file_tool,
            step: 0,
            last,
            op,
        };
        self.fx
            .manager
            .file_request(run_id, call_id.to_owned(), model_call_id.to_owned(), step)
    }

    /// 请求到达派发点之前执行 `action`。
    fn before_dispatch(&self, call_id: &str, action: impl FnOnce() + Send + 'static) {
        self.before_dispatch
            .lock()
            .unwrap()
            .insert(call_id.to_owned(), Box::new(action));
    }

    fn tool(&self, injected: &Injected) -> Option<ToolCallView> {
        let detail = self
            .fx
            .manager
            .run_detail(&injected.run_id)
            .unwrap()
            .unwrap();
        detail
            .tool_calls
            .into_iter()
            .find(|t| t.provider_call_id == injected.call_id)
    }

    /// 等该请求的 ToolCall 满足 `done`。
    async fn until(
        &self,
        injected: &Injected,
        done: impl Fn(&ToolCallView) -> bool,
    ) -> ToolCallView {
        for _ in 0..400 {
            if let Some(tool) = self.tool(injected).filter(|t| done(t)) {
                return tool;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "{:?} never got there: {:?}",
            injected.tool,
            self.tool(injected)
        );
    }

    /// 该请求第一步的记录满足 `condition`（SQL）的行数。edit 的第一步（读取）不是最后一步，它的结局只记在步骤上。
    fn first_step(&self, injected: &Injected, condition: &str) -> i64 {
        let Some(tool) = self.tool(injected) else {
            return 0;
        };
        self.fx.store.lock().unwrap().row_count_for_test(&format!(
            "tool_step WHERE tool_call_id = '{}' AND step = 0 AND {condition}",
            tool.id
        ))
    }

    async fn first_step_until(&self, injected: &Injected, condition: &str) {
        for _ in 0..400 {
            if self.first_step(injected, condition) == 1 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!(
            "{:?}: first step never {condition}: {:?}",
            injected.tool,
            self.tool(injected)
        );
    }

    /// 没有交出：结局为未执行，说明含 `why`（edit 看它的第一步）。
    async fn not_started(&self, injected: &Injected, why: &str) {
        if injected.tool == Tool::Edit {
            let condition = format!("state = 'notStarted' AND detail LIKE '%{why}%'");
            return self.first_step_until(injected, &condition).await;
        }
        let tool = self
            .until(injected, |t| !matches!(t.state, ToolCallState::Running))
            .await;
        match tool.state {
            ToolCallState::NotStarted { detail } => {
                assert!(detail.contains(why), "{:?}: {detail}", injected.tool);
            }
            other => panic!("{:?} was handed over: {other:?}", injected.tool),
        }
    }

    /// 交出并执行完了（edit 看它的第一步）。
    async fn ran(&self, injected: &Injected) {
        if injected.tool == Tool::Edit {
            return self.first_step_until(injected, "state = 'exited'").await;
        }
        self.until(injected, |t| {
            matches!(t.state, ToolCallState::Exited { .. })
        })
        .await;
    }

    /// 命令没有交出：没有留下痕迹（write 的文件、bash 写出的文件）。
    fn untouched(&self, injected: &Injected) {
        assert!(
            !injected.trace.exists(),
            "{:?} left {}",
            injected.tool,
            injected.trace.display()
        );
    }

    async fn approved(&self, injected: &Injected, n: usize) -> String {
        let approval = self.fx.approval_requested(&injected.run_id, n).await;
        approval.id
    }

    async fn shutdown(self) {
        self.fx.shutdown().await;
    }
}

/// 停止：在派发点之前停止 Run，八个工具都不交出、没有痕迹，记下宿主为何停止。
#[tokio::test]
async fn a_stop_before_dispatch_keeps_every_tool_from_being_handed_over() {
    let table = Table::new().await;
    for tool in TOOLS {
        let run = table.live_run().await;
        let injected = table.inject(&run, tool, false);
        let manager = Arc::downgrade(&table.fx.manager);
        let run_id = run.0.clone();
        table.before_dispatch(&injected.call_id, move || {
            manager.upgrade().unwrap().stop_run(&run_id).unwrap();
        });
        table.not_started(&injected, "Run 已停止").await;
        let host_stop = table.tool(&injected).unwrap().host_stop;
        assert!(
            host_stop
                .as_deref()
                .unwrap_or_default()
                .contains("用户请求停止"),
            "{tool:?}: {host_stop:?}"
        );
        table.untouched(&injected);
    }
    table.shutdown().await;
}

/// 暂停：在派发点之前暂停，八个工具都扣在派发点、不执行；继续之后才交出。
#[tokio::test]
async fn a_pause_before_dispatch_holds_every_tool_until_resumed() {
    let table = Table::new().await;
    let run = table.live_run().await;
    for tool in TOOLS {
        let injected = table.inject(&run, tool, false);
        let (manager, run_id) = (Arc::downgrade(&table.fx.manager), run.0.clone());
        let paused = Arc::new(Mutex::new(None));
        let pause = paused.clone();
        table.before_dispatch(&injected.call_id, move || {
            let answer = manager
                .upgrade()
                .unwrap()
                .pause_run(&run_id, &key())
                .unwrap();
            *pause.lock().unwrap() = Some(pausing(answer));
        });
        let held = table.until(&injected, |t| t.supervisor_pid.is_some()).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let still = table.tool(&injected).unwrap();
        assert_eq!(
            still.state,
            ToolCallState::Running,
            "{tool:?} held: {still:?}"
        );
        assert_eq!(held.id, still.id);
        table.untouched(&injected);
        let pause_id = paused.lock().unwrap().clone().expect("paused at the seam");
        table.fx.resume(&run.0, &pause_id);
        table.ran(&injected).await;
    }
    table.fx.manager.stop_run(&run.0).unwrap();
    table.shutdown().await;
}

/// 撤销：越界资源批准之后、派发之前撤销批准，八个工具都不交出。
#[tokio::test]
async fn revoking_the_approval_before_dispatch_keeps_every_tool_from_being_handed_over() {
    let table = Table::new().await;
    let run = table.live_run().await;
    for (n, tool) in TOOLS.into_iter().enumerate() {
        let injected = table.inject(&run, tool, true);
        let approval = table.approved(&injected, n + 1).await;
        let manager = Arc::downgrade(&table.fx.manager);
        let revoking = approval.clone();
        table.before_dispatch(&injected.call_id, move || {
            manager
                .upgrade()
                .unwrap()
                .revoke_approval(&revoking)
                .unwrap();
        });
        assert!(
            matches!(
                table.fx.answer(&approval, approve()),
                ApprovalAnswer::Applied { .. }
            ),
            "{tool:?}"
        );
        table.not_started(&injected, "授权已撤销").await;
        assert!(matches!(
            table.fx.approval(&run.0, &approval).state,
            ApprovalState::Revoked { .. }
        ));
        table.untouched(&injected);
    }
    table.fx.manager.stop_run(&run.0).unwrap();
    table.shutdown().await;
}

/// 过时审批：越界请求等审批时 Run 停止，审批过时，迟到的批准不交出，八个工具都没有执行。
#[tokio::test]
async fn an_approval_left_waiting_when_the_run_stops_goes_stale_for_every_tool() {
    let table = Table::new().await;
    for tool in TOOLS {
        let run = table.live_run().await;
        let injected = table.inject(&run, tool, true);
        let approval = table.approved(&injected, 1).await;
        table.fx.manager.stop_run(&run.0).unwrap();
        table.not_started(&injected, "Run 已停止").await;
        assert!(
            matches!(
                table.fx.approval(&run.0, &approval).state,
                ApprovalState::Stale { .. }
            ),
            "{tool:?}"
        );
        assert!(
            matches!(
                table.fx.answer(&approval, approve()),
                ApprovalAnswer::Refused { .. }
            ),
            "{tool:?}: a late approval does not apply"
        );
        table.untouched(&injected);
    }
    table.shutdown().await;
}

/// 必要记录失败：执行身份记不下来（派发之前的最后一次记录），八个工具都不交出，Run 按缺口停止，不补造结果。
#[tokio::test]
async fn when_the_executor_cannot_be_recorded_no_tool_is_handed_over() {
    let table = Table::new().await;
    for tool in TOOLS {
        let run = table.live_run().await;
        let n = table.next.load(std::sync::atomic::Ordering::SeqCst);
        table
            .fx
            .store
            .lock()
            .unwrap()
            .inject_failure_for_test(&format!(
                "CREATE TRIGGER fail_executor_{n} BEFORE UPDATE OF supervisor_pid ON tool_call
             WHEN NEW.provider_call_id = 'call_cell_{n}|fc_cell'
             BEGIN SELECT RAISE(ABORT, 'injected executor failure'); END"
            ));
        let injected = table.inject(&run, tool, false);
        let gap = loop {
            let detail = table.fx.manager.run_detail(&run.0).unwrap().unwrap();
            if let Some(gap) = detail.run.trace_gap {
                break gap;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        };
        assert!(gap.contains("injected executor failure"), "{tool:?}: {gap}");
        tokio::time::sleep(Duration::from_millis(200)).await;
        let recorded = table.tool(&injected).unwrap();
        assert_eq!(recorded.supervisor_pid, None, "{tool:?}: never handed over");
        if tool == Tool::Edit {
            // 第一步的结局没有记下（不补造）；Run 停止后 ToolCall 记为后续步骤没有执行。
            assert_eq!(table.first_step(&injected, "state = 'running'"), 1);
        } else {
            assert_eq!(
                recorded.state,
                ToolCallState::Running,
                "{tool:?}: no made-up result"
            );
        }
        table.untouched(&injected);
    }
    table.shutdown().await;
}

impl Table {
    /// 为 Workspace 里的 `name` 留下一份未保存缓冲的草稿：写入步会在写入边界等用户选择。
    fn dirty(&self, name: &str) -> PathBuf {
        let target = self.outside.workspace.join(name);
        std::fs::write(&target, "ON_DISK\n").unwrap();
        let disk = std::fs::read(&target).unwrap();
        self.fx
            .buffers
            .put_draft(&BufferDraft {
                workspace_id: self.outside.workspace_id.clone(),
                path: name.to_owned(),
                target: target.display().to_string(),
                base: FileVersion {
                    sha256: crate::run_manager::sha256_hex("ON_DISK\n"),
                    size: disk.len() as u64,
                },
                encoding: TextEncoding::Utf8,
                eol: LineEnding::Lf,
                text: "MINE\n".into(),
            })
            .unwrap();
        target
    }

    /// 写入步的请求：write，或已读过该文件的 edit 的第二步。
    fn write_step(
        &self,
        run_id: &str,
        call_id: &str,
        tool: FileTool,
        step: u32,
        target: &std::path::Path,
    ) {
        let model_call_id = call_id.split('|').next().unwrap().to_owned();
        let request = self.fx.manager.file_request(
            run_id,
            call_id.to_owned(),
            model_call_id,
            FileStep {
                tool,
                step,
                last: true,
                op: FileOp::Write {
                    path: target.display().to_string(),
                    content: "WRITTEN\n".into(),
                },
            },
        );
        self.fx.manager.receive_tool(request);
    }

    /// 交出写入步：write 直接交出；edit 先交出读取步并等它记下，再交出写入步。交出写入步之前先执行 `before`。
    async fn writer(
        &self,
        run: &(String, String),
        tool: FileTool,
        target: &std::path::Path,
        before: impl FnOnce(),
    ) -> Injected {
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let model_call_id = format!("call_cell_{n}");
        let call_id = format!("{model_call_id}|fc_cell");
        self.fx
            .store
            .lock()
            .unwrap()
            .inject_failure_for_test(&format!(
                "INSERT INTO tool_call_proposal VALUES ('{}', '{model_call_id}', '{}')",
                run.0, run.1
            ));
        let injected = Injected {
            run_id: run.0.clone(),
            call_id: call_id.clone(),
            // 写入步是该 ToolCall 的最后一步：结局记在 ToolCall 上（edit 也一样）。
            tool: Tool::Write,
            trace: target.to_owned(),
        };
        if tool == FileTool::Edit {
            let read = FileStep {
                tool,
                step: 0,
                last: false,
                op: FileOp::Read {
                    path: target.display().to_string(),
                },
            };
            let request =
                self.fx
                    .manager
                    .file_request(&run.0, call_id.clone(), model_call_id.clone(), read);
            self.fx.manager.receive_tool(request);
            self.until_step_done(&injected, 0).await;
            before();
            self.write_step(&run.0, &call_id, tool, 1, target);
        } else {
            before();
            self.write_step(&run.0, &call_id, tool, 0, target);
        }
        injected
    }

    async fn until_step_done(&self, injected: &Injected, step: u32) {
        for _ in 0..400 {
            let id = self.tool(injected).map(|t| t.id);
            let done = id.is_some_and(|id| {
                let store = self.fx.store.lock().unwrap();
                store.row_count_for_test(&format!(
                    "tool_step WHERE tool_call_id = '{id}' AND step = {step} AND state <> 'running'"
                )) == 1
            });
            if done {
                // 读取步已记下；稍等它交还（ToolCall 留着等下一步）。
                tokio::time::sleep(Duration::from_millis(100)).await;
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("step {step} of {:?} never ended", injected.tool);
    }

    async fn gate_for(&self, run_id: &str) -> String {
        for _ in 0..400 {
            let asked = self
                .fx
                .events
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find_map(|e| match e {
                    UiEvent::BufferGate(BufferGateEvent::Asked { request })
                        if request.run_id.as_deref() == Some(run_id) =>
                    {
                        Some(request.id.clone())
                    }
                    _ => None,
                });
            if let Some(id) = asked {
                return id;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("no gate for {run_id}");
    }

    fn batches(&self, run_id: &str) -> usize {
        self.fx
            .manager
            .run_detail(run_id)
            .unwrap()
            .unwrap()
            .change_batches
            .len()
    }
}

/// 写入边界的停止：write 与 edit 的写入步在审批之后、取得写入归属之前（等未保存缓冲的选择时）遇到停止，门控撤回、
/// 没有建立批次、文件没有被写。
#[tokio::test]
async fn a_stop_at_the_write_boundary_writes_nothing_for_write_and_edit() {
    let table = Table::new().await;
    for tool in [FileTool::Write, FileTool::Edit] {
        let target = table.dirty(&format!("gated-{tool:?}.txt"));
        let run = table.live_run().await;
        let injected = table.writer(&run, tool, &target, || {}).await;
        let gate = table.gate_for(&run.0).await;
        table.fx.manager.stop_run(&run.0).unwrap();
        table.not_started(&injected, "Run 已停止").await;
        assert!(table.fx.events.lock().unwrap().iter().any(|e| matches!(
            e,
            UiEvent::BufferGate(BufferGateEvent::Withdrawn { id }) if *id == gate
        )));
        assert_eq!(
            table.batches(&run.0),
            0,
            "{tool:?}: no write ownership taken"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "ON_DISK\n");
    }
    table.shutdown().await;
}

/// 写入边界的暂停：Run 暂停后到来的写入步停在审批之后、取得写入归属之前，没有门控、没有批次、没有写入；继续之后才
/// 经门控与写入归属写下。
#[tokio::test]
async fn a_pause_at_the_write_boundary_holds_write_and_edit_before_any_write_ownership() {
    let table = Table::new().await;
    for tool in [FileTool::Write, FileTool::Edit] {
        let target = table.outside.workspace.join(format!("paused-{tool:?}.txt"));
        std::fs::write(&target, "ON_DISK\n").unwrap();
        let run = table.live_run().await;
        let pause = Arc::new(Mutex::new(String::new()));
        let paused = pause.clone();
        let injected = table
            .writer(&run, tool, &target, || {
                *paused.lock().unwrap() = pausing(table.fx.pause(&run.0));
            })
            .await;
        let pause = pause.lock().unwrap().clone();
        tokio::time::sleep(Duration::from_millis(400)).await;
        let held = table.tool(&injected).unwrap();
        assert_eq!(held.state, ToolCallState::Running, "{tool:?}");
        assert_eq!(
            table.batches(&run.0),
            0,
            "{tool:?}: held before write ownership"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "ON_DISK\n");
        table.fx.resume(&run.0, &pause);
        let done = table
            .until(&injected, |t| {
                matches!(t.state, ToolCallState::Exited { .. })
            })
            .await;
        assert!(
            matches!(done.state, ToolCallState::Exited { exit_code: 0, .. }),
            "{done:?}"
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "WRITTEN\n");
        assert_eq!(table.batches(&run.0), 1);
        table.fx.manager.stop_run(&run.0).unwrap();
    }
    table.shutdown().await;
}

impl Table {
    /// 交出一个 edit 的第一步（读取 `target`），返回它；`wait` 时等这一步记下。
    async fn edit_read(
        &self,
        run: &(String, String),
        target: &std::path::Path,
        wait: bool,
    ) -> Injected {
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let model_call_id = format!("call_cell_{n}");
        let call_id = format!("{model_call_id}|fc_cell");
        self.fx
            .store
            .lock()
            .unwrap()
            .inject_failure_for_test(&format!(
                "INSERT INTO tool_call_proposal VALUES ('{}', '{model_call_id}', '{}')",
                run.0, run.1
            ));
        let read = FileStep {
            tool: FileTool::Edit,
            step: 0,
            last: false,
            op: FileOp::Read {
                path: target.display().to_string(),
            },
        };
        let request = self
            .fx
            .manager
            .file_request(&run.0, call_id.clone(), model_call_id, read);
        self.fx.manager.receive_tool(request);
        let injected = Injected {
            run_id: run.0.clone(),
            call_id,
            tool: Tool::Edit,
            trace: target.to_owned(),
        };
        if wait {
            self.until_step_done(&injected, 0).await;
        }
        injected
    }

    fn steps_of(&self, injected: &Injected) -> i64 {
        let id = self.tool(injected).unwrap().id;
        self.fx
            .store
            .lock()
            .unwrap()
            .row_count_for_test(&format!("tool_step WHERE tool_call_id = '{id}'"))
    }
}

/// 前一步还在处理时到来的下一步不接受：edit 的读取扣在派发点（暂停）时送来写入步，它既不执行也不留下记录。
#[tokio::test]
async fn a_later_step_that_arrives_while_the_earlier_one_is_in_progress_is_not_taken() {
    let table = Table::new().await;
    let target = table.outside.workspace.join("a.txt");
    let run = table.live_run().await;
    let pause = pausing(table.fx.pause(&run.0));
    let read = table.edit_read(&run, &target, false).await;
    table.until(&read, |t| t.supervisor_pid.is_none()).await;
    table.write_step(&run.0, &read.call_id, FileTool::Edit, 1, &target);
    tokio::time::sleep(Duration::from_millis(400)).await;

    assert_eq!(table.steps_of(&read), 1, "only the read was registered");
    table.fx.resume(&run.0, &pause);
    table.first_step_until(&read, "state = 'exited'").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        table.steps_of(&read),
        1,
        "the early write step was dropped, not queued"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "INSIDE_A\n");
    table.fx.manager.stop_run(&run.0).unwrap();
    table.shutdown().await;
}

/// edit 的读取失败（文件不在）之后送来写入步：没有读到内容，不写。
#[tokio::test]
async fn an_edit_whose_read_failed_writes_nothing() {
    let table = Table::new().await;
    let target = table.outside.workspace.join("missing.txt");
    let run = table.live_run().await;
    let read = table.edit_read(&run, &target, true).await;
    assert_eq!(
        table.first_step(&read, "state = 'exited' AND exit_code <> 0"),
        1
    );
    table.write_step(&run.0, &read.call_id, FileTool::Edit, 1, &target);
    let tool = table
        .until(&read, |t| !matches!(t.state, ToolCallState::Running))
        .await;

    match tool.state {
        ToolCallState::NotStarted { detail } => assert!(detail.contains("没有先读到"), "{detail}"),
        other => panic!("the write was handed over: {other:?}"),
    }
    assert!(!target.exists());
    table.fx.manager.stop_run(&run.0).unwrap();
    table.shutdown().await;
}

/// 门控记不下来是必要记录失败：Run 按缺口停止，写入步不取得写入归属、不写。
#[tokio::test]
async fn when_the_unsaved_buffer_gate_cannot_be_recorded_the_run_stops_and_nothing_is_written() {
    let table = Table::new().await;
    let target = table.dirty("gated.txt");
    table.fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_gate BEFORE INSERT ON buffer_decision
         BEGIN SELECT RAISE(ABORT, 'injected gate failure'); END",
    );
    let run = table.live_run().await;
    let injected = table.writer(&run, FileTool::Write, &target, || {}).await;
    let gap = loop {
        let detail = table.fx.manager.run_detail(&run.0).unwrap().unwrap();
        if let Some(gap) = detail.run.trace_gap {
            break gap;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    };

    assert!(gap.contains("injected gate failure"), "{gap}");
    assert_eq!(table.batches(&run.0), 0);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "ON_DISK\n");
    assert_eq!(table.tool(&injected).unwrap().supervisor_pid, None);
    table.shutdown().await;
}

/// Run 结束时还在等下一步的文件工具 ToolCall 记为后续步骤没有执行（Provider 没有请求停止）；另一个 Run 的不受影响。
#[tokio::test]
async fn a_call_waiting_for_its_next_step_ends_with_its_run_and_only_its_run() {
    let table = Table::new().await;
    let target = table.outside.workspace.join("a.txt");
    let (first, second) = (table.live_run().await, table.live_run().await);
    let ending = table.edit_read(&first, &target, true).await;
    let staying = table.edit_read(&second, &target, true).await;
    table.fx.manager.stop_run(&first.0).unwrap();
    let ended = table
        .until(&ending, |t| !matches!(t.state, ToolCallState::Running))
        .await;

    match &ended.state {
        ToolCallState::NotStarted { detail } => {
            assert!(detail.contains("后续步骤没有执行"), "{detail}")
        }
        other => panic!("{other:?}"),
    }
    assert!(!ended.stop_requested);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(table.tool(&staying).unwrap().state, ToolCallState::Running);
    table.fx.manager.stop_run(&second.0).unwrap();
    table.shutdown().await;
}
