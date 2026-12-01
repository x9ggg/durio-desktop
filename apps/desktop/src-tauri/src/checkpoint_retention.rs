//! 代码检查点的保留与清理（票 127、票 09「恢复窗口、清理与容量失败」）。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{BatchReview, DiskObject, RestoreState, ReviewFile, ReviewState};

use crate::blob_store::BlobStore;
use crate::review::Review;
use crate::store::{CoreStore, ReplaceRetentionCandidate, RetentionCandidate};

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

/// 维护作业里一个时间片的检查点清理的范围与结果。保留的批次逐个记下身份与理由，不记文件内容（评审修复 S-3）。
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    /// 断点：上次处理到的批次（收束时间与身份）；None 为从头开始。
    pub from: Option<(i64, String)>,
    pub to: Option<(i64, String)>,
    pub complete: bool,
    pub cleared: u64,
    pub held: u64,
    pub holds: Vec<Held>,
    /// 判断之后已被别处清理或改为受保护，这次跳过。
    pub skipped: u64,
    pub failed: Vec<String>,
}

/// 保留下来的一个批次与理由。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub batch_id: String,
    pub hold: Hold,
}

/// 一个候选这次的结果（评审修复 P-5）：清理、保留、已被别处改变（跳过）或无法核实（保留，继续其他候选）。
enum Verdict {
    Cleared,
    Held(Hold),
    Changed,
    Unverified(String),
}

impl Pass {
    fn count(&mut self, batch_id: &str, verdict: Verdict) {
        match verdict {
            Verdict::Cleared => self.cleared += 1,
            Verdict::Held(hold) => {
                self.held += 1;
                self.holds.push(Held {
                    batch_id: batch_id.to_owned(),
                    hold,
                });
            }
            Verdict::Changed => self.skipped += 1,
            Verdict::Unverified(e) => self.failed.push(format!("批次 {batch_id}：{e}")),
        }
    }
}

/// 测试接缝的形状：以批次调用，返回错误时这个候选按读不出处理。
#[cfg(test)]
pub type ClearProbe = Box<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// 检查点保留的宿主入口。
pub struct Retention {
    store: Arc<Mutex<CoreStore>>,
    review: Review,
    limits: Limits,
    /// 清理的断点：上次处理到的批次；None 为从头开始。
    cursor: Option<(i64, String)>,
    /// 测试接缝：判断一个候选之前以它的批次调用；返回错误时这个候选按读不出处理。
    #[cfg(test)]
    pub before_clear: std::sync::OnceLock<ClearProbe>,
}

/// 一个待参与 5 GB／30 天共享保留清理的统一候选：Agent 改动批次或手动全局替换操作（票 157）。
enum UnifiedCandidate {
    Batch(RetentionCandidate),
    Replace(ReplaceRetentionCandidate),
}

impl UnifiedCandidate {
    fn id(&self) -> &str {
        match self {
            Self::Batch(c) => &c.batch_id,
            Self::Replace(c) => &c.operation_id,
        }
    }

    fn ended_at(&self) -> i64 {
        match self {
            Self::Batch(c) => c.ended_at,
            Self::Replace(c) => c.ended_at,
        }
    }

    fn sort_key(&self) -> (i64, &str) {
        (self.ended_at(), self.id())
    }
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
            #[cfg(test)]
            before_clear: Default::default(),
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

    /// 一次全局替换手动检查点此刻是否受保护（进行中、撤销中或暂缓冲突中；票 157）。
    pub fn replace_hold(&self, operation_id: &str) -> Result<Option<Hold>, String> {
        let candidate = CoreStore::lock(&self.store)?
            .replace_retention_candidate(operation_id)
            .map_err(unread)?;
        Ok(candidate.as_ref().and_then(judge_replace))
    }

    fn hold_of(&self, candidate: &RetentionCandidate) -> Result<Option<Hold>, String> {
        let review = self.review.batch_review(&candidate.batch_id)?;
        Ok(judge(candidate, review.as_ref()))
    }

