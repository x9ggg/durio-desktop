//! 文件工具 ToolCall 的步骤（票 61；票 25 文件工具在边界内执行、票 22「双向同步」、票 51、票 52）。
//!
//! - 一个 Pi 文件工具调用是一个 ToolCall；它的文件动作一步一步到来（[`FileStep`]）。第一步与 shell 命令一样等提出它的
//!   响应已记录再登记；之后的步骤沿用同一 ToolCall，只在前一步已交还、序号正是下一步时接受。每一步交出前先登记
//!   （[`crate::store::NewToolStep`]），再走同一条路径：审批（Workspace 之外的路径）、暂停、写入保护、派发点核对、
//!   记录；最后一步的结局即 ToolCall 的结局。
//! - 写入步：先显示该文件 durio 正在修改（[`Busy`]，直到这一步有结局），再经未保存缓冲的门控（等用户选择、不超时，
//!   等待期间停在可继续边界上），然后取得写入归属并在首次写入前捕获基线。edit 的写入核对文件仍是读取时交给 Provider
//!   的内容。
//! - Run 结束时还在等下一步的 ToolCall 记为后续步骤没有执行；Provider 放弃（abandon）同样以未执行结束它。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::BusyFiles;
use durio_protocol::control::{FileOp, FileTool, ToolExecResult};

use super::{
    Notify, Parked, RunManager, RunScope, ToolKey, ToolLife, ToolRequest, UiEvent, WriteSlot,
    failed,
};
use crate::blob_store::BlobRef;
use crate::file_tools;
use crate::redact::Redactor;
use crate::shared::unpoisoned;
use crate::store::{NewToolStep, ToolCallEnd, ToolEnd};

/// Provider 交来的文件工具 ToolCall 的一步。
pub(super) struct FileStep {
    pub(super) tool: FileTool,
    pub(super) step: u32,
    pub(super) last: bool,
    pub(super) op: FileOp,
}

/// 文件工具 ToolCall 的进度：已登记的身份、正在处理（或刚处理完）的那一步，以及 edit 读到的内容。
pub(super) struct FileCall {
    tool_call_id: String,
    step: u32,
    last: bool,
    /// 这一步是读取：结果成功时记下交给 Provider 的内容标识。
    reads: bool,
    /// 正在处理这一步（尚未交还）。
    in_step: bool,
    /// 该 ToolCall 读取时交给 Provider 的内容（Blob 标识即其 SHA-256）；edit 写入前据此核对。
    read: Option<String>,
}

impl ToolLife {
    /// 接受该 ToolCall 的下一步：前一步已交还、序号正是下一步。
    pub(super) fn take_step(&mut self, step: &FileStep) -> bool {
        let Some(call) = self.file.as_mut() else {
            return false;
        };
        if call.in_step || step.step != call.step + 1 {
            return false;
        }
        call.step = step.step;
        call.last = step.last;
        call.reads = matches!(step.op, FileOp::Read { .. });
        call.in_step = true;
        true
    }
}

/// 正被受管写入的文件，按 Workspace（相对根目录；同一文件可有多个写入者）。
pub(super) type BusyMap = Arc<Mutex<HashMap<String, Vec<String>>>>;

/// 一个文件正被写入（票 52）：存在期间该文件显示为 durio 正在修改，丢弃即撤下并通知 UI。
pub(super) struct Busy {
    busy: BusyMap,
    notify: Notify,
    workspace_id: String,
    path: String,
}

impl Busy {
    fn new(busy: &BusyMap, notify: &Notify, workspace_id: &str, path: String) -> Self {
        unpoisoned(busy)
            .entry(workspace_id.to_owned())
            .or_default()
            .push(path.clone());
        let marked = Self {
            busy: busy.clone(),
            notify: notify.clone(),
            workspace_id: workspace_id.to_owned(),
            path,
        };
        marked.announce();
        marked
    }

    fn announce(&self) {
        (self.notify)(UiEvent::FilesBusy(busy_in(&self.busy, &self.workspace_id)));
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        if let Some(paths) = unpoisoned(&self.busy).get_mut(&self.workspace_id)
            && let Some(at) = paths.iter().position(|p| *p == self.path)
        {
            paths.remove(at);
        }
        self.announce();
    }
}

fn busy_in(busy: &BusyMap, workspace_id: &str) -> BusyFiles {
    let mut paths = unpoisoned(busy)
        .get(workspace_id)
        .cloned()
        .unwrap_or_default();
    paths.sort();
    paths.dedup();
    BusyFiles {
        workspace_id: workspace_id.to_owned(),
        paths,
    }
}

