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

use crate::diagnostics::Logs;
use durio_platform::Platform;
use durio_protocol::app::PreviousExit;

const LOCK_FILE: &str = "durio.lock";
const EXIT_MARKER: &str = "exit.marker";
const CORE_DATABASE: &str = "core.db";
const PREPARED_QUIT: &str = "prepared-quit:";
const CORRUPT_EXIT: &str = "corrupt:";
const PROVIDERS_DIR: &str = "providers.noindex";
const LEGACY_PROVIDERS_DIR: &str = "providers";
const GATEWAY_HOME_DIR: &str = "gateway-home";
const INDEX_DIR: &str = "index.noindex";
const COPIES_DIR: &str = "copies";
pub(crate) const JOBS_DIR: &str = "jobs";

/// 清理升级前遗留的旧 `providers/gateway-home` 目录的结果（票 145）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyProviderCleanup {
    NotPresent,
    Removed,
}

/// 清理单个 Workspace 应用内派生目录（`providers.noindex/*/<ws-id>/`、`index.noindex/<ws-id>/`、`copies/<ws-id>/`）的结果（票 149）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DerivedDirCleanup {
    pub removed: Vec<String>,
    pub warnings: Vec<String>,
}
#[cfg(test)]
type MarkerObserver = Box<dyn FnOnce() + Send>;

/// 持有期间本进程独占应用数据区；进程退出（含崩溃）时由系统释放。
pub struct AppDataArea {
    root: PathBuf,
    _lock: File,
    previous_exit: PreviousExit,
    logs: Logs,
    #[cfg(test)]
    after_final_marker: std::sync::Mutex<Option<MarkerObserver>>,
}

impl AppDataArea {
    #[cfg(test)]
    pub fn acquire(root: &Path) -> Result<Self, String> {
        Self::try_acquire(root)?
            .ok_or_else(|| format!("另一个 durio 实例正在使用应用数据区 {}", root.display()))
    }

    pub fn try_acquire(root: &Path) -> Result<Option<Self>, String> {
        let fail = |e: std::io::Error| format!("无法使用应用数据区 {}：{e}", root.display());
        std::fs::create_dir_all(root).map_err(fail)?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(root.join(LOCK_FILE))
            .map_err(fail)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Ok(None),
            Err(std::fs::TryLockError::Error(e)) => return Err(fail(e)),
        }
        let previous_exit = read_previous_exit(root).map_err(fail)?;
        let area = Self {
            root: root.to_path_buf(),
            _lock: lock,
            previous_exit,
            logs: Logs::new(root),
            #[cfg(test)]
            after_final_marker: std::sync::Mutex::new(None),
        };
        area.write_marker(&std::process::id().to_string())
            .map_err(fail)?;
        Ok(Some(area))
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

