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

use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::Mutex;

use durio_protocol::app::{ExclusionRule, GapReason, ProtectionExclusion, ProtectionGap};

use crate::blob_store::{BlobRef, BlobStore};
use crate::redact::Redactor;
use crate::store::{BaselineEntry, BaselineObject, CoreStore};

/// 单文件上限（票 09 默认值：单文件 > 50 MB 不纳入并显示未保护）。
pub const MAX_FILE_BYTES: u64 = 50_000_000;
const CONTENT_MEDIA_TYPE: &str = "application/octet-stream";

/// 一次捕获的结果。
#[derive(Debug, Default)]
pub struct Capture {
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
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "票 62 审阅与票 63 恢复的读取入口；本票只在测试中回读"
    )
)]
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
pub fn capture(
    root: &Path,
    secrets: &Redactor,
    blobs: &BlobStore,
    after_read: &dyn Fn(&Path),
) -> io::Result<Capture> {
    let mut walk = Walk {
        secrets,
        blobs,
        after_read,
        out: Capture::default(),
    };
    walk.directory("", root)?;
    Ok(walk.out)
}

struct Walk<'a> {
    secrets: &'a Redactor,
    blobs: &'a BlobStore,
    after_read: &'a dyn Fn(&Path),
    out: Capture,
}

