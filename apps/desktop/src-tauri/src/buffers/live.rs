//! 在 WebView 保护目标模型之后取得快照。快照的 IPC 回执一直等到实际写入方释放交接。
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use durio_protocol::app::{BufferGateEvent, EditorBufferProbe, EditorProbeAnswer, LiveGateFile};
use rustix::fs::{self, Stat};
use tokio::sync::{oneshot, watch};

use super::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::workspace_files::ObjectIdentity;

const EDITOR_REPLY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct EditorProbes {
    active: Mutex<ActiveWrites>,
}

#[derive(Default)]
struct ActiveWrites {
    probes: HashMap<String, PendingProbe>,
    /// 另存期间曾重叠的同目录目标。即使交接已释放，也要在打开新文件后核对它们是否指向同一对象。
    saving_as: HashMap<String, HashSet<String>>,
}

struct PendingProbe {
    workspace_id: String,
    targets: HashSet<String>,
    reply: Option<oneshot::Sender<EditorProbeAnswer>>,
    finished: watch::Receiver<()>,
    saw_provisional_target: bool,
}

impl ActiveWrites {
    fn add_probe(&mut self, id: String, pending: PendingProbe) -> Result<(), String> {
        if let Some(target) = pending.targets.iter().find(|target| {
            self.saving_as
                .keys()
                .any(|saving| saving == *target || same_sibling_object(saving, target))
        }) {
            return Err(format!("{target} 正在另存为，请等这次保存结束后重试"));
        }
        for (saving, peers) in &mut self.saving_as {
            peers.extend(
                pending
                    .targets
                    .iter()
                    .filter(|target| same_parent(saving, target))
                    .cloned(),
            );
        }
        self.probes.insert(id, pending);
        Ok(())
    }
}

fn same_parent(left: &str, right: &str) -> bool {
    Path::new(left).parent() == Path::new(right).parent()
}

fn names_object(path: &str, object: ObjectIdentity) -> bool {
    fs::lstat(path).is_ok_and(|stat| ObjectIdentity::from(&stat) == object)
}

fn same_sibling_object(left: &str, right: &str) -> bool {
    same_parent(left, right)
        && fs::lstat(left).is_ok_and(|stat| names_object(right, (&stat).into()))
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
            saw_provisional_target: false,
        };
        unpoisoned(&self.active).add_probe(id.clone(), pending)?;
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

    pub(super) fn reserve_save_as(&self, target: String) -> Option<SaveAsLease<'_>> {
        let mut active = unpoisoned(&self.active);
        if active.saving_as.contains_key(&target) {
            return None;
        }
        let mut peers = HashSet::new();
        for pending in active.probes.values().flat_map(|probe| &probe.targets) {
            if pending == &target {
                return None;
            }
            if same_parent(pending, &target) {
                peers.insert(pending.clone());
            }
        }
        active.saving_as.insert(target.clone(), peers);
        Some(SaveAsLease {
            probes: self,
            target,
        })
    }

    pub(super) fn answer(
        &self,
        id: &str,
        workspace_id: &str,
        answer: EditorProbeAnswer,
    ) -> Result<watch::Receiver<()>, String> {
        let mut active = unpoisoned(&self.active);
        let Some(pending) = active.probes.get_mut(id) else {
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
            .probes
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

impl EditorLease<'_> {
    pub(super) fn saw_provisional_target(&self) -> bool {
        unpoisoned(&self.probes.active).probes[&self.id].saw_provisional_target
    }
}

impl Drop for EditorLease<'_> {
    fn drop(&mut self) {
        unpoisoned(&self.probes.active).probes.remove(&self.id);
    }
}

pub(super) struct SaveAsLease<'a> {
    probes: &'a EditorProbes,
    target: String,
}

impl SaveAsLease<'_> {
    pub(super) fn conflicts_after_create(&self, opened: &Stat) -> bool {
        let peers = unpoisoned(&self.probes.active).saving_as[&self.target].clone();
        let object = ObjectIdentity::from(opened);
        let aliases: HashSet<_> = peers
            .into_iter()
            .filter(|peer| names_object(peer, object))
            .collect();
        if aliases.is_empty() {
            return false;
        }
        // 必须在清理空文件之前留下此事实，基线核对才能识别期间已出现又消失的目标。
        for probe in unpoisoned(&self.probes.active).probes.values_mut() {
            if !probe.targets.is_disjoint(&aliases) {
                probe.saw_provisional_target = true;
            }
        }
        true
    }
}

impl Drop for SaveAsLease<'_> {
    fn drop(&mut self) {
        unpoisoned(&self.probes.active)
            .saving_as
            .remove(&self.target);
    }
}
