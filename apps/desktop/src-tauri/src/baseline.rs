//! 写入前基线（票 09、票 19、票 53）：Run 首次受管写入前，按保护范围捕获 Workspace 已有内容，作为 Change Batch
//! 的代码检查点（文件版本集合）。文件内容原样存入 Blob 库——在宿主独占的应用数据区里，Workspace 不能包含
//! 或位于其中（票 49）；路径、类型、权限、修改时间与内容标识由调用方写入核心库。不使用影子 Git，捕获只读，
//! 不向 Workspace 写入任何东西。
//!
//! 保护范围是 Workspace 根目录下的全部内容。不读取 ignore 规则（ignore 不等于可丢弃），只按名称排除两类另行
//! 处理或可再生的目录并如实列出（[`ExclusionRule`]）。范围内任何一项不能准确保护都记为缺口：读取失败、捕获中
//! 被改动、超出单文件上限、特殊文件、名称不是 UTF-8，以及内容、路径或链接目标含宿主已知的秘密（原样保存会把
//! 秘密写进 Blob 库，脱敏后保存又不是原版本）。有缺口的基线不完整，不能据它开始写入；缺口项不保存任何内容，
//! 不以有损版本冒充原版本。

use std::ffi::CStr;
use std::io;
use std::path::Path;
use std::sync::Mutex;

use durio_protocol::app::{ExclusionRule, GapReason, ProtectionExclusion, ProtectionGap};
use rustix::fs::{FileType, Stat};
use rustix::io::Errno;

use crate::blob_store::{BlobRef, BlobStore};
use crate::redact::Redactor;
use crate::store::{BaselineEntry, BaselineObject, CoreStore};
use crate::workspace_files::{
    Directory, ObjectIdentity, RegisteredRoot, missing_parent, require_version,
};

/// 单文件上限（票 09 默认值：单文件 > 50 MB 不纳入并显示未保护）。
pub const MAX_FILE_BYTES: u64 = 50_000_000;
const CONTENT_MEDIA_TYPE: &str = "application/octet-stream";

/// 一次捕获的结果。
#[derive(Debug, Default)]
pub struct Capture {
    pub git_capture: Option<durio_protocol::git::GitCapture>,
    pub entries: Vec<Entry>,
    pub exclusions: Vec<ProtectionExclusion>,
    pub gaps: Vec<ProtectionGap>,
}

impl Capture {
    /// 范围内的每一项都已准确保护。
    pub fn complete(&self) -> bool {
        self.gaps.is_empty()
    }
}

/// 基线中的一项：相对根目录的路径（`/` 分隔）、权限位、修改时间（纳秒）与对象本身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub mode: u32,
    pub modified_ns: i64,
    pub(crate) identity: ObjectIdentity,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryKind {
    /// 普通文件：内容已原样落入 Blob 库。硬链接按独立文件记录。
    File(BlobRef),
    Directory,
    /// 符号链接本身（目标原文）；不跟随。
    Symlink(String),
}

/// 基线中某一路径的文件内容（62 审阅、63 恢复的读取入口）。只交出与登记的内容标识一致的字节：内容缺失
/// 或不符时报错，不以其他内容代替；路径不在基线中或不是文件时为 None。读 Blob 时不持核心库的锁。
pub fn file_content(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    checkpoint_id: &str,
    path: &str,
) -> Result<Option<Vec<u8>>, String> {
    let entry = CoreStore::lock(store)?
        .baseline_entry(checkpoint_id, path)
        .map_err(|e| format!("读取基线失败：{e}"))?;
    let Some(BaselineEntry {
        object: BaselineObject::File { blob_id, .. },
        ..
    }) = entry
    else {
        return Ok(None);
    };
    blobs
        .get_verified(&blob_id)
        .map(Some)
        .map_err(|e| format!("基线内容不可用（{path}，Blob {blob_id}）：{e}"))
}

/// 捕获 `root` 下的保护范围。`after_read` 在每个文件读完、复核之前调用（测试据此在这个窗口改动文件）。
/// 返回 Err 只表示 Blob 库写入失败——必要持久化失败，不是缺口；此时不应据任何结果开始写入。
pub(crate) fn capture_workspace(
    root: &RegisteredRoot,
    secrets: &Redactor,
    blobs: &BlobStore,
    after_read: &dyn Fn(&Path),
) -> io::Result<Capture> {
    let path = Path::new(&root.path);
    let opened = root.open();
    let captured = capture_from(path, opened, secrets, blobs, after_read)?;
    if root.open().is_err() {
        let mut gaps = captured.gaps;
        if !gaps.iter().any(|gap| gap.path == ".") {
            gaps.push(ProtectionGap {
                path: ".".into(),
                reason: GapReason::ChangedDuringCapture,
            });
        }
        return Ok(Capture {
            gaps,
            ..Capture::default()
        });
    }
    Ok(captured)
}

