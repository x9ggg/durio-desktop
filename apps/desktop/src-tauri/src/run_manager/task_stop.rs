//! 任务级停止（`stop_task(task_id, include_background_jobs)`，票 174）。
//!
//! - 覆盖目标 `task_id`（及预留 P3 派生子任务挂钩）下的全部活跃／暂停 Run 与 `run_queue` 排队项，
//!   严格排除 Session Fork 与同 Project 其他 Task；
//! - 返回逐项结构化报告（`stopped` / `stopping` / `cancelledQueued` / `pendingUnsettled` / `skipped` / `failed`）；
//! - `include_background_jobs == false` 时仅单列关联独立后台作业清单而不停止，`true` 时一并停止；
//! - 严格遵守既有全局锁序（先清队列、再停 Run、再按需停关联作业、最后唤醒队列调度器）。

use std::collections::HashSet;
use std::sync::Arc;

use durio_protocol::app::{
    AssociatedBackgroundJob, QueueItemState, StopAnswer, TaskStopItem, TaskStopItemKind,
    TaskStopReport,
};
use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::TerminalAnswer;

use super::RunManager;
use crate::store::TaskJobRecord;

const TASK_STOP_REASON: &str = "任务级停止";

impl RunManager {
    /// 停止指定 Task 下的全部活跃／暂停 Run 与排队项；按 `include_background_jobs` 决定是否连带停止关联后台作业。
    pub fn stop_task(
        self: &Arc<Self>,
        task_id: &str,
        include_background_jobs: bool,
    ) -> Result<TaskStopReport, String> {
        let task_id = task_id.trim();
        if task_id.is_empty() {
            return Err("未指定目标 Task".into());
        }
        let exists = self
            .store()?
            .task_exists(task_id)
            .map_err(|e| format!("查询 Task 失败：{e}"))?;
        if !exists {
            return Err(format!("Task {task_id} 不存在"));
        }

        let mut target_task_ids = vec![task_id.to_owned()];
        target_task_ids.extend(self.derived_subtask_ids(task_id));

        let mut report = TaskStopReport {
            task_id: task_id.to_owned(),
            include_background_jobs,
            stopped: Vec::new(),
            stopping: Vec::new(),
            cancelled_queued: Vec::new(),
            pending_unsettled: Vec::new(),
            skipped: Vec::new(),
            failed: Vec::new(),
            associated_background_jobs: Vec::new(),
        };

        // 1. 先取消该 Task 的全部排队项，避免停止活跃 Run 时立刻把同 Task 排队项派发到空槽位。
        let dispatched_runs = self.stop_task_queued(&target_task_ids, &mut report)?;

        // 2. 停止该 Task 的全部未结束 Run（含活跃与已暂停），并如实报告已结束 Run 的未决非作业进程。
        self.stop_task_runs(&target_task_ids, dispatched_runs, &mut report)?;

        // 3. 盘点并按开关处置该 Task 的关联后台作业。
        self.stop_task_jobs(&target_task_ids, include_background_jobs, &mut report)?;

        self.wake_queue_scheduler();
        Ok(report)
    }

    /// P3 派生子任务扩展挂钩：当前 P2 无派生子任务关系，默认为空（绝不跨入 Session Fork 或同 Project 其他 Task）。
    fn derived_subtask_ids(&self, _task_id: &str) -> Vec<String> {
        Vec::new()
    }

