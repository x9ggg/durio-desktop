//! 未保存缓冲的保护（票 51；票 22「退出与崩溃」「双向同步」、票 09「编辑器缓冲与外部修改」）。
//!
//! - 草稿：UI 把未保存缓冲连同它依据的磁盘版本存进应用数据区的核心库；强制退出后启动时读回，核对材料完好
//!   与此刻的磁盘状态后交给 UI 恢复成未保存的标签。恢复只读，不写磁盘，也不替用户选择。
//! - 宿主写入前的门控：可协调的宿主写入（之后的受管写入工具与恢复）要覆盖有未保存缓冲的文件时，先登记、
//!   通知 UI 并等待用户三选，不超时；写入方放弃等待时记为撤回。发送任务时的门控由 UI 呈现，决定在这里登记。
//!   决定只说明用户选了什么，是否落盘以编辑器的保存记录为准。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    BufferDraft, BufferGateEvent, BufferGateRequest, CheckFile, DraftContent, FileContent,
    GateChoice, GateDecision, OpenedFile, RecoveredDraft,
};
use tokio::sync::oneshot;

use crate::editor::Editor;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::store::{CoreStore, Occasion, StoredDraft};

pub type Notify = Arc<dyn Fn(UiEvent) + Send + Sync>;

pub struct Buffers {
    store: Arc<Mutex<CoreStore>>,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "宿主写入前的门控由票 61 受管写入与票 63 恢复调用；本票只在测试中调用"
        )
    )]
    notify: Notify,
    /// 等待用户选择的宿主写入门控：决定身份 → 交回选择的通道。
    pending: Mutex<HashMap<String, oneshot::Sender<GateChoice>>>,
}

impl Buffers {
    pub fn new(store: Arc<Mutex<CoreStore>>, notify: Notify) -> Arc<Self> {
        Arc::new(Self {
            store,
            notify,
            pending: Mutex::default(),
        })
    }

    /// 保存（替换）一份草稿。
    pub fn put_draft(&self, draft: &BufferDraft) -> Result<(), String> {
        CoreStore::lock(&self.store)?
            .put_draft(draft)
            .map_err(|e| format!("没能保存未保存内容的草稿：{e}"))
    }

    /// 缓冲已保存、已放弃或标签已关闭：删除它的草稿。
    pub fn drop_draft(&self, workspace_id: &str, target: &str) -> Result<(), String> {
        CoreStore::lock(&self.store)?
            .drop_draft(workspace_id, target)
            .map(|_| ())
            .map_err(|e| format!("没能删除草稿：{e}"))
    }

    /// 某个 Workspace 留下的草稿：材料是否完好，以及此刻的磁盘状态。读取失败为 `Err`（UI 应明确显示）。
    pub fn recover(
        &self,
        workspace_id: &str,
        editor: &Editor,
    ) -> Result<Vec<RecoveredDraft>, String> {
        let (drafts, root) = {
            let store = CoreStore::lock(&self.store)?;
            let failed = |e: rusqlite::Error| format!("无法读取恢复内容：{e}");
            let drafts = store.drafts(workspace_id).map_err(failed)?;
            let root = store.workspace_root(workspace_id).map_err(failed)?;
            (drafts, root.map(|(root, _)| root))
        };
        Ok(drafts
            .into_iter()
            .map(|draft| recovered(draft, root.as_deref(), editor))
            .collect())
    }

    /// 登记发送任务时的门控决定，返回决定的身份（之后的保存据此关联）。
    pub fn record_send(&self, decision: &GateDecision) -> Result<String, String> {
        CoreStore::lock(&self.store)?
            .record_decision(
                &decision.workspace_id,
                Occasion::SendTask,
                None,
                &decision.files,
                Some(decision.choice),
            )
            .map_err(|e| format!("没能记录未保存门控的决定：{e}"))
    }