#[cfg(test)]
pub fn capture(
    root: &Path,
    secrets: &Redactor,
    blobs: &BlobStore,
    after_read: &dyn Fn(&Path),
) -> io::Result<Capture> {
    capture_from(
        root,
        Directory::open_for_test(root),
        secrets,
        blobs,
        after_read,
    )
}

fn capture_from(
    root: &Path,
    opened: io::Result<Directory>,
    secrets: &Redactor,
    blobs: &BlobStore,
    after_read: &dyn Fn(&Path),
) -> io::Result<Capture> {
    let git_capture = opened
        .as_ref()
        .ok()
        .and_then(|_| crate::git_read::capture_head(root).ok().flatten());
    let mut walk = Walk {
        root,
        secrets,
        blobs,
        after_read,
        out: Capture {
            git_capture,
            ..Capture::default()
        },
    };
    match opened.and_then(|dir| Ok((dir.stat()?, dir))) {
        Ok((before, dir)) => {
            walk.directory("", &dir)?;
            walk.check_directory("", &before, dir.stat().map(Some));
        }
        Err(error) => walk.unreadable("", &error),
    }
    Ok(walk.out)
}

struct Walk<'a> {
    root: &'a Path,
    secrets: &'a Redactor,
    blobs: &'a BlobStore,
    after_read: &'a dyn Fn(&Path),
    out: Capture,
}

