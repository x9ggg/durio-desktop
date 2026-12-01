//! 未保存缓冲的保护（票 51；票 22「退出与崩溃」「双向同步」、票 09「编辑器缓冲与外部修改」）。
//!
//! - 草稿：UI 把未保存缓冲连同它依据的磁盘版本存进应用数据区的核心库；强制退出后启动时读回，核对材料完好
//!   与此刻的磁盘状态后交给 UI 恢复成未保存的标签。恢复只读，不写磁盘，也不替用户选择。
//! - 宿主写入前的门控：可协调的宿主写入（之后的受管写入工具与恢复）要覆盖有未保存缓冲的文件时，先登记、
//!   通知 UI 并等待用户三选，不超时；写入方放弃等待时记为撤回。发送任务时的门控由 UI 呈现，决定在这里登记。
//!   决定只说明用户选了什么，是否落盘以编辑器的保存记录为准。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use durio_protocol::app::{
    BufferDraft, BufferGateEvent, BufferGateRequest, CheckFile, DraftContent, EditorProbeAnswer,
    FileContent, GateChoice, GateDecision, GateFile, LiveGateFile, OpenedFile, RecoveredDraft,
};
use durio_protocol::lifecycle::QuitDiscard;
use tokio::sync::{oneshot, watch};

use crate::editor::Editor;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::store::{CoreStore, Occasion, StoredDraft};

mod live;
use live::EditorProbes;

pub type Notify = Arc<dyn Fn(UiEvent) + Send + Sync>;

#[derive(Debug, PartialEq, Eq)]
pub enum OverwriteFailure {
    Refused(String),
    Unrecorded(String),
}

/// 这一次写入中用户明确允许保留的模型或持久草稿。新编辑不继承同名文件的许可。
#[derive(Default)]
pub(crate) struct OverwritePermit(BTreeMap<String, DirtyFile>);

/// 只有持有该值才能在实时编辑器保护的目标上继续实际写入。
#[derive(Default)]
pub(crate) struct EditorWrite<'a> {
    lease: Option<live::EditorLease<'a>>,
}

impl EditorWrite<'_> {
    pub(crate) fn saw_provisional_target(&self) -> bool {
        self.lease
            .as_ref()
            .is_some_and(live::EditorLease::saw_provisional_target)
    }
}

pub(crate) struct EditorSaveAs<'a>(Option<live::SaveAsLease<'a>>);

impl EditorSaveAs<'_> {
    pub(crate) fn conflicts_after_create(&self, opened: &rustix::fs::Stat) -> bool {
        self.0
            .as_ref()
            .is_some_and(|lease| lease.conflicts_after_create(opened))
    }
}

#[derive(PartialEq, Eq)]
struct DirtyFile {
    base: String,
    revision: DirtyRevision,
}

#[derive(PartialEq, Eq)]
enum DirtyRevision {
    Live(String),
    Draft(i64),
}

impl From<OverwriteFailure> for String {
    fn from(error: OverwriteFailure) -> String {
        match error {
            OverwriteFailure::Refused(detail) | OverwriteFailure::Unrecorded(detail) => detail,
        }
    }
}

pub struct Buffers {
    store: Arc<Mutex<CoreStore>>,
    notify: Notify,
    editor: OnceLock<EditorProbes>,
    /// 等待用户选择的宿主写入门控：决定身份 → 交回选择的通道。
    pending: Mutex<HashMap<String, oneshot::Sender<GateChoice>>>,
}

impl Buffers {
    pub fn new(store: Arc<Mutex<CoreStore>>, notify: Notify) -> Arc<Self> {
        Arc::new(Self {
            store,
            notify,
            editor: OnceLock::new(),
            pending: Mutex::default(),
        })
    }

    /// WebView 宿主在交给界面使用前启用；无 UI 的独立夹具才只有落库草稿可核对。
    pub fn bind_editor(&self) {
        self.editor.get_or_init(EditorProbes::default);
    }

    pub fn answer_probe(
        &self,
        id: &str,
        workspace_id: &str,
        answer: EditorProbeAnswer,
    ) -> Result<watch::Receiver<()>, String> {
        self.editor
            .get()
            .ok_or("编辑器核对尚未启用")?
            .answer(id, workspace_id, answer)
    }

    pub async fn await_editor_writes(&self) {
        if let Some(editor) = self.editor.get() {
            editor.drain().await;
        }
    }

