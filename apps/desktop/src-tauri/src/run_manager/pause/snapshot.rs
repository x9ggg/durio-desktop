//! 暂停期间的轻量磁盘指纹快照与恢复期漂移核对（票 172）。
//!
//! - 不写 `BlobStore`、不写 `CoreStore`，即使满盘也可安全采集与核对。
//! - 复用 `baseline` 的目录遍历排除规则，只比对 Workspace 内受保护文件及本 Run 已批准的外部资源。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::approvals::{self, Resource};

/// 暂停快照中直接读内容计算 SHA-256 的单文件上限（超过时按大小＋修改时间比对）。
const MAX_HASH_BYTES: u64 = 8 * 1024 * 1024;

/// 跳过与 `baseline` 一致的易变或构建目录，避免把版本库元数据误报为用户改动。
const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", ".durio-tmp"];

#[derive(Debug, Clone, PartialEq, Eq)]
enum EntryDigest {
    File {
        len: u64,
        modified_ns: i128,
        sha256: Option<[u8; 32]>,
    },
    Directory,
    Symlink(String),
}

type ResourceDigest = (Resource, Option<EntryDigest>);
type ApprovalSnapshot = (String, Vec<ResourceDigest>);

/// 暂停到达边界时记录的 Workspace 与已批准资源指纹。
#[derive(Debug, Clone)]
pub(crate) struct PauseDiskSnapshot {
    workspace_root: PathBuf,
    files: BTreeMap<String, EntryDigest>,
    approved_resources: Vec<ApprovalSnapshot>,
}

/// 恢复重验核对出的暂停期磁盘变化。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct PauseDiskDrift {
    pub(crate) created: Vec<String>,
    pub(crate) modified: Vec<String>,
    pub(crate) deleted: Vec<String>,
    pub(crate) changed_approval_ids: Vec<String>,
}

impl PauseDiskDrift {
    pub(crate) fn is_empty(&self) -> bool {
        self.created.is_empty()
            && self.modified.is_empty()
            && self.deleted.is_empty()
            && self.changed_approval_ids.is_empty()
    }

    pub(crate) fn has_workspace_changes(&self) -> bool {
        !self.created.is_empty() || !self.modified.is_empty() || !self.deleted.is_empty()
    }

    /// 生成交给 Provider（经 `HostFrame::ResumeRun.replan_note`）的显式重新规划说明。
    pub(crate) fn replan_note(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut lines = vec![
            "[durio 暂停恢复磁盘核对] 暂停期间文件版本已发生变化，暂停前准备的旧编辑／命令与受影响旧批准已失效，请基于最新磁盘状态重新核对并规划下一步：".to_owned(),
        ];
        if !self.modified.is_empty() {
            lines.push(format!("- 已修改：{}", self.modified.join(", ")));
        }
        if !self.created.is_empty() {
            lines.push(format!("- 已新建：{}", self.created.join(", ")));
        }
        if !self.deleted.is_empty() {
            lines.push(format!("- 已删除：{}", self.deleted.join(", ")));
        }
        if !self.changed_approval_ids.is_empty() {
            lines.push(format!(
                "- 受影响并已失效的旧批准：{}",
                self.changed_approval_ids.join(", ")
            ));
        }
        Some(lines.join("\n"))
    }
}

/// 采集暂停时刻的 Workspace 文件指纹及本 Run 当前有效批准目标的指纹。
pub(crate) fn capture(
    workspace_root: &Path,
    approvals: Vec<(String, Vec<Resource>)>,
) -> PauseDiskSnapshot {
    let mut files = BTreeMap::new();
    walk_dir(workspace_root, workspace_root, &mut files);
    let approved_resources = approvals
        .into_iter()
        .map(|(approval_id, resources)| {
            let items = resources
                .into_iter()
                .map(|resource| {
                    let digest = fingerprint_path(Path::new(&resource.resolved));
                    (resource, digest)
                })
                .collect();
            (approval_id, items)
        })
        .collect();
    PauseDiskSnapshot {
        workspace_root: workspace_root.to_path_buf(),
        files,
        approved_resources,
    }
}