/// 声明的资源不能经审批开放时交还 Provider 的原因。shell 命令的资源是模型自己声明的，原样说明；文件工具的资源由
/// 宿主按磁盘现状推出（最近存在的上级），原样说明会让模型得知 Workspace 之外是否存在文件（票 08 范围边界），所以
/// 只说它请求的路径与一致的措辞，实际原因只记在宿主日志。
pub(super) fn unopenable(request: &ToolRequest, why: String) -> String {
    let Some(path) = request
        .file
        .as_ref()
        .and_then(|step| file_tools::path_of(&step.op))
    else {
        return format!("{why}，命令未执行");
    };
    eprintln!(
        "[durio] 文件工具 {} 的资源不能经审批开放：{why}",
        request.call_id
    );
    format!("{path} 在 Workspace 之外，且不能经审批开放（禁区或无法核对的位置），命令未执行")
}

impl RunManager {
    /// 该 Workspace 里此刻正被受管写入的文件（相对根目录）。
    pub fn busy_files(&self, workspace_id: &str) -> Vec<String> {
        busy_in(&self.busy, workspace_id).paths
    }

    /// 一步文件动作成为宿主的请求：记入 ToolCall 的说明、Workspace 之外需要声明的资源（作为用途展示的也是说明）。
    pub(super) fn file_request(
        &self,
        run_id: &str,
        call_id: String,
        model_call_id: String,
        step: FileStep,
    ) -> ToolRequest {
        let root = unpoisoned(&self.live)
            .get(run_id)
            .map(|run| run.workspace_root.clone())
            .unwrap_or_default();
        let root = Path::new(&root);
        let command = file_tools::describe(step.tool, &step.op, root);
        ToolRequest {
            run_id: run_id.to_owned(),
            call_id,
            model_call_id,
            tool: step.tool.name(),
            access: file_tools::declared(&step.op, root),
            purpose: command.clone(),
            command,
            file: Some(step),
            service: None,
        }
    }

    /// 该文件工具 ToolCall 已登记的身份（后续步骤）；第一步与 shell 命令为 None。
    pub(super) fn continued_call(&self, key: &ToolKey) -> Option<String> {
        unpoisoned(&self.gate.tools)
            .get(key)
            .and_then(|tool| tool.file.as_ref())
            .map(|call| call.tool_call_id.clone())
    }

    /// 第一步登记了 ToolCall：记下它的进度。
    pub(super) fn track_file_call(&self, request: &ToolRequest, tool_call_id: &str) {
        let Some(step) = &request.file else {
            return;
        };
        let key = (request.run_id.clone(), request.call_id.clone());
        if let Some(tool) = unpoisoned(&self.gate.tools).get_mut(&key) {
            tool.file = Some(FileCall {
                tool_call_id: tool_call_id.to_owned(),
                step: step.step,
                last: step.last,
                reads: matches!(step.op, FileOp::Read { .. }),
                in_step: true,
                read: None,
            });
        }
    }

    /// 正在处理的是文件工具的哪一步（序号、是否最后一步）；shell 命令为 None。
    pub(super) fn step_of(&self, key: &ToolKey) -> Option<(u32, bool)> {
        unpoisoned(&self.gate.tools)
            .get(key)
            .and_then(|tool| tool.file.as_ref())
            .map(|call| (call.step, call.last))
    }

    /// 交出前先登记这一步（动作与目标的真实位置）。记不下来是必要记录失败，按缺口停止 Run。
    pub(super) fn begin_step(
        &self,
        request: &ToolRequest,
        tool_call_id: &str,
        redactor: &Redactor,
    ) -> Result<(), ToolExecResult> {
        let Some(step) = &request.file else {
            return Ok(());
        };
        let target = file_tools::path_of(&step.op).map(|path| {
            let real = file_tools::real_location(Path::new(path));
            redactor.redact(&real.map_or_else(|| path.to_owned(), |p| p.display().to_string()))
        });
        let new = NewToolStep {
            tool_call_id,
            step: step.step,
            op: file_tools::op_name(&step.op),
            target: target.as_deref(),
        };
        self.store()
            .and_then(|mut s| s.begin_tool_step(&new).map_err(|e| e.to_string()))
            .map_err(|e| self.refuse_for_gap(&request.run_id, &format!("文件动作登记失败：{e}")))
    }

