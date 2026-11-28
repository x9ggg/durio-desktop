//! 代码检查点的保留与清理（票 127、票 09「恢复窗口、清理与容量失败」）。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{BatchReview, DiskObject, RestoreState, ReviewFile, ReviewState};

use crate::blob_store::BlobStore;
use crate::review::Review;
use crate::store::{CoreStore, RetentionCandidate};

/// 保留规则的期限与容量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// 批次收束后保留多久。
    pub max_age_ms: i64,
    /// 检查点占用（去重后的字节数）的上限。
    pub max_bytes: i64,
}

/// 票 09 的默认值：30 天，5 GB。
pub const LIMITS: Limits = Limits {
    max_age_ms: 30 * 24 * 3_600_000,
    max_bytes: 5_000_000_000,
};

/// 检查点不参与保留规则的理由（票 09）。接受改动不在其中。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Hold {
    /// 用户固定了这个批次。
    Pinned,
    /// 还有待审阅的改动：没有被接受，也没有被恢复回基线。
    PendingReview,
    /// 恢复遇到冲突，冲突的改动仍待处理。
    Conflict,
    /// 有一次恢复开始后没有记下结束。
    Restoring,
    /// 所属 Run 尚未结束。
    RunInFlight,
}

/// 维护作业里一个时间片的检查点清理的范围与结果。
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    /// 断点：上次处理到的批次（收束时间与身份）；None 为从头开始。
    pub from: Option<(i64, String)>,
    pub to: Option<(i64, String)>,
    pub complete: bool,
    pub cleared: u64,
    pub held: u64,
    pub failed: Vec<String>,
}

impl Pass {
    fn count(&mut self, batch_id: &str, verdict: Result<Option<Hold>, String>) {
        match verdict {
            Ok(None) => self.cleared += 1,
            Ok(Some(_)) => self.held += 1,
            Err(e) => self.failed.push(format!("批次 {batch_id}：{e}")),
        }
    }
}

/// 检查点保留的宿主入口。
pub struct Retention {
    store: Arc<Mutex<CoreStore>>,
    review: Review,
    limits: Limits,
    /// 清理的断点：上次处理到的批次；None 为从头开始。
    cursor: Option<(i64, String)>,
}

impl Retention {
    pub fn new(store: Arc<Mutex<CoreStore>>, blobs: Arc<BlobStore>) -> Self {
        Self::with_limits(store, blobs, LIMITS)
    }

    pub fn with_limits(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        limits: Limits,
    ) -> Self {
        Self {
            review: Review::new(store.clone(), blobs),
            store,
            limits,
            cursor: None,
        }
    }

    /// 一个批次此刻是否必须保留检查点，以及理由（票 130 的彻底清除也用它）。检查点已清理或批次未收束时为 None。
    pub fn hold(&self, batch_id: &str) -> Result<Option<Hold>, String> {
        let candidate = CoreStore::lock(&self.store)?
            .retention_candidate(batch_id)
            .map_err(unread)?;
        match candidate {
            Some(candidate) => self.hold_of(&candidate),
            None => Ok(None),
        }
    }

    fn hold_of(&self, candidate: &RetentionCandidate) -> Result<Option<Hold>, String> {
        let review = self.review.batch_review(&candidate.batch_id)?;
        Ok(judge(candidate, review.as_ref()))
    }

    /// 从断点起清理过期与超出容量的检查点，最早收束的在前；`clock` 读到 `until` 时让出，下次从断点继续。
    pub fn sweep(&mut self, clock: &dyn Fn() -> i64, until: i64) -> Pass {
        let mut pass = Pass {
            from: self.cursor.clone(),
            ..Pass::default()
        };
        let candidates = match CoreStore::lock(&self.store)
            .and_then(|s| s.retention_candidates(self.cursor.as_ref()).map_err(unread))
        {
            Ok(candidates) => candidates,
            Err(e) => {
                pass.failed.push(e);
                return pass;
            }
        };
        for candidate in candidates {
            let now = clock();
            if now >= until {
                pass.to = self.cursor.clone();
                return pass;
            }
            let expired = candidate.ended_at + self.limits.max_age_ms <= now;
            match self.over_capacity() {
                Ok(over) if !expired && !over => break,
                Ok(_) => pass.count(&candidate.batch_id, self.clear(&candidate, now)),
                Err(e) => {
                    pass.failed.push(e);
                    return pass;
                }
            }
            self.cursor = Some((candidate.ended_at, candidate.batch_id));
        }
        pass.to = self.cursor.take();
        pass.complete = true;
        pass
    }

