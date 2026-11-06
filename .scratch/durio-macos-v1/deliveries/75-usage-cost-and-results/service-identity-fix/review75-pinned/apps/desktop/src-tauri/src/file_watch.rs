//! 当前 Workspace 的文件监听（票 51；票 22「外部修改」、票 09、票 21 FSEvents 丢事件重扫）。
//!
//! 监听只产生「需要重新核对」的信号：变化的路径是线索，不证明文件改了、没改或由谁改；系统报告丢弃事件、
//! 根目录本身变化、监听出错，以及监听刚（重新）开始时，信号要求全部重新核对。核对本身由编辑器按真实
//! 读取完成；没有收到事件不能证明磁盘没有变化。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use durio_protocol::app::{DirectoryState, FileWatchEvent, ResyncCause, WatchState, WorkspaceView};
use notify::{RecursiveMode, Watcher};

use crate::buffers::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;

pub struct FileWatch {
    notify: Notify,
    active: Mutex<Option<Active>>,
}

struct Active {
    workspace_id: String,
    root: PathBuf,
    _watcher: notify::RecommendedWatcher,
}

impl FileWatch {
    pub fn new(notify: Notify) -> Self {
        Self {
            notify,
            active: Mutex::new(None),
        }
    }

    /// 监听跟随当前 Workspace：没有或目录不可用时停止；换了 Workspace（或尚未监听）时重新建立，
    /// 并发出「重新同步（刚开始）」；同一个 Workspace 已在监听时不变。
    pub fn follow(&self, current: Option<&WorkspaceView>) -> WatchState {
        let mut active = unpoisoned(&self.active);
        let Some(view) =
            current.filter(|v| matches!(v.directory, DirectoryState::Available { .. }))
        else {
            *active = None;
            return WatchState::NotWatching;
        };
        let workspace_id = view.workspace.id.clone();
        let root = PathBuf::from(&view.workspace.root_path);
        if active
            .as_ref()
            .is_some_and(|a| a.workspace_id == workspace_id && a.root == root)
        {
            return WatchState::Watching { workspace_id };
        }
        // 先停掉原来的监听，之后不再有它的信号。
        *active = None;
        match self.start(&workspace_id, &root) {
            Ok(watcher) => {
                *active = Some(Active {
                    workspace_id: workspace_id.clone(),
                    root,
                    _watcher: watcher,
                });
                (self.notify)(UiEvent::FileWatch(FileWatchEvent::Resync {
                    workspace_id: workspace_id.clone(),
                    cause: ResyncCause::Started,
                }));
                WatchState::Watching { workspace_id }
            }
            Err(e) => WatchState::Unavailable {
                workspace_id,
                detail: e.to_string(),
            },
        }
    }

    /// 递归监听 `root`；每个事件换成信号交给 UI。
    fn start(&self, workspace_id: &str, root: &Path) -> notify::Result<notify::RecommendedWatcher> {
        let notify = self.notify.clone();
        let id = workspace_id.to_owned();
        let mut watcher = notify::recommended_watcher(move |event| {
            notify(UiEvent::FileWatch(signal(&id, event)));
        })?;
        watcher.watch(root, RecursiveMode::Recursive)?;
        Ok(watcher)
    }
}

/// 一个监听事件（或错误）对应的信号。
pub(crate) fn signal(workspace_id: &str, event: notify::Result<notify::Event>) -> FileWatchEvent {
    let resync = |cause| FileWatchEvent::Resync {
        workspace_id: workspace_id.to_owned(),
        cause,
    };
    let event = match event {
        Ok(event) => event,
        Err(e) => {
            return resync(ResyncCause::Failed {
                detail: e.to_string(),
            });
        }
    };
    if event.need_rescan() {
        let detail = event.info().unwrap_or("系统要求重扫").to_owned();
        return resync(ResyncCause::Dropped { detail });
    }
    // 根目录本身的其他事件（例如属性变化）作为根目录下的变化交出：所有打开的文件都在其下，会被重新核对。
    if event.info() == Some("root changed") {
        return resync(ResyncCause::RootChanged);
    }
    if event.paths.is_empty() {
        return resync(ResyncCause::Failed {
            detail: format!("事件没有路径：{:?}", event.kind),
        });
    }
    FileWatchEvent::Changed {
        workspace_id: workspace_id.to_owned(),
        paths: event
            .paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    }
}

#[cfg(test)]
mod tests;