    fn stop_task_queued(
        &self,
        target_task_ids: &[String],
        report: &mut TaskStopReport,
    ) -> Result<Vec<(String, String)>, String> {
        let queued_items = self
            .store()?
            .active_queue_items_for_tasks(target_task_ids)
            .map_err(|e| format!("读取 Task 排队项失败：{e}"))?;
        let mut dispatched_runs = Vec::new();
        let had_items = !queued_items.is_empty();
        for item in queued_items {
            let label = item_label(&item.input, &item.id);
            match self.cancel_queued_under_lock_with_reason(&item.id, TASK_STOP_REASON) {
                Ok((updated, Some(run_id))) => {
                    dispatched_runs.push((run_id, item.input));
                    if updated.state == QueueItemState::Cancelled {
                        report.cancelled_queued.push(TaskStopItem {
                            kind: TaskStopItemKind::QueuedRun,
                            id: item.id,
                            label,
                            reason: "已取消排队项".into(),
                        });
                    }
                }
                Ok((updated, None)) => match updated.state {
                    QueueItemState::Cancelled => report.cancelled_queued.push(TaskStopItem {
                        kind: TaskStopItemKind::QueuedRun,
                        id: item.id,
                        label,
                        reason: "已取消排队项".into(),
                    }),
                    QueueItemState::Starting => report.stopping.push(TaskStopItem {
                        kind: TaskStopItemKind::QueuedRun,
                        id: item.id,
                        label,
                        reason: "排队项正在派发，已登记派发完成后立即停止".into(),
                    }),
                    other => report.skipped.push(TaskStopItem {
                        kind: TaskStopItemKind::QueuedRun,
                        id: item.id,
                        label,
                        reason: format!("排队项状态已变为 {other:?}，无需取消"),
                    }),
                },
                Err(reason) => report.failed.push(TaskStopItem {
                    kind: TaskStopItemKind::QueuedRun,
                    id: item.id,
                    label,
                    reason,
                }),
            }
        }
        if had_items {
            self.emit_queue_changed();
        }
        Ok(dispatched_runs)
    }

    fn stop_task_runs(
        self: &Arc<Self>,
        target_task_ids: &[String],
        dispatched_runs: Vec<(String, String)>,
        report: &mut TaskStopReport,
    ) -> Result<(), String> {
        let mut runs = self
            .store()?
            .task_unfinished_run_ids(target_task_ids)
            .map_err(|e| format!("读取 Task 活跃 Run 失败：{e}"))?;
        let mut seen: HashSet<String> = runs.iter().map(|(id, _)| id.clone()).collect();
        for (run_id, input) in dispatched_runs {
            if seen.insert(run_id.clone()) {
                runs.push((run_id, input));
            }
        }
        for (run_id, input) in runs {
            let label = item_label(&input, &run_id);
            match self.stop_for(&run_id, TASK_STOP_REASON) {
                Ok(StopAnswer::Stopping { .. }) => report.stopping.push(TaskStopItem {
                    kind: TaskStopItemKind::Run,
                    id: run_id,
                    label,
                    reason: "已请求停止，等待进程与 Provider 收束".into(),
                }),
                Ok(StopAnswer::Repeated { .. }) => report.stopping.push(TaskStopItem {
                    kind: TaskStopItemKind::Run,
                    id: run_id,
                    label,
                    reason: "已在停止中，等待收束".into(),
                }),
                Ok(StopAnswer::Ended { .. }) => report.stopped.push(TaskStopItem {
                    kind: TaskStopItemKind::Run,
                    id: run_id,
                    label,
                    reason: "Run 已结束".into(),
                }),
                Err(reason) => report.failed.push(TaskStopItem {
                    kind: TaskStopItemKind::Run,
                    id: run_id,
                    label,
                    reason,
                }),
            }
        }

        let unsettled = self
            .store()?
            .task_unsettled_non_job_processes(target_task_ids)
            .map_err(|e| format!("读取 Task 未决进程失败：{e}"))?;
        for proc in unsettled {
            report.pending_unsettled.push(TaskStopItem {
                kind: TaskStopItemKind::UnsettledProcess,
                id: proc.id,
                label: proc.label,
                reason: proc.detail,
            });
        }
        Ok(())
    }