impl Walk<'_> {
    /// 目录内容；列出前后目录本身有变化（条目增删、改名）时记为捕获中改动。
    fn directory(&mut self, rel: &str, abs: &Path) -> io::Result<()> {
        let listed = fs::symlink_metadata(abs).and_then(|before| Ok((before, names(abs)?)));
        let (before, names) = match listed {
            Ok(listed) => listed,
            Err(e) => {
                self.unreadable(rel, &e);
                return Ok(());
            }
        };
        for name in names {
            self.child(rel, &abs.join(&name), &name)?;
        }
        if !same_version(&before, fs::symlink_metadata(abs).ok().as_ref()) {
            self.gap(rel, GapReason::ChangedDuringCapture);
        }
        Ok(())
    }

    /// 目录中的一项：名称能准确、安全地记录时再看对象本身。
    fn child(&mut self, parent: &str, abs: &Path, name: &OsString) -> io::Result<()> {
        match name.to_str() {
            None => self.gap(
                &join(parent, &name.to_string_lossy()),
                GapReason::NonUtf8Name,
            ),
            Some(name) => {
                let rel = join(parent, name);
                if self.holds_secret(rel.as_bytes()) {
                    self.gap(&rel, GapReason::SecretContent);
                } else {
                    return self.object(&rel, abs, name);
                }
            }
        }
        Ok(())
    }

    /// 按对象类型处理（不跟随链接）；排除项只记录，不进入。
    fn object(&mut self, rel: &str, abs: &Path, name: &str) -> io::Result<()> {
        let meta = match fs::symlink_metadata(abs) {
            Ok(meta) => meta,
            Err(e) => {
                self.vanished_or_unreadable(rel, &e);
                return Ok(());
            }
        };
        let file_type = meta.file_type();
        if let Some(rule) = exclusion(name, &meta) {
            let path = rel.to_owned();
            self.out.exclusions.push(ProtectionExclusion { path, rule });
        } else if file_type.is_dir() {
            self.push(rel, &meta, EntryKind::Directory);
            return self.directory(rel, abs);
        } else if file_type.is_file() {
            return self.file(rel, abs, &meta);
        } else if file_type.is_symlink() {
            self.symlink(rel, abs, &meta);
        } else {
            let file_type = special_file_type(&meta);
            self.gap(rel, GapReason::SpecialFile { file_type });
        }
        Ok(())
    }

    /// 普通文件：超限不读取；读到的必须是复核时仍在原处、未被改动的同一个版本；含秘密不保存。
    fn file(&mut self, rel: &str, abs: &Path, meta: &Metadata) -> io::Result<()> {
        if meta.len() > MAX_FILE_BYTES {
            let (bytes, limit) = (meta.len(), MAX_FILE_BYTES);
            self.gap(rel, GapReason::TooLarge { bytes, limit });
            return Ok(());
        }
        let (opened, bytes) = match read(abs) {
            Ok(read) => read,
            Err(e) => {
                self.vanished_or_unreadable(rel, &e);
                return Ok(());
            }
        };
        (self.after_read)(abs);
        let unchanged = same_version(meta, Some(&opened))
            && same_version(meta, fs::symlink_metadata(abs).ok().as_ref())
            && bytes.len() as u64 == meta.len();
        if !unchanged {
            self.gap(rel, GapReason::ChangedDuringCapture);
        } else if self.holds_secret(&bytes) {
            self.gap(rel, GapReason::SecretContent);
        } else {
            let blob = self.blobs.put(&bytes, CONTENT_MEDIA_TYPE)?;
            self.push(rel, meta, EntryKind::File(blob));
        }
        Ok(())
    }

    /// 符号链接：只记录链接本身的目标原文，不跟随、不读取目标。
    fn symlink(&mut self, rel: &str, abs: &Path, meta: &Metadata) {
        let target = match fs::read_link(abs) {
            Ok(target) => target,
            Err(e) => return self.vanished_or_unreadable(rel, &e),
        };
        if !same_version(meta, fs::symlink_metadata(abs).ok().as_ref()) {
            return self.gap(rel, GapReason::ChangedDuringCapture);
        }
        match target.to_str() {
            None => self.gap(rel, GapReason::NonUtf8Name),
            Some(target) if self.holds_secret(target.as_bytes()) => {
                self.gap(rel, GapReason::SecretContent);
            }
            Some(target) => self.push(rel, meta, EntryKind::Symlink(target.to_owned())),
        }
    }

    fn holds_secret(&self, bytes: &[u8]) -> bool {
        self.secrets.redact_bytes(bytes) != bytes
    }

    fn push(&mut self, rel: &str, meta: &Metadata, kind: EntryKind) {
        self.out.entries.push(Entry {
            path: rel.to_owned(),
            mode: meta.mode() & 0o7777,
            modified_ns: meta.mtime() * 1_000_000_000 + meta.mtime_nsec(),
            kind,
        });
    }

    fn unreadable(&mut self, rel: &str, error: &io::Error) {
        let detail = error.to_string();
        self.gap(rel, GapReason::Unreadable { detail });
    }

    /// 列出之后才消失的对象是捕获中被删除或改名，不是读取失败。
    fn vanished_or_unreadable(&mut self, rel: &str, error: &io::Error) {
        if error.kind() == io::ErrorKind::NotFound {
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
fn exclusion(name: &str, meta: &Metadata) -> Option<ExclusionRule> {
    match name {
        ".git" if !meta.file_type().is_symlink() => Some(ExclusionRule::GitMetadata),
        "node_modules" if meta.is_dir() => Some(ExclusionRule::Dependencies),
        _ => None,
    }
}

/// 目录条目名，排序后逐个处理（结果与目录列出顺序无关）。
fn names(dir: &Path) -> io::Result<Vec<OsString>> {
    let mut names = fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

/// 读出全部内容，连同读取时打开的那个文件对象的元数据（路径在读取前被换掉时，它与路径上的不同）。
fn read(abs: &Path) -> io::Result<(Metadata, Vec<u8>)> {
    let mut file = fs::File::open(abs)?;
    let opened = file.metadata()?;
    let mut bytes = Vec::with_capacity(opened.len() as usize);
    file.read_to_end(&mut bytes)?;
    Ok((opened, bytes))
}

/// 两次观察是同一个对象的同一个版本：设备、对象编号、大小、修改与状态改变时间都相同。
fn same_version(before: &Metadata, after: Option<&Metadata>) -> bool {
    after.is_some_and(|after| {
        (before.dev(), before.ino(), before.size()) == (after.dev(), after.ino(), after.size())
            && (before.mtime(), before.mtime_nsec()) == (after.mtime(), after.mtime_nsec())
            && (before.ctime(), before.ctime_nsec()) == (after.ctime(), after.ctime_nsec())
    })
}

fn special_file_type(meta: &Metadata) -> String {
    use std::os::unix::fs::FileTypeExt;
    let file_type = meta.file_type();
    let name = if file_type.is_socket() {
        "socket"
    } else if file_type.is_fifo() {
        "fifo"
    } else if file_type.is_block_device() {
        "blockDevice"
    } else if file_type.is_char_device() {
        "charDevice"
    } else {
        "unknown"
    };
    name.to_owned()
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