    /// 另存为没有目标标签。用实际创建的路径与宿主写入交接互斥，直到保存和结果记录结束。
    pub(crate) fn reserve_save_as(&self, target: String) -> Option<EditorSaveAs<'_>> {
        let lease = match self.editor.get() {
            Some(editor) => Some(editor.reserve_save_as(target)?),
            None => None,
        };
        Some(EditorSaveAs(lease))
    }

    pub fn discard_quit_drafts(
        &self,
        discards: &[QuitDiscard],
        orderly_quit: Option<&str>,
        prepare_marker: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        CoreStore::lock(&self.store)?.discard_quit_drafts(discards, orderly_quit, prepare_marker)
    }

    /// 保存（替换）一份草稿。
    pub fn put_draft(&self, draft: &BufferDraft) -> Result<i64, String> {
        CoreStore::lock(&self.store)?
            .put_draft(draft)
            .map_err(|e| format!("没能保存未保存内容的草稿：{e}"))
    }

    /// 缓冲已保存、已放弃或标签已关闭：删除它的草稿。
    pub fn drop_draft(&self, workspace_id: &str, target: &str) -> Result<(), String> {
        CoreStore::lock(&self.store)?
            .drop_draft(workspace_id, target)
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
            .map(|draft| recovered(workspace_id, draft, root.as_deref(), editor))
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

    /// 返回可持有至实际写入完成的编辑器交接。有未获准的缓冲时，先释放交接再等用户选择；
    /// 返回 None 表示用户已选择，写入方需重新准备。只有此次用户允许保留的版本可复用许可。
    pub(crate) async fn prepare_overwrite(
        self: &Arc<Self>,
        workspace_id: &str,
        run_id: Option<&str>,
        targets: &[String],
        permit: &mut OverwritePermit,
    ) -> Result<Option<EditorWrite<'_>>, OverwriteFailure> {
        if targets.is_empty() {
            return Ok(Some(EditorWrite::default()));
        }
        let (live, editor) = self.reserve_editor(workspace_id, targets).await?;
        let undecided: BTreeMap<_, _> = self
            .dirty_files(workspace_id, targets, live)?
            .into_iter()
            .filter(|(target, version)| permit.0.get(target) != Some(version))
            .collect();
        if undecided.is_empty() {
            return Ok(Some(editor));
        }
        drop(editor);
        let files = undecided
            .iter()
            .map(|(target, file)| GateFile {
                target: target.clone(),
                base: file.base.clone(),
            })
            .collect();
        let choice = self.wait_for_choice(workspace_id, run_id, files).await?;
        if choice == GateChoice::WriteFirst {
            permit.0.extend(undecided);
        }
        Ok(None)
    }

    /// 替换与撤销替换专属的实时编辑器交接（票 157，不走通用 `WriteFirst` 门控）：
    /// 通过 [`Self::reserve_editor`] 取得并持有 `EditorWrite` 交接直至写盘完成；
    /// 合并实时脏缓冲与落库草稿返回当前所有脏目标绝对路径，由调用方按替换（跳过）或撤销（Held）策略处理。
    pub(crate) async fn inspect_and_reserve_for_replace(
        &self,
        workspace_id: &str,
        targets: &[String],
    ) -> Result<(BTreeSet<String>, EditorWrite<'_>), OverwriteFailure> {
        if targets.is_empty() {
            return Ok((BTreeSet::new(), EditorWrite::default()));
        }
        let (live, editor) = self.reserve_editor(workspace_id, targets).await?;
        let dirty: BTreeSet<String> = self
            .dirty_files(workspace_id, targets, live)?
            .into_keys()
            .collect();
        Ok((dirty, editor))
    }

    async fn reserve_editor(
        &self,
        workspace_id: &str,
        targets: &[String],
    ) -> Result<(Vec<LiveGateFile>, EditorWrite<'_>), OverwriteFailure> {
        let Some(editor) = self.editor.get() else {
            return Ok((Vec::new(), EditorWrite::default()));
        };
        let (files, lease) = editor
            .ask(&self.notify, workspace_id, targets)
            .await
            .map_err(OverwriteFailure::Refused)?;
        Ok((files, EditorWrite { lease: Some(lease) }))
    }

    fn dirty_files(
        &self,
        workspace_id: &str,
        targets: &[String],
        live: Vec<LiveGateFile>,
    ) -> Result<BTreeMap<String, DirtyFile>, OverwriteFailure> {
        let drafts = CoreStore::lock(&self.store)
            .map_err(OverwriteFailure::Unrecorded)?
            .drafted(workspace_id, targets)
            .map_err(gate_record_failed)?;
        // 恢复材料可独立存在；有实时脏缓冲时以当前模型和磁盘依据为准。
        Ok(drafts
            .into_iter()
            .map(|(file, revision)| {
                (
                    file.target,
                    DirtyFile {
                        base: file.base,
                        revision: DirtyRevision::Draft(revision),
                    },
                )
            })
            .chain(live.into_iter().map(|file| {
                (
                    file.target,
                    DirtyFile {
                        base: file.base,
                        revision: DirtyRevision::Live(file.model),
                    },
                )
            }))
            .collect())
    }

    async fn wait_for_choice(
        self: &Arc<Self>,
        workspace_id: &str,
        run_id: Option<&str>,
        files: Vec<GateFile>,
    ) -> Result<GateChoice, OverwriteFailure> {
        let (id, files) = {
            let mut store = CoreStore::lock(&self.store).map_err(OverwriteFailure::Unrecorded)?;
            let id = store
                .record_decision(workspace_id, Occasion::HostWrite, run_id, &files, None)
                .map_err(gate_record_failed)?;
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
        let choice = chosen
            .await
            .map_err(|_| OverwriteFailure::Refused("门控已关闭".to_owned()));
        // 已答复的请求不在等待表中，丢弃 `waiting` 不会撤回它。
        drop(waiting);
        choice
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

fn gate_record_failed(error: rusqlite::Error) -> OverwriteFailure {
    OverwriteFailure::Unrecorded(format!("没能登记宿主写入前的门控：{error}"))
}

/// 等待中的宿主写入门控；写入方丢弃等待时撤回。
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
fn recovered(
    workspace_id: &str,
    draft: StoredDraft,
    root: Option<&str>,
    editor: &Editor,
) -> RecoveredDraft {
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
                workspace_id: in_workspace.as_ref().map(|_| workspace_id.to_owned()),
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
