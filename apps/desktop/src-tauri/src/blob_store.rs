//! 内容寻址 Blob 库（票 19 Q3–Q7、Q15，ADR 0001）：原始请求／响应等大对象按 SHA-256 存一份，
//! 临时文件＋fsync＋rename 原子落盘。核心库只能引用已落盘的 Blob：[`BlobRef`] 只能由 [`BlobStore::put`] 产生。

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::data_area::AppDataArea;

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

pub struct BlobStore {
    dir: PathBuf,
    _area: Arc<AppDataArea>,
    /// 测试接缝：内容含该片段的写入失败。
    #[cfg(test)]
    fail_containing: std::sync::Mutex<Option<Vec<u8>>>,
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
        Self {
            dir: area.blob_dir(),
            _area: area,
            #[cfg(test)]
            fail_containing: Default::default(),
            #[cfg(test)]
            get_fault: Default::default(),
        }
    }

    /// 测试用的故障注入接缝：此后内容含 `fragment` 的写入失败（只让某一类记录保存失败）。
    #[cfg(test)]
    pub fn fail_puts_containing_for_test(&self, fragment: &str) {
        *self.fail_containing.lock().unwrap() = Some(fragment.as_bytes().to_vec());
    }

    /// 写入内容并返回其引用；同内容已存在时不重写。
    pub fn put(&self, bytes: &[u8], media_type: &'static str) -> std::io::Result<BlobRef> {
        #[cfg(test)]
        if let Some(fragment) = &*self.fail_containing.lock().unwrap()
            && bytes
                .windows(fragment.len())
                .any(|w| w == fragment.as_slice())
        {
            return Err(std::io::Error::other("injected blob write failure"));
        }
        let id = hex(&Sha256::digest(bytes));
        let path = self.path(&id);
        if !path.exists() {
            let parent = path.parent().expect("Blob 路径有上级目录");
            std::fs::create_dir_all(parent)?;
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            tmp.write_all(bytes)?;
            tmp.as_file().sync_all()?;
            tmp.persist(&path).map_err(|e| e.error)?;
        }
        Ok(BlobRef {
            id,
            byte_len: bytes.len(),
            media_type,
        })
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "票 62 审阅与票 63 恢复的读取入口；本票只在测试中回读"
        )
    )]
    pub fn get_verified(&self, id: &str) -> std::io::Result<Vec<u8>> {
        let bytes = self.get(id)?;
        if hex(&Sha256::digest(&bytes)) != id {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "内容与标识不符",
            ));
        }
        Ok(bytes)
    }

    fn read(&self, id: &str) -> std::io::Result<Vec<u8>> {
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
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
