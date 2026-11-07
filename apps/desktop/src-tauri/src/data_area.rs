//! 应用数据区（票 19 Q1、票 21 启动序列 ①）：宿主先取得独占权，才能打开核心库或操作控制 socket。
//!
//! 退出标记（票 21）：持有期间写着持有者的进程号，正常退出才清空。下一个持有者取得独占权时若读到
//! 普通进程号说明上一个持有者没有正常退出。prepared-quit 只有与同一次已提交的核心库记录吻合，才证明正常退出。
//!
//! 标记与锁分成两个文件：锁文件只用于加锁，从不改写或替换，各实例始终锁同一个文件；标记每次整体
//! 替换（写临时文件、落盘后改名），更新途中被强杀或写入失败时，原有内容保持不变。

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use durio_protocol::app::PreviousExit;

const LOCK_FILE: &str = "durio.lock";
const EXIT_MARKER: &str = "exit.marker";
const CORE_DATABASE: &str = "core.db";
const PREPARED_QUIT: &str = "prepared-quit:";
#[cfg(test)]
type MarkerObserver = Box<dyn FnOnce() + Send>;

/// 持有期间本进程独占应用数据区；进程退出（含崩溃）时由系统释放。
pub struct AppDataArea {
    root: PathBuf,
    _lock: File,
    previous_exit: PreviousExit,
    #[cfg(test)]
    after_final_marker: std::sync::Mutex<Option<MarkerObserver>>,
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
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "另一个 durio 实例正在使用应用数据区 {}",
                    root.display()
                ));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(fail(e)),
        }
        let previous_exit = read_previous_exit(root).map_err(fail)?;
        let area = Self {
            root: root.to_path_buf(),
            _lock: lock,
            previous_exit,
            #[cfg(test)]
            after_final_marker: std::sync::Mutex::new(None),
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

    /// 不需要与草稿事务协调的正常退出。
    pub fn exit_cleanly(&self) -> Result<(), String> {
        self.replace_final_marker("")
    }

    /// 先持久化一个非空标记；只有对应的 SQLite 事务已提交时，它才是正常退出。
    pub fn prepare_quit_exit(&self, id: &str) -> Result<(), String> {
        self.replace_final_marker(&format!("{PREPARED_QUIT}{}:{id}", std::process::id()))
    }

    /// 事务已证明正常退出时，可将已核实的标记缩为空。改写失败仍可凭原标记与提交证明核实。
    pub fn compact_proven_exit(&self) {
        if let Err(problem) = self.replace_marker("") {
            eprintln!("[durio] 已提交退出，保留可核实的原退出标记：{problem}");
        }
    }

    fn replace_final_marker(&self, marker: &str) -> Result<(), String> {
        self.replace_marker(marker)?;
        #[cfg(test)]
        if let Some(observe) = crate::shared::unpoisoned(&self.after_final_marker).take() {
            observe();
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn after_final_marker_for_test(&self, observe: impl FnOnce() + Send + 'static) {
        *crate::shared::unpoisoned(&self.after_final_marker) = Some(Box::new(observe));
    }

    fn replace_marker(&self, marker: &str) -> Result<(), String> {
        self.write_marker(marker).map_err(|error| {
            format!(
                "无法更新退出标记 {}：{error}",
                self.root.join(EXIT_MARKER).display()
            )
        })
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
                self.root.join(EXIT_MARKER).display()
            );
        }
    }

    /// 只有持锁的本实例写标记，临时文件名因此固定；失败或被打断时留下的临时文件不会被读作标记。
    fn write_marker(&self, marker: &str) -> std::io::Result<()> {
        let path = self.root.join(EXIT_MARKER);
        let partial = path.with_extension("marker.partial");
        let mut file = File::create(&partial)?;
        file.write_all(marker.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&partial, &path)?;
        File::open(&self.root)?.sync_all()
    }

    pub fn core_db(&self) -> PathBuf {
        self.root.join(CORE_DATABASE)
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

/// 只在已持有独占锁时读取。准备写退出与确实提交之间的任何中断都仍按异常恢复。
fn read_previous_exit(root: &Path) -> std::io::Result<PreviousExit> {
    let marker = match std::fs::read_to_string(root.join(EXIT_MARKER)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(PreviousExit::Clean),
        read => read?,
    };
    let marker = marker.trim();
    Ok(
        if marker.is_empty() || verified_prepared_exit(root, marker) {
            PreviousExit::Clean
        } else {
            PreviousExit::Abnormal {
                marker: marker.to_owned(),
            }
        },
    )
}

fn verified_prepared_exit(root: &Path, marker: &str) -> bool {
    let Some((pid, id)) = marker
        .strip_prefix(PREPARED_QUIT)
        .and_then(|body| body.split_once(':'))
    else {
        return false;
    };
    pid.parse::<u32>().is_ok()
        && uuid::Uuid::parse_str(id).is_ok()
        && crate::store::CoreStore::proves_orderly_quit(&root.join(CORE_DATABASE), id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prepared_marker_cannot_turn_an_unreadable_database_into_a_clean_exit() {
        let dir = tempfile::tempdir().unwrap();
        let marker = format!("{PREPARED_QUIT}4242:{}", uuid::Uuid::now_v7());
        std::fs::write(dir.path().join(EXIT_MARKER), &marker).unwrap();
        std::fs::create_dir(dir.path().join(CORE_DATABASE)).unwrap();
        let area = AppDataArea::acquire(dir.path()).unwrap();
        assert_eq!(area.previous_exit(), &PreviousExit::Abnormal { marker });
        area.exit_blocked();
        let old_marker = std::fs::read_to_string(dir.path().join(EXIT_MARKER)).unwrap();
        assert!(
            old_marker.starts_with(PREPARED_QUIT),
            "a blocked startup preserves actual prior exit evidence"
        );
    }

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

    const ABANDONING_DATA: &str = "DURIO_TEST_ABANDONING_DATA";

    /// 子进程：取得数据区后不经正常退出就结束，留下自己的进程号作为异常退出依据。
    #[test]
    #[ignore = "由本模块测试以子进程运行"]
    fn abandoning_holder_child_process() {
        let dir = std::env::var(ABANDONING_DATA).expect("only run as a child");
        std::mem::forget(AppDataArea::acquire(Path::new(&dir)).unwrap());
    }

    /// 另一个进程取得数据区后没有正常退出；返回它的进程号。
    fn crashed_holder(dir: &Path) -> String {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "data_area::tests::abandoning_holder_child_process",
                "--ignored",
            ])
            .env(ABANDONING_DATA, dir)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id().to_string();
        assert!(child.wait_with_output().unwrap().status.success());
        pid
    }

    #[test]
    fn a_clean_exit_is_not_reported_as_abnormal() {
        let dir = tempfile::tempdir().unwrap();
        let crashed = crashed_holder(dir.path());

        let holder = AppDataArea::reacquire(dir.path()).unwrap();
        assert_eq!(
            holder.previous_exit(),
            &PreviousExit::Abnormal { marker: crashed }
        );
        holder.exit_cleanly().unwrap();
        drop(holder);

        assert_eq!(
            AppDataArea::reacquire(dir.path()).unwrap().previous_exit(),
            &PreviousExit::Clean
        );
    }

    #[test]
    fn a_blocked_start_hands_the_original_abnormal_exit_to_the_next_start() {
        let crashed = tempfile::tempdir().unwrap();
        let crashed_pid = crashed_holder(crashed.path());
        let clean = tempfile::tempdir().unwrap();

        for dir in [crashed.path(), clean.path()] {
            let blocked = AppDataArea::reacquire(dir).unwrap();
            blocked.exit_blocked();
        }

        assert_eq!(
            AppDataArea::reacquire(crashed.path())
                .unwrap()
                .previous_exit(),
            &PreviousExit::Abnormal {
                marker: crashed_pid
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