/// 恢复取得裸 `WriteLease` 后，将当前磁盘状态与暂停快照逐项核对，得出变更路径与受影响旧批准。
pub(crate) fn diff(snapshot: &PauseDiskSnapshot) -> PauseDiskDrift {
    let mut current = BTreeMap::new();
    walk_dir(
        &snapshot.workspace_root,
        &snapshot.workspace_root,
        &mut current,
    );

    let mut drift = PauseDiskDrift::default();
    for (path, before) in &snapshot.files {
        match current.get(path) {
            None => drift.deleted.push(path.clone()),
            Some(after) if after != before => drift.modified.push(path.clone()),
            Some(_) => {}
        }
    }
    for path in current.keys() {
        if !snapshot.files.contains_key(path) {
            drift.created.push(path.clone());
        }
    }

    let mut affected = BTreeSet::new();
    for (approval_id, items) in &snapshot.approved_resources {
        let changed = items.iter().any(|(resource, before)| {
            if resource.action == durio_protocol::control::AccessAction::Keep {
                return false;
            }
            if !approvals::still_same(resource, &snapshot.workspace_root) {
                return true;
            }
            let after = fingerprint_path(Path::new(&resource.resolved));
            &after != before
        });
        if changed {
            affected.insert(approval_id.clone());
        }
    }
    drift.changed_approval_ids = affected.into_iter().collect();
    drift
}

fn walk_dir(root: &Path, dir: &Path, out: &mut BTreeMap<String, EntryDigest>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if SKIP_DIRS.contains(&name_str.as_ref()) || name_str == ".DS_Store" {
            continue;
        }
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let rel_key = rel.to_string_lossy().replace('\\', "/");
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            let target = fs::read_link(&path)
                .map(|t| t.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.insert(rel_key, EntryDigest::Symlink(target));
        } else if ft.is_dir() {
            out.insert(rel_key, EntryDigest::Directory);
            walk_dir(root, &path, out);
        } else if ft.is_file() {
            out.insert(rel_key, file_digest(&path, &meta));
        }
    }
}

fn fingerprint_path(path: &Path) -> Option<EntryDigest> {
    let meta = fs::symlink_metadata(path).ok()?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        let target = fs::read_link(path)
            .map(|t| t.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Some(EntryDigest::Symlink(target));
    }
    if ft.is_file() {
        return Some(file_digest(path, &meta));
    }
    if ft.is_dir() {
        // 对目录授权计算其子项摘要哈希，检测目录内文件在暂停期间被修改/增删。
        let mut children = BTreeMap::new();
        walk_dir(path, path, &mut children);
        let mut hasher = Sha256::new();
        for (rel, digest) in children {
            hasher.update(rel.as_bytes());
            hasher.update(b"\0");
            match digest {
                EntryDigest::Directory => hasher.update(b"D"),
                EntryDigest::Symlink(t) => {
                    hasher.update(b"L");
                    hasher.update(t.as_bytes());
                }
                EntryDigest::File {
                    len,
                    modified_ns,
                    sha256,
                } => {
                    hasher.update(b"F");
                    hasher.update(len.to_le_bytes());
                    if let Some(h) = sha256 {
                        hasher.update(h);
                    } else {
                        hasher.update(modified_ns.to_le_bytes());
                    }
                }
            }
            hasher.update(b"\n");
        }
        let digest: [u8; 32] = hasher.finalize().into();
        return Some(EntryDigest::File {
            len: 0,
            modified_ns: 0,
            sha256: Some(digest),
        });
    }
    None
}

fn file_digest(path: &Path, meta: &fs::Metadata) -> EntryDigest {
    let len = meta.len();
    let modified_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as i128);
    let sha256 = (len <= MAX_HASH_BYTES)
        .then(|| {
            fs::read(path)
                .ok()
                .map(|bytes| Sha256::digest(&bytes).into())
        })
        .flatten();
    EntryDigest::File {
        len,
        modified_ns,
        sha256,
    }
}
