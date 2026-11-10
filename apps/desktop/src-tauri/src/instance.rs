//! 应用数据区锁只允许一个宿主。后来的进程在同一区域的私有 socket 上交回激活请求。

use std::collections::VecDeque;
use std::fs;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::{UnixListener as LocalListener, UnixStream as LocalStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use durio_platform::Platform;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};

use crate::data_area::AppDataArea;
use crate::shared::unpoisoned;

const SOCKET: &str = "activate.sock";
const MAX_BYTES: u64 = 64 * 1024;
const MAX_QUEUED_PATHS: usize = 64;
const FORWARD_WAIT: Duration = Duration::from_secs(3);

pub(crate) enum Instance {
    Primary(Primary),
    Forwarded,
}

pub(crate) struct Primary {
    pub area: Arc<AppDataArea>,
    listener: LocalListener,
    endpoint: Endpoint,
}

struct Endpoint {
    path: PathBuf,
    // Cleanup happens while the exclusive lock is still owned.
    _area: Arc<AppDataArea>,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub(crate) fn claim(data: &Path, paths: &[PathBuf]) -> Result<Instance, String> {
    let endpoint = data.join("run").join(SOCKET);
    let deadline = Instant::now() + FORWARD_WAIT;
    loop {
        if let Some(area) = AppDataArea::try_acquire(data)? {
            let area = Arc::new(area);
            return bind(area.clone(), endpoint)
                .map(Instance::Primary)
                .inspect_err(|_| area.exit_blocked())
                .map_err(|e| format!("无法接收二次启动：{e}"));
        }
        match LocalStream::connect(&endpoint) {
            Ok(stream) => {
                return forward(stream, paths)
                    .map(|()| Instance::Forwarded)
                    .map_err(|e| format!("无法转交打开请求：{e}"));
            }
            Err(e) if can_wait_for_primary(&e) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(e) => {
                return Err(format!(
                    "另一个 durio 实例持有应用数据区，无法联系原窗口：{e}"
                ));
            }
        }
    }
}

fn can_wait_for_primary(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

fn bind(area: Arc<AppDataArea>, path: PathBuf) -> io::Result<Primary> {
    durio_platform::current().create_private_dir(&area.run_dir())?;
    remove_stale_socket(&path)?;
    let listener = LocalListener::bind(&path)?;
    let endpoint = Endpoint {
        path,
        _area: area.clone(),
    };
    listener.set_nonblocking(true)?;
    Ok(Primary {
        area,
        listener,
        endpoint,
    })
}

fn remove_stale_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_socket() => fs::remove_file(path),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "激活路径被非 socket 文件占用",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn forward(mut stream: LocalStream, paths: &[PathBuf]) -> io::Result<()> {
    let request = serde_json::to_vec(paths)?;
    if request.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "打开请求超过大小上限",
        ));
    }
    stream.set_read_timeout(Some(FORWARD_WAIT))?;
    stream.set_write_timeout(Some(FORWARD_WAIT))?;
    stream.write_all(&request)?;
    stream.shutdown(Shutdown::Write)?;
    let mut receipt = [0];
    stream.read_exact(&mut receipt)?;
    if receipt == [1] {
        Ok(())
    } else {
        Err(io::Error::other("原实例没有接收打开请求"))
    }
}

impl Primary {
    pub async fn serve(self, receive: impl Fn(Vec<PathBuf>) -> bool) -> io::Result<()> {
        let _endpoint = self.endpoint;
        let listener = UnixListener::from_std(self.listener)?;
        loop {
            let (mut stream, _) = listener.accept().await?;
            let request = tokio::time::timeout(FORWARD_WAIT, read_paths(&mut stream)).await;
            let accepted = request.ok().and_then(Result::ok).is_some_and(&receive);
            let _ = stream.write_all(&[u8::from(accepted)]).await;
        }
    }
}

/// 二次启动的接收任务。运行时到进程退出也不析构，留在其中的任务从不被丢弃；退出路径结束这个任务，
/// 激活 socket 才随 [`Endpoint`] 一起移除。被强行结束的进程留下的 socket 由下次启动清理。
#[derive(Default)]
pub(crate) struct Activation(Mutex<Option<tauri::async_runtime::JoinHandle<()>>>);

impl Activation {
    pub fn serve(&self, primary: Primary, receive: impl Fn(Vec<PathBuf>) -> bool + Send + 'static) {
        let task = tauri::async_runtime::spawn(async move {
            if let Err(error) = primary.serve(receive).await {
                eprintln!("[durio] 二次启动接收结束：{error}");
            }
        });
        *unpoisoned(&self.0) = Some(task);
    }

    pub async fn stop(&self) {
        let Some(task) = unpoisoned(&self.0).take() else {
            return;
        };
        task.abort();
        let _ = task.await;
    }
}

