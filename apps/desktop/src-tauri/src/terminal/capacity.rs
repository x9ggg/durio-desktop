//! 活跃终端与独立后台作业的四态原子上限闸门（票 174）。
//!
//! - 单处常量定义 [`MAX_ACTIVE_TERMINALS`]（20）与 [`MAX_ACTIVE_BACKGROUND_JOBS`]（10）；
//! - 同一把锁内以「核心库活跃／挂起／收束未决集合 ∪ 内存预约集合」并集计数，防止并发启动、
//!   提升与重启在 `spawn_admitted().await` 窗口内超卖；
//! - 锁序约定：只允许在无锁或持有 `terminals.live` 后获取本闸门，且在锁内只读 `store`；
//!   [`CapReservation`] 丢弃或提交时仅触碰本闸门（叶子锁），绝不跨 `.await` 持锁。

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::shared::unpoisoned;
use crate::store::CoreStore;

/// 同一宿主允许同时存在的活跃受管终端上限（预约 + 运行 + 挂起 + 收束未决，票 174）。
pub const MAX_ACTIVE_TERMINALS: usize = 20;

/// 同一宿主允许同时存在的活跃独立后台作业上限（预约 + 运行 + 挂起 + 收束未决，票 174）。
pub const MAX_ACTIVE_BACKGROUND_JOBS: usize = 10;

#[derive(Default)]
struct Reserved {
    terminals: HashSet<String>,
    jobs: HashSet<String>,
}

/// 终端与后台作业的四态原子上限闸门。
#[derive(Default)]
pub struct CapacityGate {
    reserved: Mutex<Reserved>,
}

/// RAII 预约凭证：提交前若发生错误、取消或 panic，Drop 自动退还预约槽位。
pub struct CapReservation {
    gate: Arc<CapacityGate>,
    terminal_id: Option<String>,
    job_id: Option<String>,
    released: bool,
}

impl CapReservation {
    /// 核心库落盘提交后释放内存预约（此后由数据库持久行继续计入上限）。
    pub fn commit(mut self) {
        self.release();
    }

    fn release(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        let mut reserved = unpoisoned(&self.gate.reserved);
        if let Some(id) = self.terminal_id.take() {
            reserved.terminals.remove(&id);
        }
        if let Some(id) = self.job_id.take() {
            reserved.jobs.remove(&id);
        }
    }
}

impl Drop for CapReservation {
    fn drop(&mut self) {
        self.release();
    }
}

impl CapacityGate {
    /// 为新终端或重启终端实例原子预约 1 个终端槽位（计入预约 + 运行 + 挂起 + 收束未决）。
    pub fn reserve_terminal(
        self: &Arc<Self>,
        store: &Arc<Mutex<CoreStore>>,
        instance_id: &str,
    ) -> Result<CapReservation, String> {
        let mut reserved = unpoisoned(&self.reserved);
        let active = active_terminal_count(store, &reserved.terminals)?;
        if active >= MAX_ACTIVE_TERMINALS {
            return Err(format!(
                "已达到受管终端并发上限（当前 {active}/{MAX_ACTIVE_TERMINALS}，计入预约、运行、挂起与收束未决实例），请先停止或等待既有终端收束"
            ));
        }
        reserved.terminals.insert(instance_id.to_owned());
        Ok(CapReservation {
            gate: self.clone(),
            terminal_id: Some(instance_id.to_owned()),
            job_id: None,
            released: false,
        })
    }

    /// 运行中终端原地提升／接管为独立后台作业：仅新增 1 个后台作业槽位，不重复计终端槽位。
    pub fn reserve_job_only(
        self: &Arc<Self>,
        store: &Arc<Mutex<CoreStore>>,
        job_id: &str,
    ) -> Result<CapReservation, String> {
        let mut reserved = unpoisoned(&self.reserved);
        let active_jobs = active_job_count(store, &reserved.jobs)?;
        if active_jobs >= MAX_ACTIVE_BACKGROUND_JOBS {
            return Err(format!(
                "已达到独立后台作业并发上限（当前 {active_jobs}/{MAX_ACTIVE_BACKGROUND_JOBS}，计入预约、运行、挂起与收束未决作业），请先停止既有后台作业"
            ));
        }
        reserved.jobs.insert(job_id.to_owned());
        Ok(CapReservation {
            gate: self.clone(),
            terminal_id: None,
            job_id: Some(job_id.to_owned()),
            released: false,
        })
    }

    /// 重启已收束的独立后台作业：原子同时预约 1 个终端槽位与 1 个后台作业槽位，并阻断同一 `job_id` 并发重入。
    pub fn reserve_terminal_and_job(
        self: &Arc<Self>,
        store: &Arc<Mutex<CoreStore>>,
        instance_id: &str,
        job_id: &str,
    ) -> Result<CapReservation, String> {
        let mut reserved = unpoisoned(&self.reserved);
        if reserved.jobs.contains(job_id) {
            return Err(format!("后台作业 {job_id} 正在重启中，请勿重复发起"));
        }
        let active_terminals = active_terminal_count(store, &reserved.terminals)?;
        if active_terminals >= MAX_ACTIVE_TERMINALS {
            return Err(format!(
                "已达到受管终端并发上限（当前 {active_terminals}/{MAX_ACTIVE_TERMINALS}，计入预约、运行、挂起与收束未决实例），无法重启后台作业"
            ));
        }
        let active_jobs = active_job_count(store, &reserved.jobs)?;
        if active_jobs >= MAX_ACTIVE_BACKGROUND_JOBS {
            return Err(format!(
                "已达到独立后台作业并发上限（当前 {active_jobs}/{MAX_ACTIVE_BACKGROUND_JOBS}，计入预约、运行、挂起与收束未决作业），无法重启后台作业"
            ));
        }
        reserved.terminals.insert(instance_id.to_owned());
        reserved.jobs.insert(job_id.to_owned());
        Ok(CapReservation {
            gate: self.clone(),
            terminal_id: Some(instance_id.to_owned()),
            job_id: Some(job_id.to_owned()),
            released: false,
        })
    }

    /// 供诊断与测试读取当前四态计数 `(terminals, background_jobs)`。
    #[cfg(test)]
    pub fn counts(&self, store: &Arc<Mutex<CoreStore>>) -> Result<(usize, usize), String> {
        let reserved = unpoisoned(&self.reserved);
        Ok((
            active_terminal_count(store, &reserved.terminals)?,
            active_job_count(store, &reserved.jobs)?,
        ))
    }
}

fn active_terminal_count(
    store: &Arc<Mutex<CoreStore>>,
    reserved: &HashSet<String>,
) -> Result<usize, String> {
    let db_ids = CoreStore::lock(store)?
        .active_terminal_instance_ids()
        .map_err(|e| format!("读取活跃终端计数失败：{e}"))?;
    Ok(union_count(db_ids, reserved))
}

fn active_job_count(
    store: &Arc<Mutex<CoreStore>>,
    reserved: &HashSet<String>,
) -> Result<usize, String> {
    let db_ids = CoreStore::lock(store)?
        .active_background_job_ids()
        .map_err(|e| format!("读取活跃后台作业计数失败：{e}"))?;
    Ok(union_count(db_ids, reserved))
}

fn union_count(db_ids: Vec<String>, reserved: &HashSet<String>) -> usize {
    let mut all: HashSet<String> = db_ids.into_iter().collect();
    all.extend(reserved.iter().cloned());
    all.len()
}
