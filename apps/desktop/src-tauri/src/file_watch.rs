//! 当前 Project 内全部可用 Workspace 的多根文件监听（票 51、票 146；票 22「外部修改」、票 09、票 21 FSEvents 丢事件重扫）。
//!
//! 每个活动 Workspace 持有独立的底层监听器（含各自的外部 Git 元数据根），互不干扰：
//! - 单个 Workspace 监听失败、Git 元数据损坏或系统丢事件（`MustScanSubDirs`）只影响该 Workspace 的状态与重扫；
//! - 同一 Git 仓库的多个 worktree 共享 `.git` 公共目录时，卸载其中一个 worktree 不影响另一 worktree 的元数据监听；
//! - 监听只产生「需要重新核对」的信号并携带准确的 `workspace_id`，核对本身由编辑器按真实读取完成。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use durio_protocol::app::{
    DirectoryState, FileWatchEvent, ProjectWatchState, ResyncCause, WatchState, WorkspaceView,
    WorkspaceWatchState,
};
use notify::{RecursiveMode, Watcher};

use crate::buffers::Notify;
use crate::run_manager::UiEvent;
use crate::shared::unpoisoned;
use crate::workspace::Workbench;

pub struct FileWatch {
    notify: Notify,
    watchers: Mutex<HashMap<String, Active>>,
}

struct Active {
    workspace_id: String,
    root: PathBuf,
    watcher: notify::RecommendedWatcher,
    metadata: Vec<PathBuf>,
}

impl FileWatch {
    pub fn new(notify: Notify) -> Self {
        Self {
            notify,
            watchers: Mutex::new(HashMap::new()),
        }
    }

    /// 兼容单 Workspace 监听跟随（供旧命令与既有单根调用方使用）：
    /// 没有或目录不可用时停止全部监听；否则仅保留该 Workspace 及其根目录的监听。
    pub fn follow(&self, current: Option<&WorkspaceView>) -> WatchState {
        let Some(view) =
            current.filter(|v| matches!(v.directory, DirectoryState::Available { .. }))
        else {
            unpoisoned(&self.watchers).clear();
            return WatchState::NotWatching;
        };
        let states = self.follow_project(std::slice::from_ref(view));
        states
            .into_iter()
            .next()
            .map_or(WatchState::NotWatching, |entry| entry.state)
    }

    /// 多根项目监听跟随（票 146）：同时递归监听 `workspaces` 中全部 `Available` 的根及其外部 Git 元数据根。
    /// - 保留 `(workspace_id, root)` 未变的既有监听，不重复重启；
    /// - 卸载已离开集合、不可用或根目录变更的旧监听；
    /// - 单个 Workspace 建监听或元数据同步失败仅记为该根 `Unavailable`，不拖垮同项目其他根。
    pub fn follow_project(&self, workspaces: &[WorkspaceView]) -> Vec<WorkspaceWatchState> {
        let mut watchers = unpoisoned(&self.watchers);
        let mut desired: HashMap<String, PathBuf> = HashMap::new();
        for view in workspaces {
            if matches!(view.directory, DirectoryState::Available { .. }) {
                desired
                    .entry(view.workspace.id.clone())
                    .or_insert_with(|| PathBuf::from(&view.workspace.root_path));
            }
        }
        // 先卸载不再需要或根目录已变更的监听，之后不再有它们的信号。
        watchers.retain(|id, active| desired.get(id).is_some_and(|root| root == &active.root));

        let mut seen = HashSet::new();
        let mut states = Vec::with_capacity(workspaces.len());
        for view in workspaces {
            let workspace_id = view.workspace.id.clone();
            if !seen.insert(workspace_id.clone()) {
                continue;
            }
            if !matches!(view.directory, DirectoryState::Available { .. }) {
                states.push(WorkspaceWatchState {
                    workspace_id,
                    state: WatchState::NotWatching,
                });
                continue;
            }
            let root = PathBuf::from(&view.workspace.root_path);
            let state = self.ensure_watching(&mut watchers, &workspace_id, &root);
            states.push(WorkspaceWatchState {
                workspace_id,
                state,
            });
        }
        states
    }

    /// 监听指定项目（缺省时为当前项目）下全部未移除且可用的 Workspace（票 146）。
    pub fn watch_project(
        &self,
        workbench: &Workbench,
        project_id: Option<&str>,
    ) -> Result<ProjectWatchState, String> {
        let (resolved_id, views) = match project_id {
            Some(pid) => {
                let items = workbench.list_project_workspaces(pid)?;
                let views: Vec<WorkspaceView> = items
                    .into_iter()
                    .map(|item| WorkspaceView {
                        workspace: item.workspace,
                        directory: item.directory,
                    })
                    .collect();
                (Some(pid.to_owned()), views)
            }
            None => match workbench.current_project()? {
                Some(project) => (Some(project.project.id), project.workspaces),
                None => (None, Vec::new()),
            },
        };
        let workspaces = self.follow_project(&views);
        Ok(ProjectWatchState {
            project_id: resolved_id,
            workspaces,
        })
    }

