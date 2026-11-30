//! 宿主内的维护作业（票 126、票 19 Q21）：启动时运行一次，之后每 6 小时一次；单次不超过 5 分钟，
//! 时间片用完就让出，下次从断点继续。本票只承担 Blob 回收。

use std::sync::{Arc, Mutex};

use crate::blob_store::{BlobStore, Collect};
use crate::checkpoint_retention::Retention;
use crate::data_area::AppDataArea;
use crate::store::{CoreStore, StoreCorruptionGate};

/// UTC 毫秒时钟；测试注入。
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// 两次运行的间隔。
const INTERVAL: std::time::Duration = std::time::Duration::from_secs(6 * 3600);
/// 单次运行的时间片。
const SLICE_MS: i64 = 5 * 60_000;
/// 没有引用的 Blob 至少落盘（或最近一次写入同内容）这么久才回收：防止误删引用尚未提交的在途写入。
pub(crate) const GRACE_MS: i64 = 24 * 3_600_000;

pub struct Maintenance {
    store: Arc<Mutex<CoreStore>>,
    corruption: Option<Arc<StoreCorruptionGate>>,
    blobs: Arc<BlobStore>,
    area: Arc<AppDataArea>,
    clock: Clock,
    /// Blob 回收的断点：上次处理到的最后一个标识；None 表示从头开始。
    blob_cursor: Option<String>,
    /// 过期检查点的清理（票 127），先于 Blob 回收：清理解除的引用在同一次运行里回收。
    checkpoints: Retention,
}

/// Blob 回收一个时间片的范围与结果。
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct BlobPass {
    from: Option<String>,
    to: Option<String>,
    complete: bool,
    removed: u64,
    referenced: u64,
    fresh: u64,
    /// 有导出在途，这一轮留下的（评审修复 P-11）。
    deferred: u64,
    failed: Vec<String>,
}

impl BlobPass {
    fn count(&mut self, id: &str, verdict: Result<Collect, String>) {
        match verdict {
            Ok(Collect::Removed) => self.removed += 1,
            Ok(Collect::Referenced) => self.referenced += 1,
            Ok(Collect::Fresh) => self.fresh += 1,
            Ok(Collect::Exporting) => self.deferred += 1,
            Err(e) => self.failed.push(format!("Blob {id}：{e}")),
        }
    }
}

impl Maintenance {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        area: Arc<AppDataArea>,
        clock: Clock,
    ) -> Self {
        let corruption = CoreStore::lock(&store).ok().map(|s| s.corruption());
        Self {
            checkpoints: Retention::new(store.clone(), blobs.clone()),
            store,
            corruption,
            blobs,
            area,
            clock,
            blob_cursor: None,
        }
    }

    fn is_corrupt_halted(&self) -> bool {
        self.corruption
            .as_ref()
            .is_some_and(|gate| gate.is_halted())
    }

    /// 在当前 Tokio 运行时上开始：立即运行一次，之后每隔 [`INTERVAL`] 一次，每次在阻塞线程上运行一个时间片。
    pub fn start(mut self) -> tokio::task::AbortHandle {
        tokio::spawn(async move {
            loop {
                if self.is_corrupt_halted() {
                    return;
                }
                self = match tokio::task::spawn_blocking(move || {
                    self.run_once();
                    self
                })
                .await
                {
                    Ok(job) => job,
                    Err(error) => {
                        eprintln!("[durio] 维护作业异常结束：{error}");
                        return;
                    }
                };
                if self.is_corrupt_halted() {
                    return;
                }
                tokio::time::sleep(INTERVAL).await;
            }
        })
        .abort_handle()
    }

    /// 运行一个时间片，范围与结果追加到宿主日志；一旦核心库进入损坏停写保护态，立即停止一切清理与快照裁剪（票 152）。
    pub fn run_once(&mut self) {
        if self.is_corrupt_halted() {
            return;
        }
        let started = (self.clock)();
        let checkpoints = self.checkpoints.sweep(&*self.clock, started + SLICE_MS);
        if self.is_corrupt_halted() {
            return;
        }
        let blobs = self.collect_blobs(started + SLICE_MS);
        if self.is_corrupt_halted() {
            return;
        }
        let record = serde_json::json!({
            "at": started,
            "event": "maintenance",
            "checkpoints": checkpoints,
            "blobs": blobs,
            "snapshots": crate::snapshot_retention::prune(&self.area),
        });
        if let Err(problem) = crate::host::append_host_log(&self.area, record) {
            eprintln!("[durio] {problem}");
        }
    }

    /// 从断点起按标识顺序逐份核对并回收，到 `until` 时让出。
    fn collect_blobs(&mut self, until: i64) -> BlobPass {
        let mut pass = BlobPass {
            from: self.blob_cursor.clone(),
            ..BlobPass::default()
        };
        let columns = match self.reference_columns() {
            Ok(columns) => columns,
            Err(e) => {
                pass.failed.push(e);
                return pass;
            }
        };
        let first = self
            .blob_cursor
            .as_deref()
            .map_or(0, |id| u8::from_str_radix(&id[..2], 16).unwrap_or(0));
        for shard in first..=u8::MAX {
            if self.is_corrupt_halted() {
                pass.to = self.blob_cursor.clone();
                return pass;
            }
            for id in self.shard_ids(&format!("{shard:02x}"), &mut pass.failed) {
                if self.is_corrupt_halted() {
                    pass.to = self.blob_cursor.clone();
                    return pass;
                }
                if self.blob_cursor.as_ref().is_some_and(|done| id <= *done) {
                    continue;
                }
                let now = (self.clock)();
                if now >= until {
                    pass.to = self.blob_cursor.clone();
                    return pass;
                }
                pass.count(&id, self.collect_one(&id, &columns, now - GRACE_MS));
                self.blob_cursor = Some(id);
            }
        }
        pass.to = self.blob_cursor.take();
        pass.complete = true;
        pass
    }

    /// 此刻的引用列；一列也没有时不回收（否则一切都会被当作无人引用）。
    fn reference_columns(&self) -> Result<Vec<(String, String)>, String> {
        let columns = CoreStore::lock(&self.store)?
            .blob_reference_columns()
            .map_err(|e| format!("无法列出 Blob 引用：{e}"))?;
        if columns.is_empty() {
            return Err("核心库里没有找到任何 Blob 引用列，未回收".into());
        }
        Ok(columns)
    }

    /// 一个分片里的全部标识：Blob 目录里的文件与核心库里的登记，排序去重。读不到的一侧记入 `failed`。
    fn shard_ids(&self, prefix: &str, failed: &mut Vec<String>) -> Vec<String> {
        let mut ids = self.blobs.ids_with_prefix(prefix).unwrap_or_else(|e| {
            failed.push(format!("无法列出 Blob 目录 {prefix}：{e}"));
            Vec::new()
        });
        match CoreStore::lock(&self.store)
            .and_then(|s| s.blob_ids_with_prefix(prefix).map_err(|e| e.to_string()))
        {
            Ok(rows) => ids.extend(rows),
            Err(e) => failed.push(format!("无法列出 Blob 登记 {prefix}：{e}")),
        }
        ids.sort();
        ids.dedup();
        ids
    }

    /// 持核心库连接（先于 Blob 写入闸）回收一份：此刻的引用与宽限期都在删除前核对。
    fn collect_one(
        &self,
        id: &str,
        columns: &[(String, String)],
        cutoff: i64,
    ) -> Result<Collect, String> {
        let mut store = CoreStore::lock(&self.store)?;
        self.blobs.collect(id, cutoff, || {
            store
                .release_blob(id, columns, cutoff)
                .map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests;