async fn read_paths(stream: &mut UnixStream) -> io::Result<Vec<PathBuf>> {
    let mut bytes = Vec::new();
    stream.take(MAX_BYTES + 1).read_to_end(&mut bytes).await?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "打开请求超过大小上限",
        ));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

#[derive(Default)]
pub(crate) struct OpenRequests(Mutex<VecDeque<PathBuf>>);

impl OpenRequests {
    pub fn push(&self, paths: Vec<PathBuf>) -> bool {
        let mut queued = unpoisoned(&self.0);
        if paths.len() > MAX_QUEUED_PATHS - queued.len()
            || paths.iter().any(|path| !path.is_absolute())
        {
            return false;
        }
        queued.extend(paths);
        true
    }

    pub fn take(&self) -> Option<PathBuf> {
        unpoisoned(&self.0).pop_front()
    }

    /// macOS 可以在 Tauri setup 前转交路径；二次启动仍应转给锁的持有者。
    pub fn pending(&self) -> Vec<PathBuf> {
        unpoisoned(&self.0).iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_second_launch_notifies_the_first_and_delivers_its_path_without_opening_another_store()
     {
        let data = tempfile::tempdir().unwrap();
        let Instance::Primary(primary) = claim(data.path(), &[]).unwrap() else {
            panic!("first owner");
        };
        let (tx, mut requests) = tokio::sync::mpsc::channel(2);
        let listening = tokio::spawn(primary.serve(move |paths| tx.try_send(paths).is_ok()));
        let requested = data.path().join("a folder with spaces");
        let mut second = tokio::process::Command::new(std::env::current_exe().unwrap());
        second
            .args([
                "--exact",
                "instance::tests::second_launch_child",
                "--ignored",
            ])
            .env("DURIO_ACTIVATION_DATA", data.path())
            .env("DURIO_ACTIVATION_PATH", &requested)
            .kill_on_drop(true);
        let output = tokio::time::timeout(Duration::from_secs(5), second.output())
            .await
            .unwrap()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert_eq!(requests.try_recv().unwrap(), [requested]);
        assert!(!data.path().join("core.db").exists());
        listening.abort();
        let _ = listening.await;
    }

    #[test]
    #[ignore = "由单实例测试在独立进程中运行"]
    fn second_launch_child() {
        let root = PathBuf::from(std::env::var_os("DURIO_ACTIVATION_DATA").unwrap());
        let requested = PathBuf::from(std::env::var_os("DURIO_ACTIVATION_PATH").unwrap());
        assert!(matches!(
            claim(&root, &[requested]).unwrap(),
            Instance::Forwarded
        ));
    }

    #[tokio::test]
    async fn a_rejected_forward_leaves_the_lock_owner_and_its_files_unchanged() {
        let data = tempfile::tempdir().unwrap();
        let Instance::Primary(primary) = claim(data.path(), &[]).unwrap() else {
            panic!("first owner");
        };
        let marker_path = data.path().join("exit.marker");
        let marker = fs::read(&marker_path).unwrap();
        let store = data.path().join("core.db");
        fs::write(&store, b"owner's store").unwrap();
        let logs = data.path().join("logs");
        fs::create_dir(&logs).unwrap();
        let archive = logs.join("supervisor.log.1");
        fs::write(&archive, b"owner's expired archive").unwrap();
        fs::File::open(&archive)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(8 * 86_400))
            .unwrap();
        let archive_modified = fs::metadata(&archive).unwrap().modified().unwrap();
        let listener = tokio::spawn(primary.serve(|_| false));
        let area = data.path().to_path_buf();
        let requested = area.join("a folder with spaces");
        let result = tokio::task::spawn_blocking(move || claim(&area, &[requested]))
            .await
            .unwrap();

        assert!(matches!(result, Err(ref detail) if detail.contains("原实例没有接收打开请求")));
        assert!(AppDataArea::try_acquire(data.path()).unwrap().is_none());
        assert_eq!(fs::read(marker_path).unwrap(), marker);
        assert_eq!(fs::read(store).unwrap(), b"owner's store");
        assert_eq!(fs::read(&archive).unwrap(), b"owner's expired archive");
        assert_eq!(
            fs::metadata(archive).unwrap().modified().unwrap(),
            archive_modified
        );
        listener.abort();
        let _ = listener.await;
    }

    #[test]
    fn a_non_socket_at_the_activation_path_is_kept() {
        let data = tempfile::tempdir().unwrap();
        let run = data.path().join("run");
        fs::create_dir(&run).unwrap();
        let path = run.join(SOCKET);
        fs::write(&path, b"foreign file").unwrap();
        assert!(claim(data.path(), &[]).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"foreign file");
        assert_eq!(fs::read(data.path().join("exit.marker")).unwrap(), b"");
    }
}