    /// 仅刷新单个已在监听的 Workspace 的外部 Git 元数据监听（票 146 供票 147 `git_read` 接入）：
    /// 绝不干扰或卸载同项目其他 Workspace 的监听器；若该 Workspace 未在监听或根目录不匹配，
    /// 直接返回 `NotWatching`，不为迟到／非当前项目读取泄漏新的监听器。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "票 146 按 workspace 刷新外部 Git 元数据监听入口，供票 147 merger 接入 git_read"
        )
    )]
    pub fn refresh_git_metadata_for(&self, workspace_id: &str, root: &Path) -> WatchState {
        let mut watchers = unpoisoned(&self.watchers);
        let Some(active) = watchers.get_mut(workspace_id) else {
            return WatchState::NotWatching;
        };
        if active.root != root {
            return WatchState::NotWatching;
        }
        self.synchronize(active, false)
    }

    /// 为指定已在监听的 Workspace 显式更新外部 Git 元数据监听路径（票 146 供票 147 接入）：
    /// 不干扰同项目其他 Workspace 的监听；若该 Workspace 尚未监听则返回 `NotWatching`。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "票 146 按 workspace 设置外部 Git 监听入口，供票 147 merger 按需接入"
        )
    )]
    pub fn set_external_git_for(
        &self,
        workspace_id: &str,
        external_git_dir: Option<PathBuf>,
    ) -> WatchState {
        let mut watchers = unpoisoned(&self.watchers);
        let Some(active) = watchers.get_mut(workspace_id) else {
            return WatchState::NotWatching;
        };
        let desired: Vec<PathBuf> = external_git_dir.into_iter().collect();
        self.apply_metadata(active, &desired, false)
    }

    /// 仅卸载指定 Workspace 的监听器，保留同项目其余 Workspace（含共享 `.git` 的其他 worktree）。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "票 146 单根卸载原语，供票 149 移除 Workspace 接入"
        )
    )]
    pub fn unwatch_workspace(&self, workspace_id: &str) {
        unpoisoned(&self.watchers).remove(workspace_id);
    }

    fn ensure_watching(
        &self,
        watchers: &mut HashMap<String, Active>,
        workspace_id: &str,
        root: &Path,
    ) -> WatchState {
        if let Some(active) = watchers.get_mut(workspace_id)
            && active.root == root
        {
            return self.synchronize(active, false);
        }
        // 根目录变化时先移除旧监听器，再建立新的。
        watchers.remove(workspace_id);
        match self.start(workspace_id, root) {
            Ok(watcher) => {
                let mut next = Active {
                    workspace_id: workspace_id.to_owned(),
                    root: root.to_path_buf(),
                    watcher,
                    metadata: Vec::new(),
                };
                let state = self.synchronize(&mut next, true);
                watchers.insert(workspace_id.to_owned(), next);
                state
            }
            Err(e) => WatchState::Unavailable {
                workspace_id: workspace_id.to_owned(),
                detail: e.to_string(),
            },
        }
    }

    fn synchronize(&self, active: &mut Active, started: bool) -> WatchState {
        let desired =
            crate::git_read::metadata_paths(&active.root).map_err(|error| error.to_string());
        match desired {
            Ok(paths) => self.apply_metadata(active, &paths, started),
            Err(detail) => {
                if started {
                    (self.notify)(UiEvent::FileWatch(FileWatchEvent::Resync {
                        workspace_id: active.workspace_id.clone(),
                        cause: ResyncCause::Started,
                    }));
                }
                WatchState::Unavailable {
                    workspace_id: active.workspace_id.clone(),
                    detail,
                }
            }
        }
    }

    fn apply_metadata(
        &self,
        active: &mut Active,
        desired: &[PathBuf],
        started: bool,
    ) -> WatchState {
        let result = active.synchronize_metadata_paths(desired);
        if started || result.as_ref().is_ok_and(|changed| *changed) {
            (self.notify)(UiEvent::FileWatch(FileWatchEvent::Resync {
                workspace_id: active.workspace_id.clone(),
                cause: ResyncCause::Started,
            }));
        }
        match result {
            Ok(_) => WatchState::Watching {
                workspace_id: active.workspace_id.clone(),
            },
            Err(detail) => WatchState::Unavailable {
                workspace_id: active.workspace_id.clone(),
                detail,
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

impl Active {
    /// 只增减外部 Git 元数据监听；失败也保留 Workspace 文件监听和已绑定的元数据，便于观察修复。
    fn synchronize_metadata_paths(&mut self, desired: &[PathBuf]) -> Result<bool, String> {
        let added = self.add_metadata(desired)?;
        let removed = self.remove_metadata(desired)?;
        Ok(added || removed)
    }

    fn add_metadata(&mut self, desired: &[PathBuf]) -> Result<bool, String> {
        let missing: Vec<_> = desired
            .iter()
            .filter(|path| !self.metadata.contains(path))
            .cloned()
            .collect();
        let changed = !missing.is_empty();
        for path in missing {
            self.watcher
                .watch(&path, RecursiveMode::Recursive)
                .map_err(|error| error.to_string())?;
            self.metadata.push(path);
        }
        Ok(changed)
    }

    fn remove_metadata(&mut self, desired: &[PathBuf]) -> Result<bool, String> {
        let obsolete: Vec<_> = self
            .metadata
            .iter()
            .filter(|path| !desired.contains(path))
            .cloned()
            .collect();
        let changed = !obsolete.is_empty();
        for path in obsolete {
            self.watcher
                .unwatch(&path)
                .map_err(|error| error.to_string())?;
            self.metadata.retain(|current| current != &path);
        }
        Ok(changed)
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
