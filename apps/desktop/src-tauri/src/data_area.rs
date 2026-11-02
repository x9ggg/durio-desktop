//! 应用数据区（票 19 Q1、票 21 启动序列 ①）：宿主先取得独占权，才能打开核心库或操作控制 socket。

use std::fs::File;
use std::path::{Path, PathBuf};

const LOCK_FILE: &str = "durio.lock";

/// 持有期间本进程独占应用数据区；进程退出（含崩溃）时由系统释放。
pub struct AppDataArea {
    root: PathBuf,
    _lock: File,
}

impl AppDataArea {
    pub fn acquire(root: &Path) -> Result<Self, String> {
        let fail = |e: std::io::Error| format!("无法使用应用数据区 {}：{e}", root.display());
        std::fs::create_dir_all(root).map_err(fail)?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(root.join(LOCK_FILE))
            .map_err(fail)?;
        match lock.try_lock() {
            Ok(()) => Ok(Self {
                root: root.to_path_buf(),
                _lock: lock,
            }),
            Err(std::fs::TryLockError::WouldBlock) => Err(format!(
                "另一个 durio 实例正在使用应用数据区 {}",
                root.display()
            )),
            Err(std::fs::TryLockError::Error(e)) => Err(fail(e)),
        }
    }

    pub fn core_db(&self) -> PathBuf {
        self.root.join("core.db")
    }

    pub fn run_dir(&self) -> PathBuf {
        self.root.join("run")
    }

    pub fn blob_dir(&self) -> PathBuf {
        self.root.join("blobs")
    }

    /// Gateway 进程的 HOME（Provider 私有区，票 19）：不让 Provider 读写用户真实 home 下的配置。
    pub fn gateway_home(&self) -> PathBuf {
        self.root.join("providers").join("gateway-home")
    }

    pub fn gateway_log(&self) -> PathBuf {
        self.root.join("logs").join("gateway.log")
    }

    /// 各 Run 执行监督器 stdio 的日志（票 21：按进程分文件）。
    pub fn supervisor_log(&self) -> PathBuf {
        self.root.join("logs").join("supervisor.log")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_holder_in_the_same_process_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let _first = AppDataArea::acquire(dir.path()).unwrap();

        let second = AppDataArea::acquire(dir.path());

        assert!(second.is_err_and(|e| e.contains("另一个 durio 实例")));
    }

    #[test]
    fn the_area_is_available_again_once_the_holding_process_exits() {
        use std::io::{BufRead, BufReader};
        let dir = tempfile::tempdir().unwrap();
        AppDataArea::acquire(dir.path()).unwrap(); // 建立锁文件后立即释放
        let mut holder = std::process::Command::new("/usr/bin/python3")
            .args(["-c", "import fcntl,sys; f=open(sys.argv[1],'a'); fcntl.flock(f, fcntl.LOCK_EX|fcntl.LOCK_NB); print('locked', flush=True); sys.stdin.read()"])
            .arg(dir.path().join(LOCK_FILE))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = String::new();
        BufReader::new(holder.stdout.take().unwrap())
            .read_line(&mut ready)
            .unwrap();
        assert_eq!(ready.trim(), "locked");

        let while_held = AppDataArea::acquire(dir.path());
        drop(holder.stdin.take()); // 让持有进程正常退出
        holder.wait().unwrap();

        assert!(while_held.is_err());
        assert!(
            AppDataArea::acquire(dir.path()).is_ok(),
            "released after the holder exited"
        );
    }

    #[test]
    fn a_holder_in_another_process_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let _held = AppDataArea::acquire(dir.path()).unwrap();

        // 另一个进程对同一锁文件取排他锁，必须立即失败。
        let lock = dir.path().join(LOCK_FILE);
        let probe = std::process::Command::new("/usr/bin/python3")
            .args(["-c", "import fcntl,sys; f=open(sys.argv[1],'a'); fcntl.flock(f, fcntl.LOCK_EX|fcntl.LOCK_NB)"])
            .arg(&lock)
            .output()
            .unwrap();
        assert!(
            !probe.status.success(),
            "another process must not get the lock"
        );
    }
}