    /// 宿主要覆盖写入 `targets`（真实路径）前调用：其中有未保存缓冲时登记并通知 UI，等用户选择，
    /// 不超时；没有未保存缓冲时为 `Ok(None)`，不登记。返回的 future 被丢弃时记为撤回并通知 UI。
    /// `Err` 表示必要记录失败，写入方不应继续。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "宿主写入前的门控由票 61 受管写入与票 63 恢复调用；本票只在测试中调用"
        )
    )]
    pub async fn before_overwrite(
        self: &Arc<Self>,
        workspace_id: &str,
        run_id: Option<&str>,
        targets: &[String],
    ) -> Result<Option<GateChoice>, String> {
        let failed = |e: rusqlite::Error| format!("没能登记宿主写入前的门控：{e}");
        let (id, files) = {
            let mut store = CoreStore::lock(&self.store)?;
            let files = store.drafted(workspace_id, targets).map_err(failed)?;
            if files.is_empty() {
                return Ok(None);
            }
            let id = store
                .record_decision(workspace_id, Occasion::HostWrite, run_id, &files, None)
                .map_err(failed)?;
            (id, files)
        };
        let (answer, chosen) = oneshot::channel();
        unpoisoned(&self.pending).insert(id.clone(), answer);
        let waiting = Waiting {
            buffers: self.clone(),
            id: id.clone(),
        };
        (self.notify)(UiEvent::BufferGate(BufferGateEvent::Asked {
            request: BufferGateRequest {
                id,
                workspace_id: workspace_id.to_owned(),
                run_id: run_id.map(str::to_owned),
                files,
            },
        }));
        let choice = chosen.await.map_err(|_| "门控已关闭".to_owned());
        // 已答复的请求不在等待表中，丢弃 `waiting` 不会撤回它。
        drop(waiting);
        choice.map(Some)
    }

    /// UI 交回用户对宿主写入门控的选择（保存并继续／放弃我的修改／让 durio 先写）。选择先记下，
    /// 再交给等待的写入方；记不下时写入方继续等待。
    pub fn answer(&self, id: &str, choice: GateChoice) -> Result<(), String> {
        if !matches!(
            choice,
            GateChoice::Save | GateChoice::Discard | GateChoice::WriteFirst
        ) {
            return Err(format!("{choice:?} 不是宿主写入门控的选项"));
        }
        let mut pending = unpoisoned(&self.pending);
        if !pending.contains_key(id) {
            return Err("这个写入请求已结束或不存在".to_owned());
        }
        CoreStore::lock(&self.store)?
            .decide(id, choice)
            .map_err(|e| format!("没能记录选择：{e}"))?;
        let answer = pending.remove(id).expect("刚核对过");
        let _ = answer.send(choice);
        Ok(())
    }

    /// 写入方不再等待：从等待表移除，记为撤回并通知 UI。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "宿主写入前的门控由票 61 受管写入与票 63 恢复调用；本票只在测试中调用"
        )
    )]
    fn withdraw(&self, id: &str) {
        if unpoisoned(&self.pending).remove(id).is_none() {
            return;
        }
        let recorded = CoreStore::lock(&self.store).and_then(|mut s| {
            s.decide(id, GateChoice::Withdrawn)
                .map_err(|e| e.to_string())
        });
        if let Err(e) = recorded {
            eprintln!("[durio] 撤回的宿主写入门控 {id} 没有记下：{e}");
        }
        (self.notify)(UiEvent::BufferGate(BufferGateEvent::Withdrawn {
            id: id.to_owned(),
        }));
    }
}

/// 等待中的宿主写入门控；写入方丢弃等待时撤回。
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "宿主写入前的门控由票 61 受管写入与票 63 恢复调用；本票只在测试中调用"
    )
)]
struct Waiting {
    buffers: Arc<Buffers>,
    id: String,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.buffers.withdraw(&self.id);
    }
}

/// 一份草稿的恢复结果：材料完好时重建为依据原版本的未保存缓冲，并附上此刻的磁盘状态。
fn recovered(draft: StoredDraft, root: Option<&str>, editor: &Editor) -> RecoveredDraft {
    let disk = editor.check(&CheckFile {
        path: draft.path.clone(),
        target: draft.target.clone(),
    });
    let in_workspace = root.and_then(|root| {
        Path::new(&draft.target)
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .map(str::to_owned)
    });
    let content = match draft.content {
        Ok((encoding, eol, text)) => DraftContent::Intact {
            file: OpenedFile {
                path: draft.path.clone(),
                target: draft.target.clone(),
                in_workspace,
                version: draft.base,
                content: FileContent::Text {
                    text,
                    encoding: Some(encoding),
                    eol,
                    mixed_eol: false,
                    read_only: None,
                },
            },
        },
        Err(detail) => DraftContent::Damaged { detail },
    };
    RecoveredDraft {
        path: draft.path,
        target: draft.target,
        saved_at: draft.saved_at,
        content,
        disk,
    }
}

#[cfg(test)]
mod tests;