    /// 运行中或主动完整性核对命中核心库损坏时写入损坏退出标记（票 152、票 19 Q13）。
    /// 该标记非空且不匹配 `prepared-quit`，正常关闭时不得覆盖它，保证下次启动必然进入启动恢复门禁。
    pub fn mark_corrupt_exit(&self) -> Result<(), String> {
        self.replace_marker(&format!("{CORRUPT_EXIT}{}", std::process::id()))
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
            PreviousExit::Abnormal { marker } | PreviousExit::CorruptHalt { marker } => {
                self.leave_marker(marker)
            }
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

    /// Trace 导出在这里生成并扫描，通过之后才发布到用户选择的位置（评审修复 P-9）。
    pub fn export_staging_dir(&self) -> PathBuf {
        self.root.join("export-staging")
    }

    /// 迁移前快照（票 19 Q11）。
    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn logs(&self) -> &Logs {
        &self.logs
    }

    pub fn blob_dir(&self) -> PathBuf {
        self.root.join("blobs")
    }

    /// Provider 私有状态总目录（`<app_data_dir>/providers.noindex/`；票 19 Q2、票 145）。
    /// `.noindex` 排除 Spotlight，且每次准备子目录时一并写入 macOS Time Machine 排除标记。
    pub fn providers_dir(&self) -> PathBuf {
        self.root.join(PROVIDERS_DIR)
    }

    /// Gateway 进程的 HOME（`<app_data_dir>/providers.noindex/gateway-home`；票 19、票 145）：
    /// 不含用户配置，不让 Provider 读写用户真实 home 下的配置。
    pub fn gateway_home(&self) -> PathBuf {
        self.providers_dir().join(GATEWAY_HOME_DIR)
    }

    /// 准备 Gateway 进程 HOME：创建 `providers.noindex/` 与 `providers.noindex/gateway-home`（0o700），
    /// 对两者写入 macOS Time Machine 排除标记，并一次性安全清理升级前遗留的旧 `providers/gateway-home`。
    pub fn prepare_gateway_home(&self, platform: &impl Platform) -> std::io::Result<PathBuf> {
        let providers = self.providers_dir();
        prepare_excluded_dir(platform, &providers)?;
        let home = self.gateway_home();
        prepare_excluded_dir(platform, &home)?;
        if let Err(error) = self.cleanup_legacy_gateway_home() {
            eprintln!("[durio] 清理遗留的旧 providers/gateway-home 失败（已跳过）：{error}");
        }
        Ok(home)
    }

    /// 按 Workspace 隔离的 Provider 私有目录路径（纯路径计算与边界校验，不创建目录）：
    /// `<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/`。
    pub fn provider_dir_path(&self, adapter: &str, workspace_id: &str) -> std::io::Result<PathBuf> {
        validate_dir_segment("adapter", adapter)?;
        validate_dir_segment("workspace_id", workspace_id)?;
        Ok(self.providers_dir().join(adapter).join(workspace_id))
    }

    /// 创建并准备按 Workspace 隔离的 Provider 私有目录（票 19 Q2、票 145）：
    /// `<app_data_dir>/providers.noindex/<adapter>/<workspace-id>/`，限制 0o700 并排除 Time Machine 与 Spotlight。
    pub fn provider_dir(&self, adapter: &str, workspace_id: &str) -> std::io::Result<PathBuf> {
        self.provider_dir_with(&durio_platform::current(), adapter, workspace_id)
    }

    pub(crate) fn provider_dir_with(
        &self,
        platform: &impl Platform,
        adapter: &str,
        workspace_id: &str,
    ) -> std::io::Result<PathBuf> {
        let dir = self.provider_dir_path(adapter, workspace_id)?;
        let providers = self.providers_dir();
        prepare_excluded_dir(platform, &providers)?;
        let adapter_dir = providers.join(adapter);
        prepare_excluded_dir(platform, &adapter_dir)?;
        prepare_excluded_dir(platform, &dir)?;
        Ok(dir)
    }

    /// 一次性安全清理升级前遗留的旧 `<app_data_dir>/providers/gateway-home`（票 145）。
    /// 不跟随符号链接（包括父目录 `providers` 本身）；若 `providers/` 随后变空则一并删除，保留任何未知条目；重复调用幂等。
    pub fn cleanup_legacy_gateway_home(&self) -> std::io::Result<LegacyProviderCleanup> {
        let legacy_root = self.root.join(LEGACY_PROVIDERS_DIR);
        let root_meta = match std::fs::symlink_metadata(&legacy_root) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(LegacyProviderCleanup::NotPresent);
            }
            Err(e) => return Err(e),
            Ok(meta) => meta,
        };
        if root_meta.file_type().is_symlink() || !root_meta.is_dir() {
            return Ok(LegacyProviderCleanup::NotPresent);
        }

