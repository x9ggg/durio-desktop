//! 内容寻址 Blob 库（票 19 Q3–Q7、Q15，ADR 0001）：原始请求／响应等大对象按 SHA-256 存一份，
//! 临时文件＋fsync＋rename 原子落盘。核心库只能引用已落盘的 Blob：[`BlobRef`] 只能由 [`BlobStore::put`] 产生。

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::data_area::AppDataArea;
use crate::storage_gate::StorageFullGate;
use durio_protocol::app::StorageVolumeRole;

/// 已原子落盘的 Blob。没有公开构造函数：持有它即证明内容已在 Blob 库里。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRef {
    id: String,
    byte_len: usize,
    media_type: &'static str,
}

impl BlobRef {
    /// SHA-256 十六进制。
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn byte_len(&self) -> usize {
        self.byte_len
    }
    pub fn media_type(&self) -> &'static str {
        self.media_type
    }
}

/// 一次回收的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collect {
    /// 仍被核心库引用，保留。
    Referenced,
    /// 还在宽限期内（可能是尚未提交引用的在途写入），保留。
    Fresh,
    /// 已删除。
    Removed,
    /// 有导出正在进行，这一轮不回收（评审修复 P-11：导出读的是开始时的快照，附件要等它读完）。
    Exporting,
}

/// 一次导出在途的凭据：存在期间回收不删除任何 Blob（评审修复 P-11）。
pub struct ExportHold<'a> {
    store: &'a BlobStore,
}

impl Drop for ExportHold<'_> {
    fn drop(&mut self) {
        *crate::shared::unpoisoned(&self.store.exports) -= 1;
    }
}

pub struct BlobStore {
    dir: PathBuf,
    /// 写入与回收互斥：落盘或续期一份 Blob 与回收对它的最终核对、删除不会交错。
    gate: std::sync::Mutex<()>,
    /// 在途导出的个数（评审修复 P-11）；在写入闸内读，大于 0 时回收不删除。
    exports: std::sync::Mutex<u32>,
    _area: Arc<AppDataArea>,
    storage_full: Option<Arc<StorageFullGate>>,
    /// 测试接缝：内容含该片段的写入失败。
    #[cfg(test)]
    fail_containing: std::sync::Mutex<Option<Vec<u8>>>,
    /// 测试接缝：内容含该片段（或任意内容，None 表示全部）的写入返回真实 ENOSPC。
    #[cfg(test)]
    enospc_containing: std::sync::Mutex<Option<Option<Vec<u8>>>>,
    /// 测试接缝：读取故障。
    #[cfg(test)]
    get_fault: std::sync::Mutex<Option<GetFault>>,
}

/// 测试用的读取故障。
#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub enum GetFault {
    /// 读取失败。
    Fail,
    /// 读出的内容与其标识不符（末字节被改动）。
    Corrupt,
}

impl BlobStore {
    pub fn new(area: Arc<AppDataArea>) -> Self {
        Self::build(area, None)
    }

    pub(crate) fn with_storage_full(
        area: Arc<AppDataArea>,
        storage_full: Arc<StorageFullGate>,
    ) -> Self {
        Self::build(area, Some(storage_full))
    }

    fn build(area: Arc<AppDataArea>, storage_full: Option<Arc<StorageFullGate>>) -> Self {
        Self {
            dir: area.blob_dir(),
            gate: Default::default(),
            exports: Default::default(),
            _area: area,
            storage_full,
            #[cfg(test)]
            fail_containing: Default::default(),
            #[cfg(test)]
            enospc_containing: Default::default(),
            #[cfg(test)]
            get_fault: Default::default(),
        }
    }

    fn observe_write_error(&self, err: &std::io::Error, context: &str) {
        if let Some(gate) = &self.storage_full {
            gate.observe_io_error(err, &self.dir, StorageVolumeRole::AppData, context);
        }
    }