    fn unified_candidates(
        &self,
        after: Option<&(i64, String)>,
    ) -> Result<Vec<UnifiedCandidate>, String> {
        let store = CoreStore::lock(&self.store)?;
        let batches = store.retention_candidates(after).map_err(unread)?;
        let replaces = store.replace_retention_candidates(after).map_err(unread)?;
        let mut all: Vec<UnifiedCandidate> = batches
            .into_iter()
            .map(UnifiedCandidate::Batch)
            .chain(replaces.into_iter().map(UnifiedCandidate::Replace))
            .collect();
        all.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        Ok(all)
    }

    /// 从断点起清理过期与超出容量的检查点（Agent 批次与手动全局替换统一按时间顺序共享 5 GB／30 天预算），
    /// 最早收束的在前；`clock` 读到 `until` 时让出，下次从断点继续。
    pub fn sweep(&mut self, clock: &dyn Fn() -> i64, until: i64) -> Pass {
        let mut pass = Pass {
            from: self.cursor.clone(),
            ..Pass::default()
        };
        let candidates = match self.unified_candidates(self.cursor.as_ref()) {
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
            let expired = candidate.ended_at() + self.limits.max_age_ms <= now;
            match self.over_capacity() {
                Ok(over) if !expired && !over => break,
                Ok(_) => {
                    let verdict = self.clear_unified(&candidate, now);
                    pass.count(candidate.id(), verdict);
                }
                Err(e) => {
                    pass.failed.push(e);
                    return pass;
                }
            }
            self.cursor = Some((candidate.ended_at(), candidate.id().to_owned()));
        }
        pass.to = self.cursor.take();
        pass.complete = true;
        pass
    }

    /// 写入批次或全局替换检查点开始前：检查点占用超过上限时，从最早收束的开始清理可以安全清理的
    /// （Agent 批次与手动全局替换统一按 5 GB 共享容量参与）；每处理一个候选都重读去重后的占用，
    /// 回到上限内就放行。已被别处清理或改为受保护的跳过，无法核实的保留并继续（评审修复 P-5）。仍超过上限时返回拒绝
    /// 的说明：逐个列出挡住的对象、实际原因与出路（评审修复 S-3）。
    pub fn make_room(&self) -> Result<(), String> {
        if !self.over_capacity()? {
            return Ok(());
        }
        let candidates = self.unified_candidates(None)?;
        let mut blocked = vec![];
        for candidate in candidates {
            let is_replace = matches!(candidate, UnifiedCandidate::Replace(_));
            match self.clear_unified(&candidate, crate::shared::now_millis()) {
                Verdict::Cleared | Verdict::Changed => {}
                Verdict::Held(hold) => blocked.push((
                    is_replace,
                    candidate.id().to_owned(),
                    way_out(hold, is_replace),
                )),
                Verdict::Unverified(e) => blocked.push((
                    is_replace,
                    candidate.id().to_owned(),
                    format!("无法核实（{e}），可以稍后重试"),
                )),
            }
            if !self.over_capacity()? {
                return Ok(());
            }
        }
        Err(full(self.limits.max_bytes, &blocked))
    }

    fn over_capacity(&self) -> Result<bool, String> {
        let bytes = CoreStore::lock(&self.store)?
            .checkpoint_bytes()
            .map_err(unchecked)?;
        Ok(bytes > self.limits.max_bytes)
    }

    fn clear_unified(&self, candidate: &UnifiedCandidate, now: i64) -> Verdict {
        match candidate {
            UnifiedCandidate::Batch(batch) => self.clear(batch, now),
            UnifiedCandidate::Replace(replace) => self.clear_replace(replace, now),
        }
    }

    /// 删除前按此刻的事实（重新读取批次）判断；核心库的清理事务里再核对一次固定、Run 与恢复。
    fn clear(&self, candidate: &RetentionCandidate, now: i64) -> Verdict {
        #[cfg(test)]
        if let Some(seam) = self.before_clear.get()
            && let Err(e) = seam(&candidate.batch_id)
        {
            return Verdict::Unverified(e);
        }
        match self.hold(&candidate.batch_id) {
            Err(e) => return Verdict::Unverified(e),
            Ok(Some(hold)) => return Verdict::Held(hold),
            Ok(None) => {}
        }
        let cleared = CoreStore::lock(&self.store).and_then(|mut store| {
            store
                .clear_batch_checkpoints(&candidate.batch_id, now)
                .map_err(|e| format!("检查点没能清理：{e}"))
        });
        match cleared {
            Ok(true) => Verdict::Cleared,
            Ok(false) => Verdict::Changed,
            Err(e) => Verdict::Unverified(e),
        }
    }

