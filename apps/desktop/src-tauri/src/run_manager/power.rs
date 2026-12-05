//! 宿主电源休眠／唤醒 5s 核对状态机与 Gateway `Pong` 事件上界核对（票 175）：
//!
//! - `WillSleep`：递增 `power_epoch`、取消未完成唤醒核对、下发高优 `PowerState::Sleeping`、
//!   停止新步骤派发与队列出队（不杀在途进程，不写入假的用户手动暂停，保留既有意图与写入占用）。
//! - `DidWake`（含漏收 `WillSleep` 时直接唤醒）：递增 `power_epoch` 与 `connection_epoch`，
//!   进入 `Rechecking` 核对窗（单源 `WAKE_RECONCILE_WINDOW = 5s`，绝不立即开闸），下发高优
//!   `PowerState::Awake` 与探测 `Ping`，在 Tokio 运行时异步核验：
//!   1. 墙钟过期审批、独立作业授权过期与已撤销模型服务（休眠不冻结墙钟期限）；
//!   2. Gateway 与全部活跃执行监督器的本轮 `epoch` 心跳响应、`(pid, started_micros)` 身份与
//!      `run_event_high_water`／`active_execs` 连续性（缺序号严格记 `TraceGap`，绝不伪造重放）；
//!   3. 严格保留休眠前手动 `Paused`、已受理 `Stopping` 与已挂起 `Suspended` 意图；
//!   4. 二次休眠或退出（`quit`）随时抢占并作废旧核对任务；超时或核对失败转入失联观测／待核对态。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use durio_platform::Platform;
use durio_protocol::control::{HostFrame, HostPowerState, RunEventWater};

use super::{RunManager, SERVICE_REVOKED, seq_range};
use crate::execution_gate::{PowerEvent, PowerPhase};
use crate::shared::unpoisoned;
use crate::supervisor::SupervisorWakeReport;

/// `Pong` 到达时若事件流仍在排空，允许短促等待缓冲 `RunEvent` 追平后再判定序号缺口。
const PONG_DRAIN_GRACE: Duration = Duration::from_millis(250);

/// Gateway 事件上界核对时发现的缺口类别。
enum HighWaterProblem {
    MissingRange {
        run_id: String,
        from: u64,
        to: u64,
    },
    /// 缺口已登记到 `run_event_gap` / `trace_gap`，但该缺口 Run 尚未离开 `self.live`；
    /// 跳过重复写库，同时继续阻止解除 `ObservingDisconnected` 或唤醒核对误判通过（票 175）。
    UnresolvedGap {
        run_id: String,
    },
    LostLiveRun {
        run_id: String,
    },
}

impl RunManager {
    #[cfg(test)]
    pub fn execution_gate(&self) -> &Arc<crate::execution_gate::ExecutionGate> {
        &self.execution_gate
    }

    #[cfg(test)]
    pub fn set_wake_reconcile_window_for_test(&self, window: Duration) {
        *unpoisoned(&self.wake_reconcile_window) = window;
    }

    #[cfg(test)]
    pub(crate) fn relay_for_test(&self) -> &crate::relay::Relay {
        &self.relay
    }

    #[cfg(not(test))]
    fn wake_reconcile_window(&self) -> Duration {
        crate::execution_gate::WAKE_RECONCILE_WINDOW
    }

    #[cfg(test)]
    fn wake_reconcile_window(&self) -> Duration {
        *unpoisoned(&self.wake_reconcile_window)
    }

    /// 退出或二次休眠时立即中止进行中的唤醒核对任务。
    pub(crate) fn cancel_wake_reconcile(&self) {
        if let Some(handle) = unpoisoned(&self.wake_reconcile_abort).take() {
            handle.abort();
        }
    }