    /// 准备好交出之前：写入步先标出该文件正在修改、经未保存缓冲的门控，再取得写入归属与基线；其他步骤沿用本 Run 的
    /// 写入归属（不另取）。
    pub(super) async fn file_write(
        &self,
        request: &ToolRequest,
        step: &FileStep,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &RunScope,
    ) -> Result<(WriteSlot, Option<Busy>), ToolExecResult> {
        let key = (request.run_id.clone(), request.call_id.clone());
        let root = Path::new(&scope.workspace_root);
        match &step.op {
            FileOp::Write { .. } => {
                let (target, rel) = file_tools::written(&step.op, root).expect("写入步有目标");
                let busy =
                    rel.map(|rel| Busy::new(&self.busy, &self.notify, &scope.workspace_id, rel));
                self.buffer_gate(&key, tool_call_id, redactor, scope, target)
                    .await?;
                let write = self.write_batch(request, tool_call_id, redactor).await?;
                Ok((write, busy))
            }
            _ => {
                let slot = unpoisoned(&self.live)
                    .get(&request.run_id)
                    .map(|run| run.write.clone())
                    .ok_or_else(|| failed("Run 不在执行中，命令未执行"))?;
                Ok((slot, None))
            }
        }
    }

    /// 覆盖写入前的未保存门控（票 51）：目标有未保存缓冲时等用户选择（不超时；等待期间停在可继续边界上）。
    /// 该 ToolCall 不能再继续时不再等（门控撤回）、不写入；门控记不下来是必要记录失败。
    async fn buffer_gate(
        &self,
        key: &ToolKey,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &RunScope,
        target: String,
    ) -> Result<(), ToolExecResult> {
        let _parked = Parked::new(self, key);
        let targets = [target];
        tokio::select! {
            chosen = self.buffers.before_overwrite(&scope.workspace_id, Some(&key.0), &targets) => {
                chosen.map(drop).map_err(|e| self.refuse_for_gap(&key.0, &format!("{e}，没有写入")))
            }
            why = self.until_halted(key) => Err(self.not_started(key, tool_call_id, redactor, why)),
        }
    }

    /// 交给执行监督器的命令：shell 为命令原文；文件动作由宿主生成，edit 的写入带上读取时交给 Provider 的内容标识。
    /// 没有命令时（Provider 放弃、写入内容超过上限、edit 没有先读）为原因，这一步以未执行结束。
    pub(super) fn exec_command(
        &self,
        key: &ToolKey,
        request: &ToolRequest,
    ) -> Result<String, String> {
        let Some(step) = &request.file else {
            return Ok(request.command.clone());
        };
        let expected = match (step.tool, &step.op) {
            (FileTool::Edit, FileOp::Write { .. }) => Some(
                unpoisoned(&self.gate.tools)
                    .get(key)
                    .and_then(|tool| tool.file.as_ref()?.read.clone())
                    .ok_or("edit 没有先读到这个文件，没有写入")?,
            ),
            _ => None,
        };
        file_tools::command(&step.op, expected.as_deref())
    }

    /// 读取步成功：记下交给 Provider 的内容，供同一 ToolCall 之后的写入核对。
    pub(super) fn remember_read(&self, key: &ToolKey, end: &ToolEnd, saved: Option<&BlobRef>) {
        let ok = matches!(end, ToolEnd::Exited { exit_code: 0, .. });
        if let Some(call) = unpoisoned(&self.gate.tools)
            .get_mut(key)
            .and_then(|tool| tool.file.as_mut())
            .filter(|call| call.reads && ok)
        {
            call.read = saved.map(|blob| blob.id().to_owned());
        }
    }

    /// 结果可以交还时（持派发锁）：文件工具的 ToolCall 还有后续步骤就留着等下一步，否则撤掉。Run 已不在执行中时也撤掉，
    /// 返回需要以未执行结束的 ToolCall 与原因。
    pub(super) fn hand_back(
        &self,
        tools: &mut HashMap<ToolKey, ToolLife>,
        key: &ToolKey,
    ) -> Option<(String, String, bool)> {
        let continues = tools
            .get(key)
            .and_then(|tool| tool.file.as_ref())
            .is_some_and(|call| !call.last);
        if !continues {
            tools.remove(key);
            return None;
        }
        if let Some(why) = self.not_running(&key.0) {
            let tool = tools.remove(key)?;
            return Some((tool.file?.tool_call_id, why, tool.cancelled));
        }
        // 停在边界上的标记由 [`Parked`] 在交还之后撤下。
        let tool = tools.get_mut(key)?;
        tool.exec = None;
        if let Some(call) = tool.file.as_mut() {
            call.in_step = false;
        }
        None
    }

