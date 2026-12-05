//! 宿主连接观测与电源代次门禁（票 175）：
//!
//! 统一维护 `connection_epoch`、`disconnect_epoch`、`power_epoch` 与 `PowerPhase`：
//! - 作为全仓最底层叶锁（绝不在持锁期间获取任何其他锁或 await），零死锁风险；
//! - 守卫四处最终执行边界：队列出队认领、Gateway 普通通道写出、Relay 最终模型发送／重试、宿主工具与监督器最终派发；
//! - 严格区分「正常休眠→唤醒核对全通」（仅推进 `power_epoch` 与 `connection_epoch`，不误杀在途健康 Run）与
//!   「失联观测态」（同时推进 `disconnect_epoch`，封堵并拒收断联前已堆积的旧派发）。

use std::sync::Mutex;
use std::time::{Duration, Instant};

use durio_protocol::control::{
    HEARTBEAT_INTERVAL_MS, HEARTBEAT_MAX_MISSED as PROTOCOL_HEARTBEAT_MAX_MISSED,
    WAKE_RECONCILE_WINDOW_MS,
};
use tokio::sync::watch;

use crate::shared::unpoisoned;

/// 单向心跳发送周期（5s；单源引用 `durio_protocol::control::HEARTBEAT_INTERVAL_MS`）。
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(HEARTBEAT_INTERVAL_MS);
/// 连续未应答心跳次数阈值（3 次；单源引用 `durio_protocol::control::HEARTBEAT_MAX_MISSED`）。
pub const HEARTBEAT_MAX_MISSED: u32 = PROTOCOL_HEARTBEAT_MAX_MISSED;
/// 唤醒后核对窗上限（5s；单源引用 `durio_protocol::control::WAKE_RECONCILE_WINDOW_MS`）。
pub const WAKE_RECONCILE_WINDOW: Duration = Duration::from_millis(WAKE_RECONCILE_WINDOW_MS);

/// 系统电源事件（由 `native_power.rs` 或确定性测试入口投递）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    WillSleep,
    DidWake,
}

/// 宿主电源观测阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerPhase {
    Awake,
    Sleeping,
    Rechecking,
}

/// 门禁快照：无锁读取或经 `watch` 订阅，供 Gateway／Supervisor／Relay／RunManager 共用单一真相源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochSnapshot {
    pub connection_epoch: u64,
    pub disconnect_epoch: u64,
    pub power_epoch: u64,
    pub gateway_healthy: bool,
    pub power_phase: PowerPhase,
    pub detail: Option<String>,
    /// 最近一次唤醒核对中执行监督器侧的独立诊断（不混入 Gateway `disconnect_epoch`，也不被 Gateway `Pong` 擦除；票 175）。
    pub supervisor_wake_problem: Option<String>,
}

impl EpochSnapshot {
    /// 当前是否允许新派发（新步骤、队列出队、Relay 新发送、新工具／Exec 启动）。
    pub fn can_dispatch(&self) -> bool {
        self.gateway_healthy && self.power_phase == PowerPhase::Awake
    }

    /// 处于失联观测态（不含正常休眠／核对窗）。
    pub fn is_observing_disconnected(&self) -> bool {
        !self.gateway_healthy && self.power_phase == PowerPhase::Awake
    }

    /// 处于休眠或唤醒核对窗（健康暂停派发，绝不误杀在途 Run）。
    pub fn is_power_gated(&self) -> bool {
        self.power_phase != PowerPhase::Awake
    }

    /// 给 `RunReadiness.blocked` 与队列等待原因的单源说明；允许派发时为 None。
    pub fn blocking_reason(&self) -> Option<String> {
        match self.power_phase {
            PowerPhase::Sleeping => Some("系统休眠中，暂停新派发与排队出队".into()),
            PowerPhase::Rechecking => Some(
                self.detail
                    .clone()
                    .unwrap_or_else(|| "唤醒核对中，正在核验连接、进程与授权".into()),
            ),
            PowerPhase::Awake if !self.gateway_healthy => Some(
                self.detail
                    .clone()
                    .unwrap_or_else(|| "Gateway 处于失联观测态，暂停新派发".into()),
            ),
            PowerPhase::Awake => None,
        }
    }
}

