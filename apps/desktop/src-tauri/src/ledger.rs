//! 撤销与清除账本（票 129、票 125 第 6 节）：应用数据区里追加式的 `ledger/`，不属于核心库，快照与被替换的库里
//! 都没有它。每次清除写一条；快照恢复后按它重放，删掉的内容不随旧核心库回来。彻底清除（票 130）也写在这里。

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::blob_store::BlobStore;
use crate::data_area::AppDataArea;
use crate::store::{Cleaning, CoreStore, EraseProjectStored, Erasing, ProjectErasing};

const FILE: &str = "erasures.jsonl";

/// 模型服务写进撤销与清除账本的动作（票 151、票 19 Q12）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelServiceLedgerAction {
    Revoke,
    Delete,
}

/// 账本的一条：类别、目标身份与时间。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Entry {
    ContentCleanup {
        at: i64,
        run_ids: Vec<String>,
    },
    /// 追踪彻底清除（票 130）。
    Erasure {
        at: i64,
        run_ids: Vec<String>,
    },
    /// 项目彻底清除（票 149）：快照恢复及后续完整备份恢复后按此条目重放，确保已清除项目绝不复活。
    ProjectErasure {
        at: i64,
        project_id: String,
    },
    /// 批准撤销（票 151）：备份／快照恢复后幂等重放，确保已撤销的批准不复活。
    ApprovalRevocation {
        at: i64,
        approval_id: String,
    },
    /// Workspace 权限规则删除（票 151）：备份／快照恢复后幂等重放，确保已删除的规则不复活。
    WorkspaceRuleRemoval {
        at: i64,
        rule_id: i64,
        workspace_id: String,
    },
    /// 模型服务撤权／删除（票 151）：备份／快照恢复后幂等重放，确保已撤权或已删除服务不复活。
    ModelServiceRevocation {
        at: i64,
        service_id: i64,
        action: ModelServiceLedgerAction,
    },
}

pub struct Ledger {
    dir: PathBuf,
}

impl Ledger {
    pub fn new(area: &AppDataArea) -> Self {
        Self {
            dir: area.root().join("ledger"),
        }
    }

    /// 追加一条并落盘；保留底层 `StorageErrorKind` 分类供调用方识别 `ENOSPC`（票 171）。
    pub fn append_typed(
        &self,
        entry: &Entry,
    ) -> Result<(), (crate::storage_gate::StorageErrorKind, String)> {
        let created = !self.dir.exists();
        let mut line = serde_json::to_vec(entry).expect("账本条目可以序列化");
        line.push(b'\n');
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| {
                let mut file = OpenOptions::new()
                    .create(true)
                    .read(true)
                    .write(true)
                    .truncate(false)
                    .open(self.dir.join(FILE))?;
                let mut bytes = vec![];
                file.read_to_end(&mut bytes)?;
                let complete = bytes.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
                file.set_len(complete as u64)?;
                file.seek(SeekFrom::Start(complete as u64))?;
                file.write_all(&line)?;
                file.sync_all()
            })
            .and_then(|()| match created {
                true => File::open(&self.dir)?.sync_all(),
                false => Ok(()),
            })
            .map_err(|e| {
                (
                    crate::storage_gate::classify_io_error(&e),
                    format!("无法写入撤销与清除账本 {}：{e}", self.dir.display()),
                )
            })
    }

    /// 追加一条并落盘；第一次写时连同目录一起落盘。之前写到一半中断留下的末尾（最后一个换行之后的字节）先在同一次
    /// 写入里截去，新条目不与它接成一行（评审修复 P-4）；完整的行原样保留。调用方持核心库的锁，账本没有别的写入者。
    pub fn append(&self, entry: &Entry) -> Result<(), String> {
        self.append_typed(entry).map_err(|(_, detail)| detail)
    }

    /// 全部条目，按写入顺序。写到一半中断留下的末行（没有换行）不算。
    pub fn entries(&self) -> Result<Vec<Entry>, String> {
        let path = self.dir.join(FILE);
        let text = match std::fs::read_to_string(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            read => read.map_err(|e| format!("无法读取撤销与清除账本 {}：{e}", path.display()))?,
        };
        let complete = text.rfind('\n').map_or("", |end| &text[..end]);
        complete
            .lines()
            .filter(|l| !l.is_empty())
            .map(|line| {
                serde_json::from_str(line)
                    .map_err(|e| format!("撤销与清除账本 {} 有无法读取的条目：{e}", path.display()))
            })
            .collect()
    }
}

/// 按账本重放全部条目，返回重放后起了作用的条数。不按快照时间筛选：恢复后的那次启动迁移时会另存一份仍含原内容、
/// 时间却晚于这些条目的快照，以后恢复它也要重放。可以重复执行：已清理的 Run 没有额外效果。
pub fn replay(ledger: &Ledger, store: &mut CoreStore, blobs: &BlobStore) -> Result<u32, String> {
    let empty = crate::trace_cleanup::empty_blob(blobs)?;
    let mut replayed = 0;
    for entry in ledger.entries()? {
        let applied = match entry {
            Entry::ContentCleanup { at, run_ids } => !store
                .clean_run_content(&run_ids, &empty, at, Cleaning::Replay, |_| Ok(()))?
                .cleared
                .is_empty(),
            Entry::Erasure { at, run_ids } => !store
                .erase_runs(&run_ids, &HashMap::new(), at, Erasing::Replay, |_| Ok(()))?
                .done
                .erased
                .is_empty(),
            Entry::ProjectErasure { at, project_id } => matches!(
                store.erase_project(&project_id, at, ProjectErasing::Replay, || Ok(()))?,
                EraseProjectStored::Erased { .. }
            ),
            Entry::ApprovalRevocation { at, approval_id } => store
                .replay_approval_revocation(&approval_id, at)
                .map_err(|e| format!("重放批准撤销失败：{e}"))?,
            Entry::WorkspaceRuleRemoval {
                at,
                rule_id,
                workspace_id,
            } => store
                .replay_workspace_rule_removal(rule_id, &workspace_id, at)
                .map_err(|e| format!("重放 Workspace 规则删除失败：{e}"))?,
            Entry::ModelServiceRevocation {
                at,
                service_id,
                action,
            } => store
                .replay_model_service_revocation(service_id, action, at)
                .map_err(|e| format!("重放模型服务撤权／删除失败：{e}"))?,
        };
        if applied {
            replayed += 1;
        }
    }
    Ok(replayed)
}