    /// 写入批次开始前：检查点占用超过上限时，从最早收束的开始清理可以安全清理的；仍超过上限时返回拒绝的说明。
    pub fn make_room(&self) -> Result<(), String> {
        if !self.over_capacity()? {
            return Ok(());
        }
        let candidates = CoreStore::lock(&self.store)?
            .retention_candidates(None)
            .map_err(unread)?;
        for candidate in candidates {
            self.clear(&candidate, crate::shared::now_millis())?;
            if !self.over_capacity()? {
                return Ok(());
            }
        }
        Err(FULL.into())
    }

    fn over_capacity(&self) -> Result<bool, String> {
        let bytes = CoreStore::lock(&self.store)?
            .checkpoint_bytes()
            .map_err(unread)?;
        Ok(bytes > self.limits.max_bytes)
    }

    /// 删除前按此刻的事实（重新读取批次）判断；核心库的清理事务里再核对一次固定、Run 与恢复。
    fn clear(&self, candidate: &RetentionCandidate, now: i64) -> Result<Option<Hold>, String> {
        if let Some(hold) = self.hold(&candidate.batch_id)? {
            return Ok(Some(hold));
        }
        let cleared = CoreStore::lock(&self.store)?
            .clear_batch_checkpoints(&candidate.batch_id, now)
            .map_err(|e| format!("检查点没能清理：{e}"))?;
        cleared
            .then_some(None)
            .ok_or_else(|| "批次在判断之后变了（已清理、已固定或开始恢复），这次没有清理".into())
    }
}

const FULL: &str = "检查点占用已超过 5 GB，且没有可以安全清理的检查点（其余都已固定、待审阅、冲突处理中、恢复中，\
或仍被在途 Run 引用），未开始写入，命令未执行。可以取消固定一些批次，或处理待审阅、冲突中的批次后再试";

/// 保留理由，按核心库事实与批次此刻的审阅（不可审阅的批次没有审阅）。
fn judge(candidate: &RetentionCandidate, review: Option<&BatchReview>) -> Option<Hold> {
    if candidate.pinned {
        return Some(Hold::Pinned);
    }
    if candidate.run_in_flight {
        return Some(Hold::RunInFlight);
    }
    let review = review?;
    // 与核心库的「恢复中」同义（store::restore::restoring）：没有结束、也没有了结。
    if review
        .restores
        .iter()
        .any(|r| r.ended_at.is_none() && r.settled_at.is_none())
    {
        return Some(Hold::Restoring);
    }
    if !review.files.iter().any(pending) {
        return None;
    }
    let conflicted = review
        .restores
        .last()
        .is_some_and(|r| matches!(r.state, RestoreState::Held | RestoreState::Partial));
    Some(if conflicted {
        Hold::Conflict
    } else {
        Hold::PendingReview
    })
}

/// 待审阅：批次写下的版本既没有被接受，也没有被恢复回基线。接受之后磁盘又变了（之后的批次或用户的修改），
/// 审阅上重新待审阅，但这个批次自己的版本已经接受过，不因此保留。
fn pending(file: &ReviewFile) -> bool {
    let ReviewState::Pending { superseded } = &file.review else {
        return false;
    };
    let accepted = superseded
        .as_ref()
        .is_some_and(|a| Some(&a.version) == file.result.as_ref());
    let undone = matches!(&file.current, DiskObject::Read { version } if *version == file.baseline);
    !accepted && !undone
}

fn unread(e: rusqlite::Error) -> String {
    format!("核心库读取失败：{e}")
}

#[cfg(test)]
mod tests;