        let legacy_home = legacy_root.join(GATEWAY_HOME_DIR);
        let outcome = match std::fs::symlink_metadata(&legacy_home) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => LegacyProviderCleanup::NotPresent,
            Err(e) => return Err(e),
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    std::fs::remove_file(&legacy_home)?;
                } else {
                    std::fs::remove_dir_all(&legacy_home)?;
                }
                LegacyProviderCleanup::Removed
            }
        };
        if let Ok(meta) = std::fs::symlink_metadata(&legacy_root)
            && !meta.file_type().is_symlink()
            && meta.is_dir()
        {
            let _ = std::fs::remove_dir(&legacy_root);
        }
        Ok(outcome)
    }

    /// 索引派生目录根（`<app_data_dir>/index.noindex/`；票 149 预留清理钩子）。
    pub fn index_dir(&self) -> PathBuf {
        self.root.join(INDEX_DIR)
    }

    /// 受管临时副本目录根（`<app_data_dir>/copies/`；票 149 预留清理钩子）。
    pub fn copies_dir(&self) -> PathBuf {
        self.root.join(COPIES_DIR)
    }

    /// 脱离后台作业运行时目录（`<app_data_dir>/jobs/`；票 176）：仅存放短路径控制 socket、轮换 token 与活作业注册表，
    /// 限制 0o700 并排除 Time Machine 与完整备份。
    pub fn jobs_dir(&self) -> PathBuf {
        self.root.join(JOBS_DIR)
    }

    /// 创建并准备 `jobs/` 私有运行时目录（0o700 + Time Machine 排除，拒绝符号链接；票 176）。
    pub fn prepare_jobs_dir(&self, platform: &impl Platform) -> std::io::Result<PathBuf> {
        let dir = self.jobs_dir();
        if let Ok(meta) = std::fs::symlink_metadata(&dir)
            && (meta.file_type().is_symlink() || !meta.is_dir())
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("jobs/ 路径不是真实目录，拒绝使用：{}", dir.display()),
            ));
        }
        prepare_excluded_dir(platform, &dir)?;
        Ok(dir)
    }

    /// 列出指定 Workspace 在应用数据区内已存在的派生目录路径（不跟随任何符号链接）：
    /// - `providers.noindex/<adapter>/<workspace-id>/`（跳过 `gateway-home`）
    /// - `index.noindex/<workspace-id>/`（若存在）
    /// - `copies/<workspace-id>/`（若存在）
    pub fn workspace_derived_dirs(&self, workspace_id: &str) -> (Vec<PathBuf>, Vec<String>) {
        let mut found = Vec::new();
        let mut warnings = Vec::new();
        if let Err(err) = validate_dir_segment("workspace_id", workspace_id) {
            warnings.push(err.to_string());
            return (found, warnings);
        }
        let providers = self.providers_dir();
        if is_real_dir(&providers, &mut warnings) {
            match std::fs::read_dir(&providers) {
                Ok(entries) => {
                    for entry in entries {
                        let entry = match entry {
                            Ok(entry) => entry,
                            Err(err) => {
                                warnings.push(format!("无法读取 {}：{err}", providers.display()));
                                continue;
                            }
                        };
                        if entry.file_name() == GATEWAY_HOME_DIR {
                            continue;
                        }
                        let adapter_dir = entry.path();
                        if !is_real_dir(&adapter_dir, &mut warnings) {
                            continue;
                        }
                        let candidate = adapter_dir.join(workspace_id);
                        collect_if_present(&candidate, &mut found, &mut warnings);
                    }
                }
                Err(err) => warnings.push(format!("无法读取 {}：{err}", providers.display())),
            }
        }
        for root in [self.index_dir(), self.copies_dir()] {
            if is_real_dir(&root, &mut warnings) {
                let candidate = root.join(workspace_id);
                collect_if_present(&candidate, &mut found, &mut warnings);
            }
        }
        found.sort();
        (found, warnings)
    }

    /// 安全删除指定 Workspace 的全部应用内派生目录（票 149）：
    /// 不跟随任何父目录或叶节点符号链接，绝不触碰磁盘上的 Workspace 文件，也不因单项失败阻断其余清理。
    pub fn remove_workspace_derived_dirs(&self, workspace_id: &str) -> DerivedDirCleanup {
        let (targets, mut warnings) = self.workspace_derived_dirs(workspace_id);
        let mut removed = Vec::new();
        for path in targets {
            match remove_entry_no_follow(&path) {
                Ok(true) => removed.push(path.display().to_string()),
                Ok(false) => {}
                Err(err) => warnings.push(format!("无法删除派生目录 {}：{err}", path.display())),
            }
        }
        DerivedDirCleanup { removed, warnings }
    }
}

fn is_real_dir(path: &Path, warnings: &mut Vec<String>) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(meta) => !meta.file_type().is_symlink() && meta.is_dir(),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
        Err(err) => {
            warnings.push(format!("无法检查 {}：{err}", path.display()));
            false
        }
    }
}

fn collect_if_present(path: &Path, found: &mut Vec<PathBuf>, warnings: &mut Vec<String>) {
    match std::fs::symlink_metadata(path) {
        Ok(_) => found.push(path.to_path_buf()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => warnings.push(format!("无法检查 {}：{err}", path.display())),
    }
}

pub(crate) fn remove_entry_no_follow(path: &Path) -> std::io::Result<bool> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        std::fs::remove_file(path)?;
    } else {
        std::fs::remove_dir_all(path)?;
    }
    Ok(true)
}

