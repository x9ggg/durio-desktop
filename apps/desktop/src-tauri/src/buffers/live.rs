//! 核对 WebView 里尚未去抖落库的脏缓冲。这里等的是传输答复，不是用户选择。
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use durio_protocol::app::{BufferGateEvent, EditorBufferProbe, EditorProbeAnswer, LiveGateFile};
use tokio::sync::oneshot;

use super::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;

const EDITOR_REPLY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct EditorProbes {
    waiting: Mutex<HashMap<String, PendingProbe>>,
}

struct PendingProbe {
    workspace_id: String,
    targets: HashSet<String>,
    reply: oneshot::Sender<EditorProbeAnswer>,
}

impl EditorProbes {
    pub(super) async fn ask(
        &self,
        notify: &Notify,
        workspace_id: &str,
        targets: &[String],
    ) -> Result<Vec<LiveGateFile>, String> {
        let id = uuid::Uuid::now_v7().to_string();
        let (reply, received) = oneshot::channel();
        let pending = PendingProbe {
            workspace_id: workspace_id.to_owned(),
            targets: targets.iter().cloned().collect(),
            reply,
        };
        unpoisoned(&self.waiting).insert(id.clone(), pending);
        let _waiting = Waiting {
            probes: self,
            id: id.clone(),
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
            EditorProbeAnswer::Checked { files } => Ok(files),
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
    ) -> Result<(), String> {
        let mut waiting = unpoisoned(&self.waiting);
        let Some(pending) = waiting.get(id) else {
            return Ok(()); // 停止、超时或已经答复后，迟到回复不影响任何请求。
        };
        if pending.workspace_id != workspace_id || !pending.matches(&answer) {
            return Err("编辑器回复与待核对的工作目录或文件不符".into());
        }
        let pending = waiting.remove(id).expect("刚核对过");
        let _ = pending.reply.send(answer);
        Ok(())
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

struct Waiting<'a> {
    probes: &'a EditorProbes,
    id: String,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        unpoisoned(&self.probes.waiting).remove(&self.id);
    }
}