    /// 导出开始取快照之前取得，读完附件之后释放。
    pub fn export_hold(&self) -> ExportHold<'_> {
        let _gate = crate::shared::unpoisoned(&self.gate);
        *crate::shared::unpoisoned(&self.exports) += 1;
        ExportHold { store: self }
    }

    /// 测试用的故障注入接缝：此后内容含 `fragment` 的写入失败（只让某一类记录保存失败）。
    #[cfg(test)]
    pub fn fail_puts_containing_for_test(&self, fragment: &str) {
        *self.fail_containing.lock().unwrap() = Some(fragment.as_bytes().to_vec());
    }

    /// 测试用的 ENOSPC 故障注入接缝：`Some(fragment)` 仅对含该片段的写入返回 `ENOSPC`；`None` 全部返回 `ENOSPC`。
    #[cfg(test)]
    pub fn fail_puts_with_enospc_for_test(&self, fragment: Option<&str>) {
        *self.enospc_containing.lock().unwrap() = Some(fragment.map(|s| s.as_bytes().to_vec()));
    }

    /// 清除 ENOSPC 测试注入。
    #[cfg(test)]
    pub fn clear_enospc_for_test(&self) {
        *self.enospc_containing.lock().unwrap() = None;
    }

    /// 写入内容并返回其引用；同内容已存在时不重写。
    pub fn put(&self, bytes: &[u8], media_type: &'static str) -> std::io::Result<BlobRef> {
        let res = self.put_inner(bytes, media_type);
        if let Err(ref err) = res {
            self.observe_write_error(err, "Blob 写入失败");
        }
        res
    }

    fn put_inner(&self, bytes: &[u8], media_type: &'static str) -> std::io::Result<BlobRef> {
        #[cfg(test)]
        if let Some(target) = &*self.enospc_containing.lock().unwrap() {
            let matched = match target {
                None => true,
                Some(fragment) => bytes
                    .windows(fragment.len())
                    .any(|w| w == fragment.as_slice()),
            };
            if matched {
                return Err(std::io::Error::from_raw_os_error(libc::ENOSPC));
            }
        }
        #[cfg(test)]
        if let Some(fragment) = &*self.fail_containing.lock().unwrap()
            && bytes
                .windows(fragment.len())
                .any(|w| w == fragment.as_slice())
        {
            return Err(std::io::Error::other("injected blob write failure"));
        }
        let id = hex(&Sha256::digest(bytes));
        let blob = BlobRef {
            id,
            byte_len: bytes.len(),
            media_type,
        };
        let path = self.path(&blob.id);
        // 已有同内容时续期修改时间：回收按它计宽限期，这份内容的引用可能正要提交。
        if Self::renew(&path, &crate::shared::unpoisoned(&self.gate))? {
            return Ok(blob);
        }
        let parent = path.parent().expect("Blob 路径有上级目录");
        std::fs::create_dir_all(parent)?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        let _gate = crate::shared::unpoisoned(&self.gate);
        tmp.persist(&path).map_err(|e| e.error)?;
        Ok(blob)
    }

    /// 写入并原子覆盖目标 Blob 文件（供完整备份恢复补齐缺失或修复磁盘已损坏的 Blob 使用，票 151）。
    /// 不沿用已有坏文件，经临时文件＋`sync_all`＋持写入闸原子 `rename` 替换，并落盘父目录。
    pub fn put_replacing(
        &self,
        bytes: &[u8],
        media_type: &'static str,
    ) -> std::io::Result<BlobRef> {
        let res = self.put_replacing_inner(bytes, media_type);
        if let Err(ref err) = res {
            self.observe_write_error(err, "Blob 替换写入失败");
        }
        res
    }

    fn put_replacing_inner(
        &self,
        bytes: &[u8],
        media_type: &'static str,
    ) -> std::io::Result<BlobRef> {
        let id = hex(&Sha256::digest(bytes));
        let blob = BlobRef {
            id,
            byte_len: bytes.len(),
            media_type,
        };
        let path = self.path(&blob.id);
        let parent = path.parent().expect("Blob 路径有上级目录");
        std::fs::create_dir_all(parent)?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        let _gate = crate::shared::unpoisoned(&self.gate);
        tmp.persist(&path).map_err(|e| e.error)?;
        std::fs::File::open(parent)?.sync_all()?;
        Ok(blob)
    }

    /// 持写入闸时把已有文件的修改时间设为此刻；文件不存在时为 false。
    fn renew(
        path: &std::path::Path,
        _gate: &std::sync::MutexGuard<'_, ()>,
    ) -> std::io::Result<bool> {
        match std::fs::File::open(path) {
            Ok(file) => file
                .set_modified(std::time::SystemTime::now())
                .map(|()| true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Blob 目录里以 `prefix`（两位十六进制）开头的 Blob 标识；目录不存在时为空。
    pub fn ids_with_prefix(&self, prefix: &str) -> std::io::Result<Vec<String>> {
        let entries = match std::fs::read_dir(self.dir.join(prefix)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let name = entry?.file_name();
            if let Some(name) = name.to_str().filter(|n| is_id(n) && n.starts_with(prefix)) {
                ids.push(name.to_owned());
            }
        }
        Ok(ids)
    }

    /// 回收一份 Blob：持写入闸核对文件修改时间早于 `cutoff_ms`（文件不存在也算），再由 `release` 按此刻的
    /// 核心库引用决定并删除登记，最后删除文件。任一核对不成立就保留。
    pub fn collect(
        &self,
        id: &str,
        cutoff_ms: i64,
        release: impl FnOnce() -> Result<Collect, String>,
    ) -> Result<Collect, String> {
        if !is_id(id) {
            return Err(format!("不是 Blob 标识：{id}"));
        }
        let path = self.path(id);
        let _gate = crate::shared::unpoisoned(&self.gate);
        if *crate::shared::unpoisoned(&self.exports) > 0 {
            return Ok(Collect::Exporting);
        }
        let modified =
            modified_ms(&path).map_err(|e| format!("无法读取 Blob {id} 的修改时间：{e}"))?;
        if modified.is_some_and(|at| at >= cutoff_ms) {
            return Ok(Collect::Fresh);
        }
        let verdict = release()?;
        if verdict == Collect::Removed {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("登记已删除，文件删除失败（Blob {id}）：{e}")),
            }
        }
        Ok(verdict)
    }

    /// 测试用的故障注入接缝：此后的读取按 `fault` 出错（None 恢复正常）。
    #[cfg(test)]
    pub fn set_get_fault_for_test(&self, fault: Option<GetFault>) {
        *self.get_fault.lock().unwrap() = fault;
    }

    pub fn get(&self, id: &str) -> std::io::Result<Vec<u8>> {
        #[cfg(test)]
        match *self.get_fault.lock().unwrap() {
            Some(GetFault::Fail) => {
                return Err(std::io::Error::other("injected blob read failure"));
            }
            Some(GetFault::Corrupt) => {
                let mut bytes = self.read(id)?;
                if let Some(last) = bytes.last_mut() {
                    *last ^= 1;
                }
                return Ok(bytes);
            }
            None => {}
        }
        self.read(id)
    }

    /// 读出内容并核对它与标识（SHA-256）一致；不一致时报 `InvalidData`，不交出字节。
    pub fn get_verified(&self, id: &str) -> std::io::Result<Vec<u8>> {
        let bytes = self.get(id)?;
        if hex(&Sha256::digest(&bytes)) != id {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "内容损坏：内容与标识不符",
            ));
        }
        Ok(bytes)
    }

    fn read(&self, id: &str) -> std::io::Result<Vec<u8>> {
        if !is_id(id) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "不是 Blob 标识",
            ));
        }
        std::fs::read(self.path(id))
    }

    /// 测试用：某个 Blob 的文件位置。
    #[cfg(test)]
    pub fn path_for_test(&self, id: &str) -> PathBuf {
        self.path(id)
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(&id[..2]).join(id)
    }
}