fn prepare_excluded_dir(platform: &impl Platform, dir: &Path) -> std::io::Result<()> {
    platform.create_private_dir(dir)?;
    platform.exclude_from_backup(dir)
}

pub(crate) fn validate_dir_segment(label: &str, value: &str) -> std::io::Result<()> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.contains('\0')
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("非法的 Provider 目录段 {label}：{value:?}"),
        ));
    }
    Ok(())
}

/// 只在已持有独占锁时读取。准备写退出与确实提交之间的任何中断都仍按异常恢复；
/// `corrupt:<pid>` 在边界一次解析为 [`PreviousExit::CorruptHalt`]，格式不合法（如空 PID）按普通异常退出处理。
fn read_previous_exit(root: &Path) -> std::io::Result<PreviousExit> {
    let marker = match std::fs::read_to_string(root.join(EXIT_MARKER)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(PreviousExit::Clean),
        read => read?,
    };
    let marker = marker.trim();
    Ok(
        if marker.is_empty() || verified_prepared_exit(root, marker) {
            PreviousExit::Clean
        } else if is_corrupt_exit_marker(marker) {
            PreviousExit::CorruptHalt {
                marker: marker.to_owned(),
            }
        } else {
            PreviousExit::Abnormal {
                marker: marker.to_owned(),
            }
        },
    )
}