    /// Run 结束：还在等下一步的文件工具 ToolCall 撤掉，记为后续步骤没有执行。
    pub(super) fn end_waiting_file_calls(&self, run_id: &str, why: &str) {
        let waiting: Vec<(String, bool)> = {
            let mut tools = unpoisoned(&self.gate.tools);
            let keys: Vec<ToolKey> = tools
                .iter()
                .filter(|(key, tool)| {
                    key.0 == run_id && tool.file.as_ref().is_some_and(|call| !call.in_step)
                })
                .map(|(key, _)| key.clone())
                .collect();
            keys.iter()
                .filter_map(|key| {
                    let tool = tools.remove(key)?;
                    Some((tool.file?.tool_call_id, tool.cancelled))
                })
                .collect()
        };
        for (tool_call_id, cancelled) in waiting {
            self.end_file_call(run_id, &tool_call_id, why, cancelled);
        }
    }

    /// 以未执行结束一个文件工具 ToolCall 的后续步骤；`stop_requested`：Provider 是否请求过停止它。
    pub(super) fn end_file_call(
        &self,
        run_id: &str,
        tool_call_id: &str,
        why: &str,
        stop_requested: bool,
    ) {
        let state = ToolEnd::NotStarted {
            detail: format!("{why}，该 ToolCall 的后续步骤没有执行"),
        };
        let end = ToolCallEnd {
            state: &state,
            output: None,
            stop_requested,
            host_stop: Some(why),
            process: None,
        };
        self.write(run_id, |store| store.finish_tool_call(tool_call_id, &end));
        self.changed(run_id);
    }
}

#[cfg(test)]
mod tests;

// 仅附加到隔离测量副本的 run_manager/files.rs；只有内存状态和 UI 通知。
#[cfg(test)]
mod sweep_memory_files {
    use super::*;

    fn call(in_step: bool) -> ToolLife {
        ToolLife {
            file: Some(FileCall {
                tool_call_id: "file-call".into(),
                step: 1,
                last: false,
                reads: false,
                in_step,
                read: None,
            }),
            ..ToolLife::default()
        }
    }

    fn read(step: u32) -> FileStep {
        FileStep {
            tool: FileTool::Read,
            step,
            last: true,
            op: FileOp::Read { path: "notes.md".into() },
        }
    }

    #[test]
    fn only_a_file_call_with_a_finished_previous_step_accepts_the_next_number() {
        assert!(!ToolLife::default().take_step(&read(2)), "shell call has no file steps");
        for (in_step, incoming) in [(true, 2), (false, 3)] {
            let mut life = call(in_step);
            assert!(!life.take_step(&read(incoming)), "busy or out-of-order step is refused");
            let current = life.file.as_ref().unwrap();
            assert_eq!(current.step, 1, "refused step did not advance the call");
            assert_eq!(current.in_step, in_step);
        }
    }

    #[test]
    fn accepted_steps_keep_their_number_kind_and_completion_boundary() {
        let mut life = call(false);
        assert!(life.take_step(&read(2)), "finished file call accepts its next read step");
        let current = life.file.as_ref().unwrap();
        assert_eq!((current.step, current.last, current.reads, current.in_step), (2, true, true, true), "accepted read keeps its number kind and in-step state");
        assert!(!life.take_step(&read(3)), "a second step cannot overtake the current one");

        // 模拟已交还的上一动作，再交下一个普通写动作；不构造 RunManager 或执行文件 I/O。
        life.file.as_mut().unwrap().in_step = false;
        let write = FileStep {
            tool: FileTool::Write,
            step: 3,
            last: false,
            op: FileOp::Write { path: "notes.md".into(), content: "new".into() },
        };
        assert!(life.take_step(&write), "finished file call accepts its next write step");
        let current = life.file.as_ref().unwrap();
        assert_eq!((current.step, current.last, current.reads, current.in_step), (3, false, false, true));
    }

    #[test]
    fn finishing_one_writer_keeps_the_other_writers_busy_and_announces_the_remaining_paths() {
        let busy = BusyMap::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let notify: Notify = Arc::new(move |event| {
            if let UiEvent::FilesBusy(paths) = event {
                sink.lock().unwrap().push(paths);
            }
        });
        let first = Busy::new(&busy, &notify, "workspace", "same.md".into());
        let second = Busy::new(&busy, &notify, "workspace", "same.md".into());
        let other = Busy::new(&busy, &notify, "workspace", "other.md".into());
        drop(first);
        assert_eq!(busy_in(&busy, "workspace").paths, ["other.md", "same.md"], "finishing one writer keeps both active paths");
        drop(second);
        let remaining = busy_in(&busy, "workspace");
        assert_eq!(remaining.paths, ["other.md"]);
        assert_eq!(seen.lock().unwrap().last(), Some(&remaining));
        drop(other);
        assert!(busy_in(&busy, "workspace").paths.is_empty());
    }
}