    /// 确定性电源事件入口（供 `native_power.rs` 主线程回调与自动化测试共用；严禁在此函数内阻塞 I/O 或持重锁）。
    pub fn handle_power_event(self: &Arc<Self>, event: PowerEvent) {
        if self.supervisors.lifecycle.is_exiting() {
            return;
        }
        match event {
            PowerEvent::WillSleep => self.on_will_sleep(),
            PowerEvent::DidWake => self.on_did_wake(),
        }
    }

    fn on_will_sleep(&self) {
        self.cancel_wake_reconcile();
        let snap = self.execution_gate.on_will_sleep();
        if let Err(err) = self.gateway.send(HostFrame::PowerState {
            state: HostPowerState::Sleeping,
            power_epoch: snap.power_epoch,
        }) {
            eprintln!("[durio] 无法向 Gateway 发送休眠状态 PowerState::Sleeping：{err}");
        }
    }

    fn on_did_wake(self: &Arc<Self>) {
        self.cancel_wake_reconcile();
        let snap = self
            .execution_gate
            .on_did_wake("唤醒核对中，正在核验连接、进程身份、事件连续性与授权有效期");
        if let Err(err) = self.gateway.send(HostFrame::PowerState {
            state: HostPowerState::Awake,
            power_epoch: snap.power_epoch,
        }) {
            eprintln!("[durio] 无法向 Gateway 发送唤醒状态 PowerState::Awake：{err}");
        }
        self.gateway.request_probe_ping(snap.connection_epoch);
        let manager = self.clone();
        let handle = self.runtime.spawn(async move {
            manager
                .run_wake_reconcile(snap.power_epoch, snap.connection_epoch)
                .await;
        });
        let abort = self.keep_work("唤醒核对", handle, true);
        *unpoisoned(&self.wake_reconcile_abort) = Some(abort);
    }

    /// 处理经控制通道转发的 Gateway `Pong`（在 `drive()` 循环内同步调用，绝不阻塞 `drive()`）。
    pub(super) fn on_gateway_pong(
        self: &Arc<Self>,
        _seq: u64,
        connection_epoch: u64,
        run_event_high_water: Vec<RunEventWater>,
    ) {
        let snap = self.execution_gate.snapshot();
        if connection_epoch != snap.connection_epoch {
            return;
        }
        self.record_peer_high_water(&run_event_high_water);
        self.reconcile_pong_tx
            .send_replace(Some((connection_epoch, run_event_high_water.clone())));
        if snap.power_phase == PowerPhase::Rechecking || !snap.is_observing_disconnected() {
            return;
        }
        if self.high_water_problems(&run_event_high_water).is_empty() {
            self.gateway.confirm_reconciled(connection_epoch);
            return;
        }
        // 尚有事件未追平时不阻塞 `drive()`，派生短促异步核对任务让缓冲 `RunEvent` 排空后再判缺口。
        let manager = self.clone();
        let task = self.runtime.spawn(async move {
            manager
                .finish_disconnect_pong_reconcile(connection_epoch, run_event_high_water)
                .await;
        });
        self.keep_work("Gateway 失联恢复上界核对", task, true);
    }

    async fn finish_disconnect_pong_reconcile(
        self: Arc<Self>,
        connection_epoch: u64,
        high_water: Vec<RunEventWater>,
    ) {
        let deadline = tokio::time::Instant::now() + PONG_DRAIN_GRACE;
        let problems = self.wait_and_check_high_water(&high_water, deadline).await;
        let snap = self.execution_gate.snapshot();
        if snap.connection_epoch != connection_epoch || !snap.is_observing_disconnected() {
            return;
        }
        if problems.is_empty() {
            self.gateway.confirm_reconciled(connection_epoch);
        } else {
            let _ = self.apply_high_water_gaps(problems);
        }
    }