    /// 清理全局替换手动检查点：先读最新保护状态，核心库清理事务内再次重查撤销中与 Held 保护，
    /// 并原子释放 `before_blob` 引用且标记 `replace_operation` 为 `cleared`。
    fn clear_replace(&self, candidate: &ReplaceRetentionCandidate, now: i64) -> Verdict {
        #[cfg(test)]
        if let Some(seam) = self.before_clear.get()
            && let Err(e) = seam(&candidate.operation_id)
        {
            return Verdict::Unverified(e);
        }
        match self.replace_hold(&candidate.operation_id) {
            Err(e) => return Verdict::Unverified(e),
            Ok(Some(hold)) => return Verdict::Held(hold),
            Ok(None) => {}
        }
        let cleared = CoreStore::lock(&self.store).and_then(|mut store| {
            store
                .clear_replace_checkpoints(&candidate.operation_id, now)
                .map_err(|e| format!("替换检查点没能清理：{e}"))
        });
        match cleared {
            Ok(true) => Verdict::Cleared,
            Ok(false) => Verdict::Changed,
            Err(e) => Verdict::Unverified(e),
        }
    }
}

/// 保留理由对应的出路。
fn way_out(hold: Hold, is_replace: bool) -> String {
    if is_replace {
        return match hold {
            Hold::Pinned => "已固定，可以取消固定",
            Hold::PendingReview => "有待审阅的改动，可以审阅（接受或恢复）",
            Hold::Conflict => "撤销存在冲突（已暂缓），可以处理冲突",
            Hold::Restoring => "正在撤销恢复中，可以等待撤销结束",
            Hold::RunInFlight => "全局替换尚未结束，可以等它结束",
        }
        .to_owned();
    }
    match hold {
        Hold::Pinned => "已固定，可以取消固定",
        Hold::PendingReview => "有待审阅的改动，可以审阅（接受或恢复）",
        Hold::Conflict => "恢复有冲突，可以处理冲突",
        Hold::Restoring => "恢复中，可以等待恢复结束",
        Hold::RunInFlight => "所属 Run 尚未结束，可以等它结束",
    }
    .to_owned()
}

/// 仍超过上限时的拒绝说明：生效的上限，以及挡住的每个批次或替换操作。
fn full(max_bytes: i64, blocked: &[(bool, String, String)]) -> String {
    let each = blocked
        .iter()
        .map(|(is_replace, id, why)| {
            if *is_replace {
                format!("全局替换 {id}：{why}")
            } else {
                format!("批次 {id}：{why}")
            }
        })
        .collect::<Vec<_>>()
        .join("；");
    format!(
        "检查点占用已超过 {}，且没有可以安全清理的检查点，未开始写入，命令未执行。{each}",
        bytes_text(max_bytes)
    )
}

/// 容量上限的读法。
fn bytes_text(bytes: i64) -> String {
    match bytes {
        b if b > 0 && b % 1_000_000_000 == 0 => format!("{} GB", b / 1_000_000_000),
        b if b > 0 && b % 1_000_000 == 0 => format!("{} MB", b / 1_000_000),
        b => format!("{b} 字节"),
    }
}

fn unchecked(e: rusqlite::Error) -> String {
    format!("检查点占用核对失败，未开始写入：{e}")
}

fn judge_replace(candidate: &ReplaceRetentionCandidate) -> Option<Hold> {
    if candidate.in_flight {
        return Some(Hold::RunInFlight);
    }
    if candidate.undoing {
        return Some(Hold::Restoring);
    }
    if candidate.held {
        return Some(Hold::Conflict);
    }
    None
}

/// 保留理由，按核心库事实与批次此刻的审阅（不可审阅的批次没有审阅）。
/// 固定、未结束 Run 与恢复中均取自核心库单一谓词（票 137）。
fn judge(candidate: &RetentionCandidate, review: Option<&BatchReview>) -> Option<Hold> {
    if candidate.pinned {
        return Some(Hold::Pinned);
    }
    if candidate.run_in_flight {
        return Some(Hold::RunInFlight);
    }
    if candidate.restoring {
        return Some(Hold::Restoring);
    }
    let review = review?;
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
