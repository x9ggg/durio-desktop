//! 在 WebView 保护目标模型之后取得快照。快照的 IPC 回执一直等到实际写入方释放交接。
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use durio_protocol::app::{BufferGateEvent, EditorBufferProbe, EditorProbeAnswer, LiveGateFile};
use tokio::sync::{oneshot, watch};

use super::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;

const EDITOR_REPLY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct EditorProbes {
    active: Mutex<HashMap<String, PendingProbe>>,
}

struct PendingProbe {
    workspace_id: String,
    targets: HashSet<String>,
    reply: Option<oneshot::Sender<EditorProbeAnswer>>,
    finished: watch::Receiver<()>,
}

impl EditorProbes {
    pub(super) async fn ask<'a>(
        &'a self,
        notify: &Notify,
        workspace_id: &str,
        targets: &[String],
    ) -> Result<(Vec<LiveGateFile>, EditorLease<'a>), String> {
        let id = uuid::Uuid::now_v7().to_string();
        let (reply, received) = oneshot::channel();
        let (release, finished) = watch::channel(());
        let pending = PendingProbe {
            workspace_id: workspace_id.to_owned(),
            targets: targets.iter().cloned().collect(),
            reply: Some(reply),
            finished,
        };
        unpoisoned(&self.active).insert(id.clone(), pending);
        let lease = EditorLease {
            probes: self,
            id: id.clone(),
            _release: release,
        };
        notify(UiEvent::BufferGate(BufferGateEvent::Probe {
            request: EditorBufferProbe {
                id,
                workspace_id: workspace_id.to_owned(),
                targets: targets.to_vec(),
            },
        }));
        let answer = tokio::time::timeout(EDITOR_REPLY, received)
            .await
            .map_err(|_| "没能核对编辑器中的未保存内容，写入未获准".to_owned())?
            .map_err(|_| "编辑器核对已结束，写入未获准".to_owned())?;
        match answer {
            EditorProbeAnswer::Checked { files } => Ok((files, lease)),
            EditorProbeAnswer::OtherOwner { target } => Err(format!(
                "{target} 在其他工作目录有未保存内容，当前写入无法代它选择"
            )),
        }
    }

    pub(super) fn answer(
        &self,
        id: &str,
        workspace_id: &str,
        answer: EditorProbeAnswer,
    ) -> Result<watch::Receiver<()>, String> {
        let mut active = unpoisoned(&self.active);
        let Some(pending) = active.get_mut(id) else {
            // 停止或超时后，返回已经关闭的回执，不重新放行写入。
            return Ok(watch::channel(()).1);
        };
        if pending.workspace_id != workspace_id || !pending.matches(&answer) {
            return Err("编辑器回复与待核对的工作目录或文件不符".into());
        }
        if let Some(reply) = pending.reply.take() {
            let _ = reply.send(answer);
        }
        Ok(pending.finished.clone())
    }

    /// 新 WebView 在开始接收编辑前，等旧 WebView 已有的交接结束。新的询问由新监听器接收。
    pub(super) async fn drain(&self) {
        let outstanding: Vec<_> = unpoisoned(&self.active)
            .values()
            .map(|pending| pending.finished.clone())
            .collect();
        for mut finished in outstanding {
            let _ = finished.changed().await;
        }
    }
}

impl PendingProbe {
    fn matches(&self, answer: &EditorProbeAnswer) -> bool {
        match answer {
            EditorProbeAnswer::Checked { files } => {
                let mut seen = HashSet::new();
                files.iter().all(|file| {
                    self.targets.contains(&file.target)
                        && !file.model.is_empty()
                        && seen.insert(&file.target)
                })
            }
            EditorProbeAnswer::OtherOwner { target } => self.targets.contains(target),
        }
    }
}

pub(super) struct EditorLease<'a> {
    probes: &'a EditorProbes,
    id: String,
    _release: watch::Sender<()>,
}

impl Drop for EditorLease<'_> {
    fn drop(&mut self) {
        unpoisoned(&self.probes.active).remove(&self.id);
    }
}
