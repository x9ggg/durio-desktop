//! 应用数据区（票 19 Q1、票 21 启动序列 ①）：宿主先取得独占权，才能打开核心库或操作控制 socket。
//!
//! 锁文件同时是退出标记（票 21）：持有期间写着持有者的进程号，正常退出才清空。下一个持有者取得
//! 独占权时若读到内容，说明上一个持有者没有正常退出（锁已释放，所以那个进程已不在）。

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use durio_protocol::app::PreviousExit;

const LOCK_FILE: &str = "durio.lock";

/// 持有期间本进程独占应用数据区；进程退出（含崩溃）时由系统释放。
pub struct AppDataArea {
    root: PathBuf,
    lock: File,
    previous_exit: PreviousExit,
}

impl AppDataArea {
    pub fn acquire(root: &Path) -> Result<Self, String> {
        let fail = |e: std::io::Error| format!("无法使用应用数据区 {}：{e}", root.display());
        std::fs::create_dir_all(root).map_err(fail)?;
        let mut lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join(LOCK_FILE))
            .map_err(fail)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "另一个 durio 实例正在使用应用数据区 {}",
                    root.display()
                ));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(fail(e)),
        }
        let mut marker = String::new();
        lock.read_to_string(&mut marker).map_err(fail)?;
        let marker = marker.trim();
        let previous_exit = if marker.is_empty() {
            PreviousExit::Clean
        } else {
            PreviousExit::Abnormal {
                marker: marker.to_owned(),
            }
        };
        let area = Self {
            root: root.to_path_buf(),
            lock,
            previous_exit,
        };
        area.write_marker(&std::process::id().to_string())
            .map_err(fail)?;
        Ok(area)
    }

    /// 测试里模拟「上一个持有者刚退出、下一个启动」：释放后立刻重新取得独占权。并发运行的其他测试
    /// fork 子进程时，子进程在 exec 前会短暂持有本进程全部 fd 的副本，其中可能有刚释放的锁文件，
    /// flock 要等这些副本都关闭才真正释放。所以在 2 秒内重试，到期仍失败就返回最后的错误。
    #[cfg(test)]
    pub fn reacquire(root: &Path) -> Result<Self, String> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            match Self::acquire(root) {
                Err(_) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                result => return result,
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 上一个持有者是否正常退出（取得独占权时读出）。
    pub fn previous_exit(&self) -> &PreviousExit {
        &self.previous_exit
    }

    /// 启动完成后的正常退出：清除退出标记。
    pub fn exit_cleanly(&self) {
        self.leave_marker("");
    }

    /// 启动被阻止后的退出：退出标记恢复为本实例取得独占权前的原样，原先的异常退出依据交给下次启动。
    pub fn exit_blocked(&self) {
        match &self.previous_exit {
            PreviousExit::Clean => self.leave_marker(""),
            PreviousExit::Abnormal { marker } => self.leave_marker(marker),
        }
    }

    /// 退出时写不了标记只能报告：下次启动会把本次当作异常退出，多做一次完整性核对。
    fn leave_marker(&self, marker: &str) {
        if let Err(e) = self.write_marker(marker) {
            eprintln!(
                "[durio] 无法更新退出标记 {}：{e}",
                self.root.join(LOCK_FILE).display()
            );
        }
    }

    fn write_marker(&self, marker: &str) -> std::io::Result<()> {
        let mut lock = &self.lock;
        lock.set_len(0)?;
        if let Ok(gate) = std::env::var("DURIO_SPEC_MARKER_GATE") { std::fs::write(gate, b"after truncate")?; loop { std::thread::park(); } }
        lock.rewind()?;
        lock.write_all(marker.as_bytes())?;
        lock.sync_all()
    }

    pub fn core_db(&self) -> PathBuf {
        self.root.join("core.db")
    }

    pub fn run_dir(&self) -> PathBuf {
        self.root.join("run")
    }

    /// 迁移前快照（票 19 Q11）。
    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    /// 宿主日志（票 21：JSON Lines，按进程分文件）。
    pub fn host_log(&self) -> PathBuf {
        self.root.join("logs").join("host.log")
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
    fn a_holder_that_left_without_a_clean_exit_is_reported_by_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            AppDataArea::acquire(dir.path()).unwrap().previous_exit(),
            &PreviousExit::Clean,
            "a new data area has no previous holder"
        );

        let next = AppDataArea::reacquire(dir.path()).unwrap();

        assert_eq!(
            next.previous_exit(),
            &PreviousExit::Abnormal {
                marker: std::process::id().to_string()
            }
        );
    }

    #[test]
    fn a_clean_exit_is_not_reported_as_abnormal() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(LOCK_FILE), "4242\n").unwrap(); // 更早的持有者被强杀

        let holder = AppDataArea::acquire(dir.path()).unwrap();
        holder.exit_cleanly();
        drop(holder);

        assert_eq!(
            AppDataArea::reacquire(dir.path()).unwrap().previous_exit(),
            &PreviousExit::Clean
        );
    }

    #[test]
    fn a_blocked_start_hands_the_original_abnormal_exit_to_the_next_start() {
        let crashed = tempfile::tempdir().unwrap();
        std::fs::write(crashed.path().join(LOCK_FILE), "4242\n").unwrap();
        let clean = tempfile::tempdir().unwrap();

        for dir in [crashed.path(), clean.path()] {
            let blocked = AppDataArea::acquire(dir).unwrap();
            blocked.exit_blocked();
        }

        assert_eq!(
            AppDataArea::reacquire(crashed.path())
                .unwrap()
                .previous_exit(),
            &PreviousExit::Abnormal {
                marker: "4242".into()
            },
            "the first evidence is kept, not replaced by the blocked start"
        );
        assert_eq!(
            AppDataArea::reacquire(clean.path())
                .unwrap()
                .previous_exit(),
            &PreviousExit::Clean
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