    async fn run_wake_reconcile(self: Arc<Self>, power_epoch: u64, connection_epoch: u64) {
        let deadline = tokio::time::Instant::now() + self.wake_reconcile_window();
        self.sweep_wall_clock_expiries_on_wake();
        if !self.wake_still_current(power_epoch) {
            return;
        }

        let gw_fut = self.reconcile_gateway_on_wake(power_epoch, connection_epoch, deadline);
        let sup_fut = async {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            self.supervisors
                .reconcile_all_after_wake(power_epoch, remaining)
                .await
        };
        let (gw_result, sup_report) = tokio::join!(gw_fut, sup_fut);

        if !self.wake_still_current(power_epoch) {
            return;
        }
        self.sweep_wall_clock_expiries_on_wake();
        if !self.wake_still_current(power_epoch) {
            return;
        }

        let gateway_ok = gw_result.is_ok();
        let gw_failure = gw_result.err();
        let sup_problem = supervisor_report_error(&sup_report);
        if let Some(sup) = &sup_problem {
            eprintln!("[durio] 唤醒核对发现执行监督器异常（不影响 Gateway 代次）：{sup}");
        }
        let _ = self.execution_gate.finish_wake_reconcile(
            power_epoch,
            connection_epoch,
            gateway_ok,
            gw_failure,
            sup_problem,
        );
    }

    async fn reconcile_gateway_on_wake(
        &self,
        power_epoch: u64,
        connection_epoch: u64,
        deadline: tokio::time::Instant,
    ) -> Result<(), String> {
        self.verify_gateway_identity()?;
        let status = self.gateway.status().borrow().status.clone();
        if !crate::gateway::is_live_socket(&status) {
            return Err("唤醒核对时 Gateway 控制通道未连接，需要重建".into());
        }
        let high_water = self
            .await_matching_pong(power_epoch, connection_epoch, deadline)
            .await?;
        let drain_deadline = deadline.min(tokio::time::Instant::now() + PONG_DRAIN_GRACE);
        let problems = self
            .wait_and_check_high_water(&high_water, drain_deadline)
            .await;
        if problems.is_empty() {
            Ok(())
        } else {
            Err(self.apply_high_water_gaps(problems))
        }
    }

    fn verify_gateway_identity(&self) -> Result<(), String> {
        let Some(expected) = self.gateway.live_process_identity() else {
            return Ok(());
        };
        match durio_platform::current().running_process(expected.pid) {
            Ok(Some(proc_info)) => {
                if proc_info.identity.started_micros != expected.started_micros {
                    return Err(format!(
                        "唤醒核对发现 Gateway 进程 {} 启动时刻变化（PID 复用），需要核对/重建",
                        expected.pid
                    ));
                }
                Ok(())
            }
            Ok(None) => Err(format!(
                "唤醒核对发现 Gateway 进程 {} 已消失，需要核对/重建",
                expected.pid
            )),
            Err(err) => Err(format!("唤醒核对无法核验 Gateway 进程身份：{err}")),
        }
    }

