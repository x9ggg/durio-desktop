//! 统一并发调度器与持久化 Run 队列（票 173）：
//! - 在单一协调锁 `queue` 下原子核对：全局并发上限（1–4，默认 2）、重叠 `WriteScope` 互斥、
//!   `run_queue` CAS（`queued → claiming → starting → dispatched`）、暂停恢复优先于同目录排队项、
//!   满盘门禁与退出冻结；
//! - 目录 A 阻塞（持锁、待恢复或有在途认领）时跳过目录 A 并继续调度无关目录 B；
//! - 取消与认领竞态：取消早于 `starting` 时取消胜出（零 Provider 启动）；已进入 `starting`/`dispatched` 时
//!   平滑转入 `stop_run`；
//! - 退出流程先冻结队列调度、再取消未交出排队项并停 Run，确保释放槽位绝不启动新排队项。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use durio_protocol::app::{
    ExecutionOccupancy, ExecutionSettings, ModelParameters, ParameterSource, ProviderBinding,
    QueueItemState, QueueReorderDirection, QueuedRunView, RunAcceptance, RunFailureStage,
    RunStatus,
};
use durio_protocol::control::{HostFrame, PI_SDK_PROVIDER, RunContext, RunModel};

use super::{
    ADAPTER_LIMITS, EventStream, LiveRun, Route, RunManager, SupervisorSlot, UiEvent, WriteSlot,
    mint_token,
};
use crate::shared::unpoisoned;
use crate::store::{ClaimedQueueItem, CoreStore, NewQueuedRun, TurnInput};
use crate::turn_context;
use crate::write_lease::WriteScope;

/// 已暂停并回收并发槽位的 Run 请求继续时，若此刻并发槽位已满或同目录被占用，则在此排队并优先于 `run_queue`。
#[derive(Debug, Clone)]
pub(super) struct PendingResume {
    pub(super) run_id: String,
    pub(super) workspace_id: String,
    pub(super) pause_id: String,
    pub(super) epoch: u64,
    pub(super) revocation_gen: u64,
    pub(super) scope: WriteScope,
    pub(super) needs_lease: bool,
}

/// 统一队列调度器的单一协调锁内状态（锁序位于 `lifecycle.state` 之下、`gate.tools`/`live`/`store` 之上）。
#[derive(Default)]
pub(super) struct QueueSchedulerState {
    pub(super) frozen_for_quit: bool,
    pub(super) claiming_scopes: HashMap<String, WriteScope>,
    pub(super) cancelling_claims: HashSet<String>,
    pub(super) stop_after_dispatch: HashSet<String>,
    pub(super) pending_resumes: Vec<PendingResume>,
    pub(super) resuming_scopes: HashMap<String, WriteScope>,
}

/// 在 `accept_new` 内部由协调锁返回的调度决定：立刻派发，或带明确等待原因进入 `run_queue`。
pub(super) enum StartSchedule {
    DispatchNow,
    Queue { wait_reason: String },
}

fn scope_for_workspace(store: &CoreStore, workspace_id: &str, fallback_root: &str) -> WriteScope {
    match store.run_target_workspace(workspace_id) {
        Ok(crate::store::RunTargetLookup::Ready(target)) => {
            WriteScope::new(target.workspace.root_path, target.identity)
        }
        _ => WriteScope::new(fallback_root, None),
    }
}

impl RunManager {
    /// 读取全局并发上限设置（1–4，默认 2）。
    pub fn execution_settings(&self) -> Result<ExecutionSettings, String> {
        self.store()?
            .execution_settings()
            .map_err(|e| format!("读取执行并发设置失败：{e}"))
    }

    /// 读取应用全局权威并发槽位占用与上限（单源取自宿主协调锁内 `active_slot_count_locked`，票 173）。
    pub fn execution_occupancy(&self) -> Result<ExecutionOccupancy, String> {
        let qs = unpoisoned(&self.queue);
        let max = self
            .store()?
            .execution_settings()
            .map_err(|e| format!("读取执行并发设置失败：{e}"))?
            .max_concurrent_runs;
        let active = u32::try_from(self.active_slot_count_locked(&qs)).unwrap_or(u32::MAX);
        Ok(ExecutionOccupancy { active, max })
    }