    fn stop_task_jobs(
        &self,
        target_task_ids: &[String],
        include_background_jobs: bool,
        report: &mut TaskStopReport,
    ) -> Result<(), String> {
        let jobs = self
            .store()?
            .task_associated_background_jobs(target_task_ids)
            .map_err(|e| format!("读取 Task 关联后台作业失败：{e}"))?;
        for job in jobs {
            let state = job_state_label(&job);
            report
                .associated_background_jobs
                .push(AssociatedBackgroundJob {
                    job_id: job.job_id.clone(),
                    instance_id: job.instance_id.clone(),
                    session_id: job.session_id.clone(),
                    command: job.command.clone(),
                    workspace_label: job.workspace_label.clone(),
                    state: state.to_owned(),
                    read_only_verified: job.read_only_verified,
                });
            if !include_background_jobs {
                report.skipped.push(TaskStopItem {
                    kind: TaskStopItemKind::BackgroundJob,
                    id: job.job_id,
                    label: job.command,
                    reason: "默认不连带停止关联后台作业；如需一并收束请使用「停止任务及全部关联后台资源」".into(),
                });
                continue;
            }
            if job.ended_at.is_some() {
                report.pending_unsettled.push(TaskStopItem {
                    kind: TaskStopItemKind::BackgroundJob,
                    id: job.job_id,
                    label: job.command,
                    reason: pending_reason(&job.collection),
                });
                continue;
            }
            match self
                .terminals
                .stop_for_task(&job.instance_id, crate::terminal::TASK_STOP)
            {
                TerminalAnswer::Accepted => report.stopping.push(TaskStopItem {
                    kind: TaskStopItemKind::BackgroundJob,
                    id: job.job_id,
                    label: job.command,
                    reason: "已请求停止关联后台作业".into(),
                }),
                TerminalAnswer::AttemptedUnpersisted { detail, .. } => {
                    report.stopping.push(TaskStopItem {
                        kind: TaskStopItemKind::BackgroundJob,
                        id: job.job_id,
                        label: job.command,
                        reason: detail,
                    });
                }
                TerminalAnswer::Refused { detail } => {
                    self.classify_refused_job_stop(job, detail, report);
                }
            }
        }
        Ok(())
    }

    fn classify_refused_job_stop(
        &self,
        job: TaskJobRecord,
        detail: String,
        report: &mut TaskStopReport,
    ) {
        let latest = self
            .store()
            .ok()
            .and_then(|s| s.terminal_instance(&job.instance_id).ok().flatten());
        match latest {
            Some(record)
                if record.view.instance.ended_at.is_some()
                    && matches!(
                        record.view.instance.collection,
                        Some(ProcessCollection::Collected { .. })
                    ) =>
            {
                report.stopped.push(TaskStopItem {
                    kind: TaskStopItemKind::BackgroundJob,
                    id: job.job_id,
                    label: job.command,
                    reason: "关联后台作业已停止并收束".into(),
                });
            }
            Some(record)
                if record.view.instance.ended_at.is_some()
                    && matches!(
                        record.view.instance.collection,
                        Some(ProcessCollection::Pending { .. })
                    ) =>
            {
                report.pending_unsettled.push(TaskStopItem {
                    kind: TaskStopItemKind::BackgroundJob,
                    id: job.job_id,
                    label: job.command,
                    reason: pending_reason(&record.view.instance.collection),
                });
            }
            _ => report.failed.push(TaskStopItem {
                kind: TaskStopItemKind::BackgroundJob,
                id: job.job_id,
                label: job.command,
                reason: detail,
            }),
        }
    }
}

fn item_label(input: &str, fallback_id: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        fallback_id.to_owned()
    } else {
        trimmed.chars().take(60).collect()
    }
}

fn job_state_label(job: &TaskJobRecord) -> &'static str {
    if job.ended_at.is_some() {
        "pendingUnsettled"
    } else if job.stop_requested_at.is_some() {
        "stopping"
    } else if job.suspended_at.is_some() {
        "suspended"
    } else {
        "running"
    }
}

fn pending_reason(collection: &Option<ProcessCollection>) -> String {
    match collection {
        Some(ProcessCollection::Pending { detail, .. }) => detail.clone(),
        _ => "进程组收束未确认".into(),
    }
}