/// 退出标记是否由运行中核心库损坏停写写下（`corrupt:<pid>`）（票 152）。
fn is_corrupt_exit_marker(marker: &str) -> bool {
    marker
        .strip_prefix(CORRUPT_EXIT)
        .is_some_and(|pid| pid.parse::<u32>().is_ok())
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

    #[test]
    fn provider_dir_creates_noindex_private_excluded_per_workspace_dirs_and_rejects_bad_segments() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let area = AppDataArea::acquire(dir.path()).unwrap();

        let ws1 = area.provider_dir("pi-sdk", "ws-1").unwrap();
        let ws2 = area.provider_dir("pi-sdk", "ws-2").unwrap();

        assert_eq!(ws1, dir.path().join("providers.noindex/pi-sdk/ws-1"));
        assert_eq!(ws2, dir.path().join("providers.noindex/pi-sdk/ws-2"));
        assert_ne!(ws1, ws2);
        for created in [
            area.providers_dir(),
            area.providers_dir().join("pi-sdk"),
            ws1.clone(),
            ws2.clone(),
        ] {
            let mode = std::fs::metadata(&created).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "private mode on {}", created.display());
            assert!(
                durio_platform::is_excluded_from_backup(&created).unwrap(),
                "Time Machine exclusion on {}",
                created.display()
            );
        }

        for (adapter, ws) in [
            ("", "ws-1"),
            ("pi-sdk", ""),
            ("..", "ws-1"),
            ("pi-sdk", ".."),
            (".", "ws-1"),
            ("pi/sdk", "ws-1"),
            ("pi-sdk", "ws/1"),
            ("pi-sdk", "ws\\1"),
            ("pi-sdk", "ws\x00a"),
        ] {
            let err = area.provider_dir(adapter, ws).unwrap_err();
            assert_eq!(
                err.kind(),
                std::io::ErrorKind::InvalidInput,
                "{adapter:?}/{ws:?}"
            );
        }
    }

    #[test]
    fn prepare_gateway_home_uses_noindex_excluded_dir_and_safely_cleans_legacy_home() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_keep = outside.path().join("must-stay.txt");
        std::fs::write(&outside_keep, "keep").unwrap();

        // 1. 常规遗留目录：移除旧 providers/gateway-home 与空 providers/。
        let legacy_home = dir.path().join("providers").join("gateway-home");
        std::fs::create_dir_all(legacy_home.join("pi-agent")).unwrap();
        std::fs::write(legacy_home.join("pi-agent/stale.json"), "{}").unwrap();

        let area = AppDataArea::acquire(dir.path()).unwrap();
        let home = area
            .prepare_gateway_home(&durio_platform::current())
            .unwrap();
        assert_eq!(home, dir.path().join("providers.noindex/gateway-home"));
        assert_eq!(
            std::fs::metadata(&home).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert!(durio_platform::is_excluded_from_backup(&area.providers_dir()).unwrap());
        assert!(durio_platform::is_excluded_from_backup(&home).unwrap());
        assert!(
            !legacy_home.exists(),
            "legacy providers/gateway-home removed"
        );
        assert!(
            !dir.path().join("providers").exists(),
            "empty legacy providers/ dir removed"
        );
        assert_eq!(
            area.cleanup_legacy_gateway_home().unwrap(),
            LegacyProviderCleanup::NotPresent,
            "second cleanup is an idempotent no-op"
        );

        // 2. 遗留 providers/gateway-home 是指向外部的符号链接，且 providers/ 内有其他文件：
        // 只删符号链接本身，绝不删外部目标，也保留 providers/ 中的无关文件。
        std::fs::create_dir_all(dir.path().join("providers")).unwrap();
        std::os::unix::fs::symlink(outside.path(), &legacy_home).unwrap();
        let unrelated = dir.path().join("providers").join("unrelated.txt");
        std::fs::write(&unrelated, "preserve").unwrap();

        assert_eq!(
            area.cleanup_legacy_gateway_home().unwrap(),
            LegacyProviderCleanup::Removed
        );
        assert!(legacy_home.symlink_metadata().is_err());
        assert!(
            outside_keep.exists(),
            "symlink target must never be deleted"
        );
        assert!(
            unrelated.exists(),
            "unrelated files under providers/ stay intact"
        );
    }

    #[test]
    fn cleanup_legacy_gateway_home_never_traverses_symlinked_or_file_providers_parent() {
        // 1. `<app_data_dir>/providers` 本身是指向外部目录的符号链接：绝不穿越并删除外部的 gateway-home。
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let outside_home = outside.path().join("gateway-home");
        std::fs::create_dir_all(&outside_home).unwrap();
        let keep = outside_home.join("keep.txt");
        std::fs::write(&keep, "must stay untouched").unwrap();

        let providers_link = dir.path().join("providers");
        std::os::unix::fs::symlink(outside.path(), &providers_link).unwrap();

        let area = AppDataArea::acquire(dir.path()).unwrap();
        assert_eq!(
            area.cleanup_legacy_gateway_home().unwrap(),
            LegacyProviderCleanup::NotPresent
        );
        assert!(
            providers_link
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink(),
            "symlinked providers/ parent stays untouched"
        );
        assert_eq!(
            std::fs::read_to_string(&keep).unwrap(),
            "must stay untouched",
            "outside gateway-home contents must never be deleted through a symlinked providers/"
        );

        // 2. `<app_data_dir>/providers` 是普通文件：返回 NotPresent（不报 ENOTDIR），也不删除该文件。
        std::fs::remove_file(&providers_link).unwrap();
        std::fs::write(&providers_link, "not a directory").unwrap();
        assert_eq!(
            area.cleanup_legacy_gateway_home().unwrap(),
            LegacyProviderCleanup::NotPresent
        );
        assert_eq!(
            std::fs::read_to_string(&providers_link).unwrap(),
            "not a directory"
        );
    }

    #[test]
    fn corrupt_exit_marker_is_parsed_once_at_boundary_and_rejects_missing_or_non_numeric_pid() {
        // 合法 corrupt:<pid> 解析为 CorruptHalt，且 exit_blocked 原样保留标记。
        let valid_dir = tempfile::tempdir().unwrap();
        std::fs::write(valid_dir.path().join(EXIT_MARKER), "corrupt:4242").unwrap();
        let valid = AppDataArea::acquire(valid_dir.path()).unwrap();
        assert_eq!(
            valid.previous_exit(),
            &PreviousExit::CorruptHalt {
                marker: "corrupt:4242".into(),
            }
        );
        valid.exit_blocked();
        assert_eq!(
            std::fs::read_to_string(valid_dir.path().join(EXIT_MARKER)).unwrap(),
            "corrupt:4242"
        );

        // 空 PID（"corrupt:"）与非数字 PID（"corrupt:abc"）均不得归类为 CorruptHalt，按普通异常退出处理。
        for malformed in ["corrupt:", "corrupt:abc"] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join(EXIT_MARKER), malformed).unwrap();
            let area = AppDataArea::acquire(dir.path()).unwrap();
            assert_eq!(
                area.previous_exit(),
                &PreviousExit::Abnormal {
                    marker: malformed.into(),
                },
                "malformed marker {malformed:?} must not parse as CorruptHalt"
            );
        }
    }
}