    /// 更新全局并发上限（1–4；调低绝不杀死在途 Run，调高立即唤醒队列调度器）。
    pub fn set_max_concurrent_runs(&self, limit: u8) -> Result<ExecutionSettings, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        let updated = self.store()?.set_max_concurrent_runs(limit)?;
        self.emit_queue_changed();
        self.wake_queue_scheduler();
        Ok(updated)
    }

    /// 列出活跃排队项（`queued`/`claiming`/`starting`/`reconcile_needed`）；可按项目过滤。
    pub fn list_queued_runs(&self, project_id: Option<&str>) -> Result<Vec<QueuedRunView>, String> {
        self.store()?
            .list_active_queue(project_id)
            .map_err(|e| format!("读取排队中的 Run 失败：{e}"))
    }

    /// 调整某条 `queued` 项在队列中的顺序（上移／下移）。
    pub fn reorder_queued_run(
        &self,
        queue_id: &str,
        direction: QueueReorderDirection,
    ) -> Result<QueuedRunView, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        let item = {
            let _qs = unpoisoned(&self.queue);
            self.store()?
                .reorder_queued_run(queue_id, direction)
                .map_err(|e| format!("调整排队顺序失败：{e}"))?
                .into_iter()
                .find(|item| item.id == queue_id)
                .ok_or_else(|| "排队项不存在".to_owned())?
        };
        self.emit_queue_changed();
        self.wake_queue_scheduler();
        Ok(item)
    }

    /// 崩溃重启后由用户明确确认启动一条保留在队列中的 `queued` 项（清除 `needs_user_confirm` 并唤醒调度）。
    pub fn confirm_queued_run(&self, queue_id: &str) -> Result<QueuedRunView, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        self.storage_full.preflight_app_data()?;
        let item = {
            let _qs = unpoisoned(&self.queue);
            self.store()?
                .confirm_queued_run(queue_id)
                .map_err(|e| format!("确认启动排队项失败：{e}"))?
                .ok_or_else(|| "排队项不存在".to_owned())?
        };
        self.emit_queue_changed();
        self.wake_queue_scheduler();
        Ok(item)
    }

    /// 取消一条排队项（竞态单胜者）：
    /// - 仍为 `queued`／`reconcile_needed`／尚未进入 `starting` 的 `claiming`：取消胜出、零 Provider 启动；
    /// - 已进入 `starting` 或 `dispatched`：启动胜出，平滑转入 `stop_run`。
    pub fn cancel_queued_run(self: &Arc<Self>, queue_id: &str) -> Result<QueuedRunView, String> {
        if self.store()?.is_corrupt_halted() {
            return Err(crate::store::STORE_CORRUPT_WRITE_HALT_MSG.to_owned());
        }
        let (item, stop_run_id) = self.cancel_queued_under_lock(queue_id)?;
        if let Some(run_id) = stop_run_id {
            let _ = self.stop_run(&run_id);
        }
        self.emit_queue_changed();
        self.wake_queue_scheduler();
        Ok(item)
    }

    fn cancel_queued_under_lock(
        &self,
        queue_id: &str,
    ) -> Result<(QueuedRunView, Option<String>), String> {
        self.cancel_queued_under_lock_with_reason(queue_id, "用户已取消排队中的 Run")
    }

    pub(super) fn cancel_queued_under_lock_with_reason(
        &self,
        queue_id: &str,
        reason: &str,
    ) -> Result<(QueuedRunView, Option<String>), String> {
        let mut qs = unpoisoned(&self.queue);
        let current = self
            .store()?
            .queue_item(queue_id)
            .map_err(|e| format!("读取排队项失败：{e}"))?
            .ok_or_else(|| "排队项不存在".to_owned())?;
        match current.state {
            QueueItemState::Queued | QueueItemState::ReconcileNeeded => {
                let (updated, _) = self
                    .store()?
                    .cancel_queued_run(queue_id, reason)
                    .map_err(|e| format!("取消排队项失败：{e}"))?
                    .ok_or_else(|| "排队项不存在".to_owned())?;
                Ok((updated, None))
            }
            QueueItemState::Claiming => self.cancel_claiming_under_lock(&mut qs, queue_id, reason),
            QueueItemState::Starting => {
                if qs.claiming_scopes.contains_key(queue_id) {
                    qs.stop_after_dispatch.insert(queue_id.to_owned());
                    Ok((current, None))
                } else {
                    let (updated, cancelled) = self
                        .store()?
                        .cancel_unlaunched_queued_run(queue_id, reason)
                        .map_err(|e| format!("取消未启动排队项失败：{e}"))?
                        .ok_or_else(|| "排队项不存在".to_owned())?;
                    let run_id = (!cancelled).then(|| updated.run_id.clone()).flatten();
                    Ok((updated, run_id))
                }
            }
            QueueItemState::Dispatched => {
                let run_id = current.run_id.clone();
                Ok((current, run_id))
            }
            QueueItemState::Cancelled => Ok((current, None)),
        }
    }

    fn cancel_claiming_under_lock(
        &self,
        qs: &mut QueueSchedulerState,
        queue_id: &str,
        reason: &str,
    ) -> Result<(QueuedRunView, Option<String>), String> {
        qs.cancelling_claims.insert(queue_id.to_owned());
        let (updated, cancelled) = self
            .store()?
            .cancel_claiming_queued_run(queue_id, reason)
            .map_err(|e| format!("取消认领中排队项失败：{e}"))?
            .ok_or_else(|| "排队项不存在".to_owned())?;
        if cancelled {
            qs.claiming_scopes.remove(queue_id);
            return Ok((updated, None));
        }
        qs.stop_after_dispatch.insert(queue_id.to_owned());
        let run_id = updated.run_id.clone();
        Ok((updated, run_id))
    }

    /// 退出前冻结队列调度器：必须在停止 Run 之前调用，确保释放槽位时绝不启动新排队项。
    pub(crate) fn freeze_queue_for_quit(&self) {
        unpoisoned(&self.queue).frozen_for_quit = true;
    }

    /// 退出取消后解冻队列调度器并重新唤醒。
    pub(crate) fn unfreeze_queue_after_quit(&self) {
        unpoisoned(&self.queue).frozen_for_quit = false;
        self.wake_queue_scheduler();
    }

    /// 确认退出时取消全部未交出 `queued` 项，同时对在途 `claiming`/`starting` 项登记停止意图，
    /// 即使满盘写库失败或某项已进入 `starting` 也绝不放行未停止的新 Run（票 173）。
    pub(crate) fn cancel_queued_for_quit(
        self: &Arc<Self>,
        reason: &str,
    ) -> Result<Vec<String>, String> {
        let mut dispatched_to_stop = Vec::new();
        let mut first_err: Option<String> = None;
        let cancelled = {
            let mut qs = unpoisoned(&self.queue);
            qs.frozen_for_quit = true;
            let claiming: Vec<String> = qs.claiming_scopes.keys().cloned().collect();
            for id in &claiming {
                qs.cancelling_claims.insert(id.clone());
                // 先登记 stop_after_dispatch，确保即便后续写库因满盘失败或该项已推进至 starting，
                // commit_claimed_dispatch 完成后也必立即停止该 Run。
                qs.stop_after_dispatch.insert(id.clone());
            }
            let mut ids = Vec::new();
            match self.store() {
                Ok(mut store) => {
                    match store.cancel_all_queued_for_quit(reason) {
                        Ok(cancelled_queued) => ids.extend(cancelled_queued),
                        Err(e) => {
                            store.observe_sqlite_error(&e, "退出时取消排队项失败");
                            first_err.get_or_insert_with(|| format!("退出时取消排队项失败：{e}"));
                        }
                    }
                    for id in claiming {
                        match store.cancel_claiming_queued_run(&id, reason) {
                            Ok(Some((_, true))) => {
                                qs.claiming_scopes.remove(&id);
                                qs.cancelling_claims.remove(&id);
                                qs.stop_after_dispatch.remove(&id);
                                ids.push(id);
                            }
                            Ok(Some((view, false))) => {
                                if let Some(run_id) = view.run_id {
                                    dispatched_to_stop.push(run_id);
                                }
                            }
                            Ok(None) => {}
                            Err(e) => {
                                store.observe_sqlite_error(&e, "退出时取消认领中排队项失败");
                                first_err.get_or_insert_with(|| {
                                    format!("退出时取消认领中排队项失败：{e}")
                                });
                            }
                        }
                    }
                }
                Err(lock_err) => {
                    first_err.get_or_insert(lock_err);
                }
            }
            ids
        };
        for run_id in dispatched_to_stop {
            if let Err(err) = self.stop_run(&run_id) {
                first_err.get_or_insert(err);
            }
        }
        if !cancelled.is_empty() {
            self.emit_queue_changed();
        }
        if let Some(err) = first_err {
            return Err(err);
        }
        Ok(cancelled)
    }

    pub(super) fn wake_queue_scheduler(&self) {
        self.queue_wakeup.send_modify(|n| *n = n.wrapping_add(1));
    }

    pub(super) fn emit_queue_changed(&self) {
        (self.notify)(UiEvent::QueueChanged);
    }

    /// 清理某个已结束／已停止／审批已撤销 Run 在队列调度器中的待恢复登记。
    pub(super) fn clear_resume_queue_state(&self, run_id: &str) {
        let mut qs = unpoisoned(&self.queue);
        qs.pending_resumes.retain(|r| r.run_id != run_id);
        qs.resuming_scopes.remove(run_id);
        if let Some(run) = unpoisoned(&self.live).get_mut(run_id) {
            run.resuming_slot_claimed = false;
        }
    }

    /// 清理指定 Workspace 下全部 Run 在队列调度器中的待恢复登记（删除 Workspace 规则时，票 172／173）。
    pub(super) fn clear_workspace_resume_queue_state(&self, workspace_id: &str) -> Vec<String> {
        let mut qs = unpoisoned(&self.queue);
        let mut removed = Vec::new();
        qs.pending_resumes.retain(|r| {
            if r.workspace_id == workspace_id {
                removed.push(r.run_id.clone());
                false
            } else {
                true
            }
        });
        let mut live = unpoisoned(&self.live);
        for (run_id, run) in live.iter_mut() {
            if run.workspace_id == workspace_id
                && (qs.resuming_scopes.remove(run_id).is_some() || run.resuming_slot_claimed)
            {
                run.resuming_slot_claimed = false;
                if !removed.contains(run_id) {
                    removed.push(run_id.clone());
                }
            }
        }
        removed
    }

    /// 当前实际占用并发槽位的数量（须在持 `self.queue` 锁时调用）：
    /// - 所有处于 `live` 中且未进入「已确认停驻且无保留租约原因」的 Run（含运行中、暂停中、持锁暂停、断连仍未收束、正在恢复）；
    /// - 加上当前正在认领／启动的 `claiming_scopes` 数量。
    pub(super) fn active_slot_count_locked(&self, qs: &QueueSchedulerState) -> usize {
        let pauses = unpoisoned(&self.gate.pauses);
        let live = unpoisoned(&self.live);
        let live_slots = live
            .iter()
            .filter(|(run_id, run)| {
                if run.resuming_slot_claimed {
                    return true;
                }
                match pauses.get(run_id.as_str()) {
                    None => true,
                    Some(gate) => !gate.settled || gate.lease_hold_reason.is_some(),
                }
            })
            .count();
        live_slots + qs.claiming_scopes.len()
    }

    /// 检查给定 `WriteScope` 此刻是否因同目录写入占用／待恢复／在途认领而被阻塞。
    pub(super) fn scope_block_reason(
        &self,
        qs: &QueueSchedulerState,
        scope: &WriteScope,
        ignore_queue_id: Option<&str>,
        ignore_resume_run: Option<&str>,
    ) -> Option<&'static str> {
        if self.writes.has_overlapping_hold(scope) {
            return Some("同目录已有写入占用，等待释放后自动启动");
        }
        if qs
            .claiming_scopes
            .iter()
            .any(|(id, other)| Some(id.as_str()) != ignore_queue_id && other.overlaps(scope))
        {
            return Some("同目录已有排队项正在启动，等待安全交接");
        }
        if qs
            .pending_resumes
            .iter()
            .any(|r| Some(r.run_id.as_str()) != ignore_resume_run && r.scope.overlaps(scope))
            || qs
                .resuming_scopes
                .iter()
                .any(|(id, other)| Some(id.as_str()) != ignore_resume_run && other.overlaps(scope))
        {
            return Some("同目录有已暂停任务正在等待恢复，恢复优先");
        }
        None
    }

    /// 在 `start_run` 提交临界区内判定应立刻派发还是进入持久化 `run_queue`。
    pub(super) fn decide_start_schedule(
        &self,
        qs: &QueueSchedulerState,
        scope: &WriteScope,
    ) -> Result<StartSchedule, String> {
        if qs.frozen_for_quit {
            return Err("应用正在退出，不再启动新的执行".into());
        }
        if let Some(reason) = self.scope_block_reason(qs, scope, None, None) {
            return Ok(StartSchedule::Queue {
                wait_reason: reason.to_owned(),
            });
        }
        let cap = self
            .store()?
            .execution_settings()
            .map_err(|e| format!("读取并发上限设置失败：{e}"))?
            .max_concurrent_runs as usize;
        let active = self.active_slot_count_locked(qs);
        if active >= cap {
            return Ok(StartSchedule::Queue {
                wait_reason: format!("已达并发上限（当前 {active}/{cap}），等待空闲槽位"),
            });
        }
        Ok(StartSchedule::DispatchNow)
    }

    /// 提交入队事务（`run_queue` + `session`/`task`/`turn`/`turn_context` + `command_receipt`）。
    pub(super) fn enqueue_once(
        &self,
        new: NewQueuedRun<'_>,
        turn: &TurnInput<'_>,
        receipt: &crate::store::CommandReceipt<'_>,
    ) -> Result<Option<QueuedRunView>, String> {
        match self.store()?.enqueue_run_once(new, turn, receipt) {
            Ok(item) => Ok(Some(item)),
            Err(crate::store::AcceptError::KeyTaken) => Ok(None),
            Err(refused) => Err(super::refusal(refused)),
        }
    }

    /// 统一调度循环入口（由 `drive` 在 `writes_changed` 或 `queue_wakeup` 时调用）：
    /// 1. 优先唤醒已暂停且请求继续的 `pending_resumes`（恢复优先于同目录新排队项，避免饥饿）；
    /// 2. 在剩余并发槽位内按队列顺序认领并派发 `run_queue` 项，遇到被同目录阻塞的项时跳过并调度无关目录。
    pub(super) fn schedule_queued_runs(self: &Arc<Self>) {
        self.drain_pending_resumes();
        self.drain_run_queue();
    }

    fn drain_pending_resumes(self: &Arc<Self>) {
        if !self.execution_gate.can_dispatch() {
            return;
        }
        loop {
            if !self.execution_gate.can_dispatch() {
                return;
            }
            let next = {
                let mut qs = unpoisoned(&self.queue);
                if qs.frozen_for_quit || qs.pending_resumes.is_empty() {
                    return;
                }
                let Ok(cap) = self
                    .store()
                    .and_then(|s| s.execution_settings().map_err(|e| e.to_string()))
                    .map(|s| s.max_concurrent_runs as usize)
                else {
                    return;
                };
                let active = self.active_slot_count_locked(&qs);
                if active >= cap {
                    return;
                }
                let idx = qs
                    .pending_resumes
                    .iter()
                    .position(|r| !r.needs_lease || !self.writes.has_overlapping_hold(&r.scope));
                let Some(idx) = idx else {
                    return;
                };
                let pending = qs.pending_resumes.remove(idx);
                if let Some(run) = unpoisoned(&self.live).get_mut(&pending.run_id) {
                    run.resuming_slot_claimed = true;
                }
                if pending.needs_lease {
                    qs.resuming_scopes
                        .insert(pending.run_id.clone(), pending.scope.clone());
                }
                pending
            };
            self.complete_pending_resume(next);
        }
    }

    fn drain_run_queue(self: &Arc<Self>) {
        if !self.supervisors.lifecycle.is_idle_accepting() {
            return;
        }
        if self.storage_full.preflight_app_data().is_err() {
            return;
        }
        if !self.execution_gate.can_dispatch() {
            return;
        }
        let status = self.gateway.status().borrow().status.clone();
        if !matches!(status, durio_protocol::app::GatewayStatus::Connected { .. }) {
            return;
        }
        // 单轮清扫内跳过准备或派发失败的项，避免不可调度项反复回退并无限自旋阻塞 drive()，
        // 同时让后续无关目录 B 的排队项继续被调度（票 173）。
        let mut skipped: HashSet<String> = HashSet::new();
        loop {
            if !self.supervisors.lifecycle.is_idle_accepting()
                || self.storage_full.is_active()
                || !self.execution_gate.can_dispatch()
            {
                return;
            }
            let Some((claimed, scope)) = self.claim_next_schedulable_item(&skipped) else {
                return;
            };
            let queue_id = claimed.id.clone();
            if !self.dispatch_claimed_item(claimed, scope) {
                skipped.insert(queue_id);
            }
        }
    }

    fn claim_next_schedulable_item(
        &self,
        skipped: &HashSet<String>,
    ) -> Option<(ClaimedQueueItem, WriteScope)> {
        let mut qs = unpoisoned(&self.queue);
        if qs.frozen_for_quit {
            return None;
        }
        let (cap, items, scopes) = {
            let store = self.store().ok()?;
            if store.is_corrupt_halted() {
                return None;
            }
            let cap = store.execution_settings().ok()?.max_concurrent_runs as usize;
            let items = store.schedulable_queued_items().ok()?;
            let scopes: Vec<WriteScope> = items
                .iter()
                .map(|item| scope_for_workspace(&store, &item.workspace_id, &item.workspace_root))
                .collect();
            (cap, items, scopes)
        };
        let active = self.active_slot_count_locked(&qs);
        let mut reason_updates: Vec<(String, String)> = Vec::new();
        let mut chosen: Option<(String, WriteScope)> = None;

        for (item, scope) in items.into_iter().zip(scopes) {
            if skipped.contains(&item.id) {
                continue;
            }
            if let Some(reason) = self.scope_block_reason(&qs, &scope, Some(&item.id), None) {
                if item.wait_reason.as_deref() != Some(reason) {
                    reason_updates.push((item.id, reason.to_owned()));
                }
                continue;
            }
            if active >= cap {
                let reason = format!("已达并发上限（当前 {active}/{cap}），等待空闲槽位");
                if item.wait_reason.as_deref() != Some(reason.as_str()) {
                    reason_updates.push((item.id, reason));
                }
                continue;
            }
            if self
                .preflight_run_volumes(Path::new(&item.workspace_root))
                .is_err()
            {
                continue;
            }
            chosen = Some((item.id, scope));
            break;
        }

        if let Ok(mut store) = self.store() {
            for (id, reason) in reason_updates {
                let _ = store.update_queue_wait_reason(&id, &reason);
            }
            if let Some((queue_id, scope)) = chosen
                && let Ok(Some(claimed)) = store.cas_claim_queued_run(&queue_id)
            {
                qs.claiming_scopes.insert(queue_id, scope.clone());
                return Some((claimed, scope));
            }
        }
        None
    }

    fn dispatch_claimed_item(
        self: &Arc<Self>,
        claimed: ClaimedQueueItem,
        scope: WriteScope,
    ) -> bool {
        #[cfg(test)]
        if let Some(hook) = self.queue_claim_seam.get() {
            hook(&claimed.id);
        }
        let status = self.gateway.status().borrow().status.clone();
        let selected = self.model_now();
        let prepared = match self.prepare_claimed_dispatch(&claimed, &selected, &status) {
            Ok(v) => v,
            Err(reason) => {
                self.abort_or_revert_claim(&claimed.id, &reason);
                return false;
            }
        };
        let Ok(admission) = self.supervisors.lifecycle.enter() else {
            self.abort_or_revert_claim(&claimed.id, "应用正在退出，暂停启动");
            return false;
        };
        let dispatch_result =
            admission.commit(|| self.commit_claimed_dispatch(&claimed, scope, prepared));
        self.finish_claimed_dispatch(&claimed.id, dispatch_result)
    }

    #[allow(clippy::type_complexity)]
    fn commit_claimed_dispatch(
        &self,
        claimed: &ClaimedQueueItem,
        scope: WriteScope,
        prepared: (
            ProviderBinding,
            String,
            String,
            Vec<durio_protocol::control::PriorTurn>,
            turn_context::RuntimeContext,
            Option<i64>,
            crate::model_service::Upstream,
        ),
    ) -> Result<Option<(HostFrame, String, bool)>, String> {
        let (
            mut binding,
            provider_state_dir,
            prompt_text,
            history,
            runtime_ctx,
            service_id,
            upstream,
        ) = prepared;
        self.preflight_run_volumes(Path::new(&claimed.workspace_root))?;
        let mut qs = unpoisoned(&self.queue);
        if !self.advance_claim_to_starting(&mut qs, &claimed.id)? {
            return Ok(None);
        }
        #[cfg(test)]
        if let Some(hook) = self.queue_starting_seam.get() {
            drop(qs);
            hook(&claimed.id);
            qs = unpoisoned(&self.queue);
        }
        let run_id = uuid::Uuid::now_v7().to_string();
        let endpoint = self.relay.endpoint(&run_id);
        binding.relay_endpoint = endpoint.clone();
        let accepted = self
            .store()?
            .dispatch_starting_queue_item(&claimed.id, &run_id, &binding)
            .map_err(super::refusal)?;
        let token = self.relay.open_run(&run_id, upstream);
        let tool_output_token = mint_token();
        self.register_dispatched_live_run(
            &run_id,
            &claimed.workspace_id,
            &accepted.workspace_root,
            scope,
            service_id,
            runtime_ctx.rules,
            &token,
            &tool_output_token,
        );
        qs.claiming_scopes.remove(&claimed.id);
        let should_stop = qs.stop_after_dispatch.remove(&claimed.id) || qs.frozen_for_quit;
        let frame = HostFrame::StartRun {
            run_id: run_id.clone(),
            provider: PI_SDK_PROVIDER.into(),
            workspace_root: accepted.workspace_root,
            provider_state_dir,
            input: prompt_text,
            context: RunContext {
                instructions: runtime_ctx.instructions,
                project_facts: runtime_ctx.project_facts,
                history,
            },
            model: Box::new(RunModel {
                id: binding.model_id,
                api: binding.protocol,
                base_url: endpoint,
                relay_token: self.token_for_gateway(token),
                limits: ADAPTER_LIMITS,
            }),
            tool_output_token,
        };
        Ok(Some((frame, run_id, should_stop)))
    }

    fn advance_claim_to_starting(
        &self,
        qs: &mut QueueSchedulerState,
        queue_id: &str,
    ) -> Result<bool, String> {
        if qs.frozen_for_quit || qs.cancelling_claims.remove(queue_id) {
            qs.claiming_scopes.remove(queue_id);
            let _ = self
                .store()?
                .cancel_claiming_queued_run(queue_id, "排队项已取消，未启动");
            return Ok(false);
        }
        let marked = self
            .store()?
            .cas_mark_queue_starting(queue_id)
            .map_err(|e| format!("推进排队项至 starting 失败：{e}"))?;
        if !marked {
            qs.claiming_scopes.remove(queue_id);
        }
        Ok(marked)
    }

    #[allow(clippy::too_many_arguments)]
    fn register_dispatched_live_run(
        &self,
        run_id: &str,
        workspace_id: &str,
        workspace_root: &str,
        write_scope: WriteScope,
        service_id: Option<i64>,
        rules: std::sync::Arc<crate::instructions::rules::RunRuleTracker>,
        token: &str,
        tool_output_token: &str,
    ) {
        unpoisoned(&self.live).insert(
            run_id.to_owned(),
            LiveRun {
                output: String::new(),
                redactor: self.redactor().with(token).with(tool_output_token),
                workspace_id: workspace_id.to_owned(),
                workspace_root: workspace_root.to_owned(),
                write_scope,
                write: WriteSlot::default(),
                supervisor: SupervisorSlot::default(),
                tool_output_token: tool_output_token.to_owned(),
                reads: Vec::new(),
                events: EventStream::new(),
                service_id,
                rules,
                dispatch_epoch: 1,
                resume_reservation: None,
                pause_snapshot: None,
                drift_invalidation: None,
                resuming_slot_claimed: false,
            },
        );
    }

    fn finish_claimed_dispatch(
        self: &Arc<Self>,
        queue_id: &str,
        dispatch_result: Result<Option<(HostFrame, String, bool)>, String>,
    ) -> bool {
        match dispatch_result {
            Ok(Some((frame, dispatched_run_id, should_stop))) => {
                if let Err(reason) = self.gateway.send(frame) {
                    let failed = RunStatus::Failed {
                        stage: RunFailureStage::Dispatch,
                        detail: reason,
                    };
                    self.end_run(&dispatched_run_id, &failed, None);
                } else if should_stop {
                    let _ = self.stop_run(&dispatched_run_id);
                }
                self.changed(&dispatched_run_id);
                self.emit_queue_changed();
                true
            }
            Ok(None) => {
                self.emit_queue_changed();
                false
            }
            Err(reason) => {
                self.abort_or_revert_claim(queue_id, &reason);
                false
            }
        }
    }

    fn abort_or_revert_claim(&self, queue_id: &str, reason: &str) {
        let mut qs = unpoisoned(&self.queue);
        qs.claiming_scopes.remove(queue_id);
        let cancelling = qs.cancelling_claims.remove(queue_id);
        let stopping = qs.stop_after_dispatch.remove(queue_id);
        let should_cancel = cancelling || stopping || qs.frozen_for_quit;
        match self.store() {
            Ok(mut store) => {
                if should_cancel {
                    if let Err(e) =
                        store.cancel_unlaunched_queued_run(queue_id, "排队项已取消，未启动")
                    {
                        store.observe_sqlite_error(&e, "取消未启动排队项失败");
                        let problem = format!("排队项 {queue_id} 取消未启动状态写入失败：{e}");
                        eprintln!("[durio] {problem}");
                        self.completion.record_problem(problem);
                    }
                } else if let Err(e) = store.revert_unlaunched_to_queued(queue_id, reason) {
                    store.observe_sqlite_error(&e, "回退未启动排队项失败");
                    let problem = format!("排队项 {queue_id} 回退排队状态写入失败：{e}");
                    eprintln!("[durio] {problem}");
                    self.completion.record_problem(problem);
                }
            }
            Err(lock_err) => {
                let problem = format!("排队项 {queue_id} 无法锁定核心库回退：{lock_err}");
                eprintln!("[durio] {problem}");
                self.completion.record_problem(problem);
            }
        }
        drop(qs);
        self.emit_queue_changed();
    }

    #[allow(clippy::type_complexity)]
    fn prepare_claimed_dispatch(
        &self,
        claimed: &ClaimedQueueItem,
        selected: &Result<Option<crate::model_service::ModelService>, String>,
        status: &durio_protocol::app::GatewayStatus,
    ) -> Result<
        (
            ProviderBinding,
            String,
            String,
            Vec<durio_protocol::control::PriorTurn>,
            turn_context::RuntimeContext,
            Option<i64>,
            crate::model_service::Upstream,
        ),
        String,
    > {
        let (
            Route {
                service: model,
                provider,
            },
            target,
        ) = self.admit(selected, &claimed.workspace_id, status)?;
        self.preflight_run_volumes(Path::new(&target.root))?;

        let provider_state_dir = self
            .area
            .provider_dir(&provider.id, &claimed.workspace_id)
            .map_err(|e| format!("无法准备 Provider 私有状态目录：{e}"))?;
        let provider_state_dir = provider_state_dir
            .to_str()
            .ok_or_else(|| "Provider 私有状态目录路径不是有效的 UTF-8".to_owned())?
            .to_owned();

        let prompt_text = match &claimed.prompt_blob {
            Some(blob_id) => self
                .blobs
                .get_verified(blob_id)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .map_err(|e| format!("读取排队 Turn 的用户消息失败：{e}"))?,
            None => claimed.input.clone(),
        };

        let history = self.history_before_turn(&claimed.task_id, &claimed.turn_id)?;
        let (global_instructions, file_overrides, attachment_paths) = {
            let store = self.store()?;
            let global = store
                .global_instructions()
                .map_err(|e| format!("读取全局指令失败：{e}"))?;
            let overrides = store
                .workspace_instruction_overrides(&target.id)
                .map_err(|e| format!("读取说明文件开关失败：{e}"))?;
            let paths = store
                .turn_attachment_paths(&claimed.turn_id, &claimed.workspace_id)
                .map_err(|e| format!("读取排队 Turn 附件路径失败：{e}"))?;
            (global, overrides, paths)
        };
        let redactor = self.redactor();
        let plan = crate::verification::draft_with_options(
            &self.store,
            Path::new(&target.root),
            Some(&claimed.task_id),
            &claimed.input,
            &redactor,
            !target.instructions_disabled,
            &file_overrides,
        )
        .ok();
        let plan_brief = plan.as_ref().map(|p| crate::verification::brief(&p.items));
        let runtime_ctx = turn_context::prepare_runtime_context(
            turn_context::TargetContext {
                workspace_id: Some(&target.id),
                root: Path::new(&target.root),
                instructions_disabled: target.instructions_disabled,
                global_instructions: Some(&global_instructions),
                file_overrides: Some(&file_overrides),
                siblings: &target.siblings,
                known_secrets: Some(self.sources.known_secrets()),
            },
            &attachment_paths,
            &redactor,
            plan_brief.as_deref(),
        );
        let binding = ProviderBinding {
            service_id: model.upstream().service_id,
            agent_provider: provider.id.clone(),
            sdk_package: provider.sdk_package.clone(),
            sdk_version: provider.sdk_version.clone(),
            adapter_version: provider.adapter_version.clone(),
            model_service: model.view.label.clone(),
            model_id: model.view.model_id.clone(),
            protocol: model.view.protocol.clone(),
            upstream_base_url: model.view.base_url.clone(),
            relay_endpoint: String::new(),
            credential_source: Some(model.view.credential_source.clone()),
            model_source: Some(model.source.clone()),
            parameters: Some(ModelParameters {
                limits: ADAPTER_LIMITS,
                source: ParameterSource::AdapterDefault,
                rules_version: None,
            }),
        };
        Ok((
            binding,
            provider_state_dir,
            prompt_text,
            history,
            runtime_ctx,
            model.upstream().service_id,
            model.upstream().clone(),
        ))
    }

    fn history_before_turn(
        &self,
        task_id: &str,
        exclude_turn_id: &str,
    ) -> Result<Vec<durio_protocol::control::PriorTurn>, String> {
        let turns = self
            .store()?
            .task_turns(task_id)
            .map_err(|e| format!("读取任务历史失败：{e}"))?;
        turns
            .into_iter()
            .filter(|t| t.turn_id != exclude_turn_id)
            .map(|t| self.prior_turn(t))
            .collect()
    }

    /// 队列调度器回执检查辅助：同幂等键此前既可能是 Run，也可能是尚未派发的 `run_queue` 项。
    pub(super) fn receipted_or_queued(&self, op_id: String) -> Result<RunAcceptance, String> {
        if let Some(detail) = self.run_detail(&op_id)? {
            return Ok(RunAcceptance::Accepted {
                run: detail.run,
                replayed: true,
            });
        }
        if let Some(item) = self
            .store()?
            .queue_item(&op_id)
            .map_err(|e| format!("读取排队记录失败：{e}"))?
        {
            if item.state == QueueItemState::Dispatched
                && let Some(run_id) = item.run_id.as_deref()
            {
                return Ok(match self.run_detail(run_id)? {
                    Some(detail) => RunAcceptance::Accepted {
                        run: detail.run,
                        replayed: true,
                    },
                    None => RunAcceptance::Erased {
                        run_id: run_id.to_owned(),
                    },
                });
            }
            return Ok(RunAcceptance::Queued {
                queue_item: item,
                replayed: true,
            });
        }
        Ok(RunAcceptance::Erased { run_id: op_id })
    }
}