/// 共享叶锁执行门禁。
pub struct ExecutionGate {
    started: Instant,
    state: Mutex<EpochSnapshot>,
    tx: watch::Sender<EpochSnapshot>,
}

impl Default for ExecutionGate {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionGate {
    pub fn new() -> Self {
        let initial = EpochSnapshot {
            connection_epoch: 1,
            disconnect_epoch: 0,
            power_epoch: 0,
            gateway_healthy: true,
            power_phase: PowerPhase::Awake,
            detail: None,
            supervisor_wake_problem: None,
        };
        let (tx, _) = watch::channel(initial.clone());
        Self {
            started: Instant::now(),
            state: Mutex::new(initial),
            tx,
        }
    }

    /// 宿主启动以来的单调毫秒计数，供 `Ping.sent_monotonic_ms` 使用。
    pub fn monotonic_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn snapshot(&self) -> EpochSnapshot {
        unpoisoned(&self.state).clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<EpochSnapshot> {
        self.tx.subscribe()
    }

    pub fn can_dispatch(&self) -> bool {
        unpoisoned(&self.state).can_dispatch()
    }

    pub fn blocking_reason(&self) -> Option<String> {
        unpoisoned(&self.state).blocking_reason()
    }

    /// Gateway 新连接握手完成：推进 `connection_epoch` 并标记心跳健康（保留当前电源阶段）。
    pub fn on_gateway_connected(&self) -> EpochSnapshot {
        self.update(|s| {
            s.connection_epoch = s.connection_epoch.saturating_add(1);
            s.gateway_healthy = true;
            if s.power_phase == PowerPhase::Awake {
                s.detail = None;
            }
        })
    }

    /// Gateway 连续心跳超时进入失联观测态：同时递增 `connection_epoch` 与 `disconnect_epoch` 并封锁派发。
    pub fn on_gateway_heartbeat_missed(&self, detail: impl Into<String>) -> EpochSnapshot {
        let detail = detail.into();
        self.update(|s| {
            if s.gateway_healthy {
                s.connection_epoch = s.connection_epoch.saturating_add(1);
                s.disconnect_epoch = s.disconnect_epoch.saturating_add(1);
                s.gateway_healthy = false;
            }
            s.detail = Some(detail);
        })
    }

    /// 宿主完成 `run_event_high_water` 与 ACK 核对后，按当前 `connection_epoch` 解除 Gateway 失联观测态。
    pub fn on_gateway_reconciled(&self, connection_epoch: u64) -> Option<EpochSnapshot> {
        let mut guard = unpoisoned(&self.state);
        if guard.connection_epoch != connection_epoch
            || guard.gateway_healthy
            || guard.power_phase != PowerPhase::Awake
        {
            return None;
        }
        guard.gateway_healthy = true;
        guard.detail = None;
        let next = guard.clone();
        self.tx.send_replace(next.clone());
        Some(next)
    }

    /// 收到 `WillSleep`：递增 `power_epoch`、切入 `Sleeping` 阶段并封锁新派发。
    pub fn on_will_sleep(&self) -> EpochSnapshot {
        self.update(|s| {
            s.power_epoch = s.power_epoch.saturating_add(1);
            s.power_phase = PowerPhase::Sleeping;
            s.detail = Some("系统休眠中，暂停新派发与心跳计分".into());
        })
    }

    /// 收到 `DidWake`（无论此前是否收到过 `WillSleep`）：递增 `power_epoch` 与 `connection_epoch`，进入 `Rechecking`。
    pub fn on_did_wake(&self, detail: impl Into<String>) -> EpochSnapshot {
        let detail = detail.into();
        self.update(|s| {
            s.power_epoch = s.power_epoch.saturating_add(1);
            s.connection_epoch = s.connection_epoch.saturating_add(1);
            s.power_phase = PowerPhase::Rechecking;
            s.detail = Some(detail);
        })
    }

    /// 结束当前 `(power_epoch, connection_epoch)` 的唤醒核对窗；旧代次结果直接丢弃。
    /// Gateway 与执行监督器维度严格分离：`gateway_ok == true` 时绝不推进 Gateway `disconnect_epoch`，
    /// 监督器侧失败保存在 `supervisor_wake_problem` 而不被 Gateway 下一次 `Pong` 擦除（票 175）。
    pub fn finish_wake_reconcile(
        &self,
        power_epoch: u64,
        connection_epoch: u64,
        gateway_ok: bool,
        gateway_failure: Option<String>,
        supervisor_problem: Option<String>,
    ) -> Option<EpochSnapshot> {
        let mut guard = unpoisoned(&self.state);
        if guard.power_phase != PowerPhase::Rechecking
            || guard.power_epoch != power_epoch
            || guard.connection_epoch != connection_epoch
        {
            return None;
        }
        guard.power_phase = PowerPhase::Awake;
        guard.supervisor_wake_problem = supervisor_problem;
        if gateway_ok {
            guard.gateway_healthy = true;
            guard.detail = None;
        } else {
            guard.gateway_healthy = false;
            guard.connection_epoch = guard.connection_epoch.saturating_add(1);
            guard.disconnect_epoch = guard.disconnect_epoch.saturating_add(1);
            guard.detail = gateway_failure.or_else(|| {
                Some("唤醒核对超时（5s），Gateway 进入失联观测态，请核对连接或重建执行".into())
            });
        }
        let next = guard.clone();
        self.tx.send_replace(next.clone());
        Some(next)
    }

    fn update(&self, mutate: impl FnOnce(&mut EpochSnapshot)) -> EpochSnapshot {
        let mut guard = unpoisoned(&self.state);
        mutate(&mut guard);
        let next = guard.clone();
        self.tx.send_replace(next.clone());
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_sleep_wake_reconcile_advances_power_and_connection_without_disconnect_epoch() {
        let gate = ExecutionGate::new();
        assert!(gate.can_dispatch());
        let sleeping = gate.on_will_sleep();
        assert_eq!(sleeping.power_phase, PowerPhase::Sleeping);
        assert_eq!(sleeping.power_epoch, 1);
        assert_eq!(sleeping.disconnect_epoch, 0);
        assert!(!sleeping.can_dispatch());

        let rechecking = gate.on_did_wake("唤醒核对中");
        assert_eq!(rechecking.power_phase, PowerPhase::Rechecking);
        assert_eq!(rechecking.power_epoch, 2);
        assert_eq!(rechecking.connection_epoch, 2);
        assert_eq!(rechecking.disconnect_epoch, 0);
        assert!(!rechecking.can_dispatch());

        // Stale epoch reconcile is rejected.
        assert!(
            gate.finish_wake_reconcile(1, rechecking.connection_epoch, true, None, None)
                .is_none()
        );
        let awake = gate
            .finish_wake_reconcile(
                rechecking.power_epoch,
                rechecking.connection_epoch,
                true,
                None,
                None,
            )
            .expect("matching epoch closes recheck");
        assert!(awake.can_dispatch());
        assert_eq!(awake.disconnect_epoch, 0);
    }

    #[test]
    fn heartbeat_missed_and_failed_reconcile_bump_disconnect_epoch_and_reject_stale_clear() {
        let gate = ExecutionGate::new();
        let disc = gate.on_gateway_heartbeat_missed("连续 3 次心跳未应答");
        assert!(!disc.can_dispatch());
        assert!(disc.is_observing_disconnected());
        assert_eq!(disc.disconnect_epoch, 1);

        // Stale connection_epoch cannot clear ObservingDisconnected.
        assert!(
            gate.on_gateway_reconciled(disc.connection_epoch - 1)
                .is_none()
        );
        let cleared = gate
            .on_gateway_reconciled(disc.connection_epoch)
            .expect("current epoch clears");
        assert!(cleared.can_dispatch());

        // Missed WillSleep -> direct DidWake -> timeout enters ObservingDisconnected with bumped disconnect_epoch.
        let wake = gate.on_did_wake("直接唤醒核对");
        assert_eq!(wake.power_phase, PowerPhase::Rechecking);
        let failed = gate
            .finish_wake_reconcile(
                wake.power_epoch,
                wake.connection_epoch,
                false,
                Some("超时".into()),
                None,
            )
            .expect("timeout transitions out of Rechecking");
        assert!(!failed.can_dispatch());
        assert!(failed.is_observing_disconnected());
        assert_eq!(failed.disconnect_epoch, 2);
        assert!(failed.connection_epoch > wake.connection_epoch);
        assert!(gate.on_gateway_reconciled(wake.connection_epoch).is_none());
    }
}
