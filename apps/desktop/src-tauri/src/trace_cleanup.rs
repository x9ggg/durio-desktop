//! 追踪内容清理（票 129、票 11、票 19 Q16）：删除选中 Run 的对话、请求、流事件、回复、工具参数与结果、附件，
//! 留下骨架、用量与费用；每次清理在提交之前写一条撤销与清除账本。原内容的 Blob 解除引用后由维护作业回收。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{ContentCleanup, RunSelection};

use crate::blob_store::{BlobRef, BlobStore};
use crate::data_area::AppDataArea;
use crate::ledger::{Entry, Ledger};
use crate::store::{Cleaning, CoreStore};

pub struct TraceCleanup {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    ledger: Ledger,
}

/// 清理后必填的 Blob 引用改指这份空内容。
pub fn empty_blob(blobs: &BlobStore) -> Result<BlobRef, String> {
    blobs
        .put(b"", "application/octet-stream")
        .map_err(|e| format!("无法保存空内容：{e}"))
}

impl TraceCleanup {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        area: Arc<AppDataArea>,
    ) -> Self {
        Self {
            store,
            blobs,
            ledger: Ledger::new(&area),
        }
    }

    /// 预演：确认框据此写明范围、跳过的 Run 与仍在本机的附件；什么都不改。
    pub fn preview(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> Result<ContentCleanup, String> {
        self.run(workspace_id, selection, Cleaning::Preview)
    }

    /// 清理选择里的 Run。逐个选中时有不能清理的就整次不做，提示先结束；按日期选时跳过它们。
    pub fn clean(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
    ) -> Result<ContentCleanup, String> {
        let whole = matches!(selection, RunSelection::Runs { .. });
        self.run(workspace_id, selection, Cleaning::Clean { whole })
    }

    fn run(
        &self,
        workspace_id: &str,
        selection: &RunSelection,
        cleaning: Cleaning,
    ) -> Result<ContentCleanup, String> {
        let empty = empty_blob(&self.blobs)?;
        let mut store = crate::shared::unpoisoned(&self.store);
        let run_ids = store
            .selected_runs(workspace_id, selection)
            .map_err(|e| format!("读取所选 Run 失败：{e}"))?;
        let at = crate::shared::now_millis();
        store.clean_run_content(&run_ids, &empty, at, cleaning, |done| {
            self.ledger.append(&Entry::ContentCleanup {
                at,
                run_ids: done.cleared.clone(),
            })
        })
    }
}