impl Walk<'_> {
    fn directory(&mut self, rel: &str, dir: &Directory) -> io::Result<()> {
        match dir.entries() {
            Ok(names) => {
                for name in names {
                    self.child(rel, dir, &name)?;
                }
            }
            Err(error) => self.unreadable(rel, &error),
        }
        Ok(())
    }

    fn check_directory(&mut self, rel: &str, before: &Stat, now: io::Result<Option<Stat>>) {
        if !now.is_ok_and(|now| require_version(before, now.as_ref()).is_ok())
            && !self
                .out
                .gaps
                .iter()
                .any(|gap| gap.path == if rel.is_empty() { "." } else { rel })
        {
            self.gap(rel, GapReason::ChangedDuringCapture);
        }
    }

    /// 目录中的一项：名称能准确、安全地记录时再看对象本身。
    fn child(&mut self, parent: &str, dir: &Directory, name: &CStr) -> io::Result<()> {
        let Ok(text) = name.to_str() else {
            self.gap(
                &join(parent, &name.to_string_lossy()),
                GapReason::NonUtf8Name,
            );
            return Ok(());
        };
        let rel = join(parent, text);
        if self.holds_secret(rel.as_bytes()) {
            self.gap(&rel, GapReason::SecretContent);
            return Ok(());
        }
        self.object(&rel, dir, name, text)
    }

    /// 按对象类型处理（不跟随链接）；排除项只记录，不进入。
    fn object(&mut self, rel: &str, dir: &Directory, name: &CStr, text: &str) -> io::Result<()> {
        let meta = match dir.entry_stat(name) {
            Ok(Some(meta)) => meta,
            Ok(None) => {
                self.gap(rel, GapReason::ChangedDuringCapture);
                return Ok(());
            }
            Err(error) => {
                self.unreadable(rel, &error);
                return Ok(());
            }
        };
        let file_type = FileType::from_raw_mode(meta.st_mode);
        if let Some(rule) = exclusion(text, file_type) {
            self.out.exclusions.push(ProtectionExclusion {
                path: rel.to_owned(),
                rule,
            });
            return Ok(());
        }
        match file_type {
            FileType::Directory => self.subdirectory(rel, dir, name, &meta),
            FileType::RegularFile => self.file(rel, dir, name, &meta),
            FileType::Symlink => {
                self.symlink(rel, dir, name, &meta);
                Ok(())
            }
            special => {
                self.gap(
                    rel,
                    GapReason::SpecialFile {
                        file_type: special_file_type(special),
                    },
                );
                Ok(())
            }
        }
    }

    fn subdirectory(
        &mut self,
        rel: &str,
        parent: &Directory,
        name: &CStr,
        meta: &Stat,
    ) -> io::Result<()> {
        match parent.child(name).and_then(|dir| {
            require_version(meta, Some(&dir.stat()?))?;
            Ok(dir)
        }) {
            Ok(dir) => {
                self.push(rel, meta, EntryKind::Directory);
                self.directory(rel, &dir)?;
                self.check_directory(rel, meta, parent.entry_stat(name));
            }
            Err(error) => self.vanished_or_unreadable(rel, &error),
        }
        Ok(())
    }

    /// 普通文件：超限不读取；读到的必须是复核时仍在原处、未被改动的同一个版本；含秘密不保存。
    fn file(&mut self, rel: &str, dir: &Directory, name: &CStr, meta: &Stat) -> io::Result<()> {
        let (bytes, limit) = (meta.st_size as u64, MAX_FILE_BYTES);
        if bytes > limit {
            self.gap(rel, GapReason::TooLarge { bytes, limit });
            return Ok(());
        }
        let bytes = match dir.read_file(name, meta, limit) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.vanished_or_unreadable(rel, &error);
                return Ok(());
            }
        };
        (self.after_read)(&self.root.join(rel));
        if let Err(error) = dir
            .entry_stat(name)
            .and_then(|now| require_version(meta, now.as_ref()))
        {
            self.vanished_or_unreadable(rel, &error);
        } else if self.holds_secret(&bytes) {
            self.gap(rel, GapReason::SecretContent);
        } else {
            let blob = self.blobs.put(&bytes, CONTENT_MEDIA_TYPE)?;
            self.push(rel, meta, EntryKind::File(blob));
        }
        Ok(())
    }

    /// 符号链接：只记录链接本身的目标原文，不跟随、不读取目标。
    fn symlink(&mut self, rel: &str, dir: &Directory, name: &CStr, meta: &Stat) {
        let target = match dir.read_link(name).and_then(|target| {
            require_version(meta, dir.entry_stat(name)?.as_ref())?;
            Ok(target)
        }) {
            Ok(target) => target,
            Err(error) => return self.vanished_or_unreadable(rel, &error),
        };
        match target.to_str() {
            Err(_) => self.gap(rel, GapReason::NonUtf8Name),
            Ok(target) if self.holds_secret(target.as_bytes()) => {
                self.gap(rel, GapReason::SecretContent);
            }
            Ok(target) => self.push(rel, meta, EntryKind::Symlink(target.to_owned())),
        }
    }

    fn holds_secret(&self, bytes: &[u8]) -> bool {
        self.secrets.redact_bytes(bytes) != bytes
    }

    fn push(&mut self, rel: &str, meta: &Stat, kind: EntryKind) {
        self.out.entries.push(Entry {
            path: rel.to_owned(),
            mode: u32::from(meta.st_mode & 0o7777),
            modified_ns: meta.st_mtime * 1_000_000_000 + meta.st_mtime_nsec,
            identity: meta.into(),
            kind,
        });
    }

    fn unreadable(&mut self, rel: &str, error: &io::Error) {
        let detail = error.to_string();
        self.gap(rel, GapReason::Unreadable { detail });
    }

    /// 列出之后才消失的对象是捕获中被删除或改名，不是读取失败。
    fn vanished_or_unreadable(&mut self, rel: &str, error: &io::Error) {
        if missing_parent(error) || error.raw_os_error() == Some(Errno::STALE.raw_os_error()) {
            self.gap(rel, GapReason::ChangedDuringCapture);
        } else {
            self.unreadable(rel, error);
        }
    }

    /// 缺口的路径也经过脱敏：含秘密的名称不写进核心库。
    fn gap(&mut self, rel: &str, reason: GapReason) {
        let path = if rel.is_empty() { "." } else { rel };
        self.out.gaps.push(ProtectionGap {
            path: self.secrets.redact(path),
            reason,
        });
    }
}

/// 排除规则只看名称与类型：`.git`（目录或 worktree 的指向文件）与 `node_modules` 目录。
fn exclusion(name: &str, file_type: FileType) -> Option<ExclusionRule> {
    match name {
        ".git" if file_type != FileType::Symlink => Some(ExclusionRule::GitMetadata),
        "node_modules" if file_type == FileType::Directory => Some(ExclusionRule::Dependencies),
        _ => None,
    }
}

fn special_file_type(file_type: FileType) -> String {
    match file_type {
        FileType::Socket => "socket",
        FileType::Fifo => "fifo",
        FileType::BlockDevice => "blockDevice",
        FileType::CharacterDevice => "charDevice",
        _ => "unknown",
    }
    .to_owned()
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

#[cfg(test)]
mod tests;