/// 文件的修改时间（UTC 毫秒）；文件不存在为 None。
fn modified_ms(path: &std::path::Path) -> std::io::Result<Option<i64>> {
    match std::fs::metadata(path).and_then(|m| m.modified()) {
        Ok(at) => Ok(Some(
            at.duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX)),
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn is_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, BlobStore) {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        (data, BlobStore::new(area))
    }

    #[test]
    fn identical_content_is_stored_once_under_its_sha256() {
        let (data, blobs) = store();

        let first = blobs.put(b"payload", "application/json").unwrap();
        let again = blobs.put(b"payload", "application/json").unwrap();

        assert_eq!(first, again);
        assert_eq!(
            first.id(),
            "239f59ed55e737c77147cf55ad0c1b030b6d7ee748a7426952f9b852d5a935e5"
        );
        assert_eq!(blobs.get(first.id()).unwrap(), b"payload");
        let files: Vec<_> = walk(&data.path().join("blobs"));
        assert_eq!(files.len(), 1, "{files:?}");
    }

    #[test]
    fn a_failed_write_leaves_no_blob_and_reports_the_error() {
        let (data, blobs) = store();
        let dir = data.path().join("blobs");
        std::fs::create_dir_all(&dir).unwrap();
        set_mode(&dir, 0o500);

        let result = blobs.put(b"payload", "application/json");
        set_mode(&dir, 0o700);

        assert!(result.is_err());
        assert!(walk(&dir).is_empty());
    }

    /// 票 126：文件不存在读作缺失（NotFound，视图显示「内容缺失」）；内容与标识不符读作「内容损坏」，不交出字节。
    #[test]
    fn a_missing_blob_reads_as_missing_and_a_changed_one_as_damaged() {
        let (_data, blobs) = store();
        let kept = blobs.put(b"payload", "application/json").unwrap();
        let gone = blobs.put(b"removed", "application/json").unwrap();
        std::fs::remove_file(blobs.path_for_test(gone.id())).unwrap();
        std::fs::write(blobs.path_for_test(kept.id()), b"tampered").unwrap();

        let missing = blobs.get_verified(gone.id()).unwrap_err();
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        let damaged = blobs.get_verified(kept.id()).unwrap_err();
        assert_eq!(damaged.kind(), std::io::ErrorKind::InvalidData);
        assert!(damaged.to_string().contains("内容损坏"), "{damaged}");
    }

    #[test]
    fn only_blob_identifiers_are_read() {
        let (_data, blobs) = store();
        assert!(blobs.get("../../core.db").is_err());
    }

    fn set_mode(path: &std::path::Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk(&path));
            } else {
                out.push(path);
            }
        }
        out
    }
}