    async fn await_matching_pong(
        &self,
        power_epoch: u64,
        connection_epoch: u64,
        deadline: tokio::time::Instant,
    ) -> Result<Vec<RunEventWater>, String> {
        let mut pong_rx = self.reconcile_pong_tx.subscribe();
        let mut gate_rx = self.execution_gate.subscribe();
        let mut lifecycle_rx = self.supervisors.lifecycle.subscribe_epochs();
        loop {
            if let Some((epoch, water)) = pong_rx.borrow_and_update().clone()
                && epoch == connection_epoch
            {
                return Ok(water);
            }
            if !self.wake_still_current(power_epoch) {
                return Err("唤醒核对已被新的电源切换或退出取代".into());
            }
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err("唤醒核对超时：Gateway 未在核对窗内应答本轮心跳".into());
            }
            tokio::select! {
                _ = tokio::time::sleep(remaining) => {
                    return Err("唤醒核对超时：Gateway 未在核对窗内应答本轮心跳".into());
                }
                changed = pong_rx.changed() => {
                    if changed.is_err() {
                        return Err("Gateway 心跳通道已关闭".into());
                    }
                }
                _ = gate_rx.changed() => {
                    let _ = gate_rx.borrow_and_update();
                    if !self.wake_still_current(power_epoch) {
                        return Err("唤醒核对已被新的电源切换取代".into());
                    }
                }
                _ = lifecycle_rx.changed() => {
                    let _ = lifecycle_rx.borrow_and_update();
                    if self.supervisors.lifecycle.is_exiting() {
                        return Err("应用正在退出，中止唤醒核对".into());
                    }
                }
            }
        }
    }

    async fn wait_and_check_high_water(
        &self,
        high_water: &[RunEventWater],
        deadline: tokio::time::Instant,
    ) -> Vec<HighWaterProblem> {
        loop {
            let problems = self.high_water_problems(high_water);
            if problems.is_empty() || tokio::time::Instant::now() >= deadline {
                return problems;
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }

    fn record_peer_high_water(&self, high_water: &[RunEventWater]) {
        let mut live = unpoisoned(&self.live);
        for entry in high_water {
            if let Some(run) = live.get_mut(&entry.run_id) {
                run.events.observe_peer_high_water(entry.high_water_seq);
            }
        }
    }

    fn high_water_problems(&self, high_water: &[RunEventWater]) -> Vec<HighWaterProblem> {
        let live = unpoisoned(&self.live);
        let mut reported: HashMap<&str, u64> = HashMap::with_capacity(high_water.len());
        for entry in high_water {
            reported.insert(entry.run_id.as_str(), entry.high_water_seq);
        }
        let mut problems = Vec::new();
        for (run_id, run) in live.iter() {
            // 将“已落盘到 run_event_gap（避免 acks_stopped 后重复刷库）”与“缺口已收束（可清失联态）”解耦：
            // `covered` 仅用于避免重复写库；只要 `effective_water > ingested_prefix()` 或仍有未填缺口，
            // 在该 Run 离开 `self.live` 之前仍须返回 `UnresolvedGap` 阻止误放行（票 175）。
            let ingested = run.events.ingested_prefix();
            let gap_floor = run.events.reported_gap_through();
            let covered = ingested.max(gap_floor);
            if let Some(&water_seq) = reported.get(run_id.as_str()) {
                let effective_water = water_seq.max(run.events.peer_high_water);
                if effective_water > covered {
                    problems.push(HighWaterProblem::MissingRange {
                        run_id: run_id.clone(),
                        from: covered + 1,
                        to: effective_water,
                    });
                } else {
                    let missing = run.events.missing();
                    let mut reported_new = false;
                    for &(from, to) in &missing {
                        if to > gap_floor {
                            reported_new = true;
                            problems.push(HighWaterProblem::MissingRange {
                                run_id: run_id.clone(),
                                from: from.max(gap_floor + 1),
                                to,
                            });
                        }
                    }
                    if !reported_new && (effective_water > ingested || !missing.is_empty()) {
                        problems.push(HighWaterProblem::UnresolvedGap {
                            run_id: run_id.clone(),
                        });
                    }
                }
            } else if run.events.peer_high_water > covered {
                problems.push(HighWaterProblem::MissingRange {
                    run_id: run_id.clone(),
                    from: covered + 1,
                    to: run.events.peer_high_water,
                });
            } else if run.events.next > 1 || run.events.peer_high_water > 0 {
                problems.push(HighWaterProblem::LostLiveRun {
                    run_id: run_id.clone(),
                });
            }
        }
        problems
    }

    fn apply_high_water_gaps(&self, problems: Vec<HighWaterProblem>) -> String {
        let mut descriptions = Vec::new();
        for problem in problems {
            match problem {
                HighWaterProblem::MissingRange { run_id, from, to } => {
                    let effective_range = {
                        let mut live = unpoisoned(&self.live);
                        let Some(run) = live.get_mut(&run_id) else {
                            continue;
                        };
                        let covered = run
                            .events
                            .ingested_prefix()
                            .max(run.events.reported_gap_through());
                        let actual_from = from.max(covered + 1);
                        if actual_from > to {
                            None
                        } else {
                            run.events.mark_gap_reported(to);
                            Some((actual_from, to))
                        }
                    };
                    let Some((from, to)) = effective_range else {
                        descriptions.push(format!("Run {run_id} 存在未收束的事件序号缺口"));
                        continue;
                    };
                    let detail = format!(
                        "Gateway 心跳上界核对发现缺失事件序号 {}，已记为 TraceGap（不伪造重放）",
                        seq_range(from, to)
                    );
                    if let Ok(mut store) = self.store() {
                        let _ = store.record_event_gap(&run_id, from, to, &detail);
                    }
                    self.event_fault(&run_id, &detail);
                    descriptions.push(format!("Run {run_id} 缺口 {}", seq_range(from, to)));
                }
                HighWaterProblem::UnresolvedGap { run_id } => {
                    descriptions.push(format!("Run {run_id} 存在未收束的事件序号缺口"));
                }
                HighWaterProblem::LostLiveRun { run_id } => {
                    let detail = "Gateway 恢复核对中不再持有该活 Run 的事件流状态，已记为 TraceGap"
                        .to_owned();
                    self.event_fault(&run_id, &detail);
                    self.terminate_lost_live_run(&run_id, &detail);
                    descriptions.push(format!("Run {run_id} 在 Gateway 侧丢失"));
                }
            }
        }
        if descriptions.is_empty() {
            "事件上界核对发现未收束缺口".into()
        } else {
            format!("事件上界核对发现缺口：{}", descriptions.join("；"))
        }
    }

    fn sweep_wall_clock_expiries_on_wake(self: &Arc<Self>) {
        // 1. 审批墙钟过期巡检：立即转 expired 并唤醒等待中的 ToolCall。
        if let Ok(runs) = self
            .store()
            .and_then(|mut s| s.expire_due_approvals().map_err(|e| e.to_string()))
            && !runs.is_empty()
        {
            self.wake_tools();
            for run_id in runs {
                self.changed(&run_id);
            }
        }
        // 2. 独立后台作业墙钟授权过期巡检。
        let _ = self.terminals.sweep_expired_jobs();
        // 3. 已撤销／删除的模型服务巡检。
        let live_services: Vec<(String, i64)> = unpoisoned(&self.live)
            .iter()
            .filter_map(|(id, run)| run.service_id.map(|sid| (id.clone(), sid)))
            .collect();
        let revoked_runs: Vec<String> = if let Ok(store) = self.store() {
            live_services
                .into_iter()
                .filter(|(_, sid)| {
                    store
                        .model_service_state(*sid)
                        .ok()
                        .and_then(crate::model_service::unusable_state)
                        .is_some()
                })
                .map(|(id, _)| id)
                .collect()
        } else {
            Vec::new()
        };
        for run_id in revoked_runs {
            let _ = self.stop_for(&run_id, SERVICE_REVOKED);
        }
        self.relay.wake_parked();
    }

    fn wake_still_current(&self, power_epoch: u64) -> bool {
        !self.supervisors.lifecycle.is_exiting()
            && self.execution_gate.snapshot().power_epoch == power_epoch
    }
}

fn supervisor_report_error(report: &SupervisorWakeReport) -> Option<String> {
    if report.dead_or_reused > 0 || report.lost_execs > 0 {
        return Some(format!(
            "执行监督器核对发现 {} 个进程消失/复用、{} 个在途命令失联",
            report.dead_or_reused, report.lost_execs
        ));
    }
    if report.disconnected > 0 {
        return Some(format!(
            "{} 个执行监督器未在唤醒核对窗内应答心跳",
            report.disconnected
        ));
    }
    None
}
