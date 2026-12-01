//! 打开、编辑并保存文件（票 50；票 22「编辑器能力、缓冲与文件类型」、票 09「编辑器缓冲与外部修改」）。
//!
//! 宿主按当前 Workspace 解析路径，先按禁区规则判断再读取，并按工作台规则决定文件以可编辑文本、只读文本、
//! 图片预览还是二进制信息卡进入编辑器。保存由用户发起、以宿主身份执行：重新解析路径，核对它仍指向打开时的
//! 文件、磁盘内容仍是缓冲所依据的版本、此刻的内容仍可编辑，然后原地写入。核对与写入之间没有文件锁，
//! 此间的外部写入由外部修改的处理（票 51）发现。

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine;
use durio_platform::Platform;
use durio_protocol::app::{
    CheckFile, DirectoryState, DiskState, FileContent, FileProblem, FileRefusal, FileVersion,
    LargeLimit, LineEnding, OpenFile, OpenedFile, ReadOnly, SaveAs, SaveAsOutcome, SaveConflict,
    SaveFile, SaveOutcome, TextEncoding,
};
use sha2::{Digest, Sha256};

use crate::blob_store::hex;
use crate::buffers::{Buffers, EditorSaveAs};
use crate::store::{CoreStore, SaveKind};
use crate::workspace::{Workbench, access_problem as problem};
use crate::workspace_files::require_version;
use crate::write_lease::WriteCoordinator;

/// 超过即只读纯文本（票 23 默认值）。
pub(crate) const EDIT_BYTES: u64 = 20 * 1024 * 1024;
const EDIT_LINES: usize = 300_000;
const EDIT_LINE_CHARS: usize = 20_000;
/// 超过即不打开（票 23 默认值）。
const OPEN_BYTES: u64 = 100 * 1024 * 1024;

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
const UTF16_LE_BOM: &[u8] = b"\xFF\xFE";
const UTF16_BE_BOM: &[u8] = b"\xFE\xFF";

struct LoadedFile {
    workspace_id: Option<String>,
    target: String,
    in_workspace: Option<String>,
    bytes: Vec<u8>,
    content: FileContent,
}

pub struct Editor {
    workbench: Arc<Workbench>,
    writes: Arc<WriteCoordinator>,
    #[cfg(test)]
    pub(crate) save_as_created: std::sync::OnceLock<SaveAsCreated>,
}

#[cfg(test)]
type SaveAsCreated = Box<dyn Fn(&Path) + Send + Sync>;

impl Editor {
    pub fn new(workbench: Arc<Workbench>, writes: Arc<WriteCoordinator>) -> Self {
        Self {
            workbench,
            writes,
            #[cfg(test)]
            save_as_created: Default::default(),
        }
    }

    /// 打开 `path`：兼容单根测试入口，委托给 [`Self::open_in`]（`workspace_id = None`）。
    #[cfg(test)]
    pub fn open(&self, path: &str, as_text: bool) -> Result<OpenFile, String> {
        self.open_in(None, path, as_text)
    }

    /// 打开 `path`（票 146 多根支持）：
    /// - `workspace_id` 显式给定：经 `Workbench::root_of(workspace_id)` 解析该根；相对路径从该根算起，
    ///   绝对路径也允许命中同 Project 内的其他活动 `Available` Workspace（正常可写）。
    /// - `workspace_id` 为 `None`：相对路径从当前活动 Workspace 算起；绝对路径跨当前 Project 全部活动
    ///   `Available` Workspace 解析。
    /// - 不在所属 Project 任何活动 `Available` Workspace 内时标记 `ReadOnly::OutsideWorkspace`；
    ///   落在禁区（应用数据区／凭证库）始终拒绝打开。
    pub fn open_in(
        &self,
        workspace_id: Option<&str>,
        path: &str,
        as_text: bool,
    ) -> Result<OpenFile, String> {
        if path.is_empty() {
            return Ok(OpenFile::NotOpened {
                path: None,
                reason: FileRefusal::InvalidPath,
            });
        }
        let is_absolute = Path::new(path).is_absolute();
        let (joined, preferred, candidates) = match workspace_id {
            Some(ws_id) => {
                let root = match self.workbench.root_of(ws_id)? {
                    Ok(root) => root,
                    Err(reason) => return Ok(OpenFile::NotOpened { path: None, reason }),
                };
                let candidates = self.available_project_roots_for(ws_id)?;
                let joined = root.join(path);
                (joined, Some((ws_id.to_owned(), root)), candidates)
            }
            None => {
                let Some(project) = self.workbench.current_project()? else {
                    return Ok(OpenFile::NotOpened {
                        path: None,
                        reason: FileRefusal::NoWorkspace,
                    });
                };
                let candidates: Vec<(String, PathBuf)> = project
                    .workspaces
                    .iter()
                    .filter(|w| matches!(w.directory, DirectoryState::Available { .. }))
                    .map(|w| {
                        (
                            w.workspace.id.clone(),
                            PathBuf::from(&w.workspace.root_path),
                        )
                    })
                    .collect();
                if is_absolute {
                    if candidates.is_empty() {
                        let reason = unavailable_project_reason(&project);
                        return Ok(OpenFile::NotOpened { path: None, reason });
                    }
                    let preferred = project
                        .active_workspace
                        .as_ref()
                        .filter(|w| matches!(w.directory, DirectoryState::Available { .. }))
                        .map(|w| {
                            (
                                w.workspace.id.clone(),
                                PathBuf::from(&w.workspace.root_path),
                            )
                        });
                    (PathBuf::from(path), preferred, candidates)
                } else {
                    let Some(active) = project.active_workspace.as_ref() else {
                        return Ok(OpenFile::NotOpened {
                            path: None,
                            reason: FileRefusal::NoWorkspace,
                        });
                    };
                    let root = match &active.directory {
                        DirectoryState::Available { .. } => {
                            PathBuf::from(&active.workspace.root_path)
                        }
                        DirectoryState::Unavailable { problem } => {
                            return Ok(OpenFile::NotOpened {
                                path: None,
                                reason: FileRefusal::WorkspaceUnavailable {
                                    problem: problem.clone(),
                                },
                            });
                        }
                    };
                    let preferred = Some((active.workspace.id.clone(), root.clone()));
                    (root.join(path), preferred, candidates)
                }
            }
        };
        let shown = joined.display().to_string();
        let pref_ref = preferred.as_ref().map(|(id, p)| (id.as_str(), p.as_path()));
        Ok(
            match self.read_in(&joined, as_text, pref_ref, &candidates, is_absolute) {
                Ok(loaded) => OpenFile::Opened {
                    file: OpenedFile {
                        workspace_id: loaded.workspace_id,
                        path: shown,
                        target: loaded.target,
                        in_workspace: loaded.in_workspace,
                        version: version(&loaded.bytes),
                        content: loaded.content,
                    },
                },
                Err(reason) => OpenFile::NotOpened {
                    path: Some(shown),
                    reason,
                },
            },
        )
    }

    /// 查询 `workspace_id` 所属 Project 内全部 `Available` 且未移除的 Workspace 根目录。
    fn available_project_roots_for(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<(String, PathBuf)>, String> {
        let project_id = CoreStore::lock(self.workbench.store())?
            .registered_workspace(workspace_id)
            .map_err(|e| format!("读取 Workspace 失败：{e}"))?
            .map(|(ws, _)| ws.project_id);
        let Some(project_id) = project_id else {
            return Ok(Vec::new());
        };
        let workspaces = self.workbench.list_project_workspaces(&project_id)?;
        Ok(workspaces
            .into_iter()
            .filter(|w| matches!(w.directory, DirectoryState::Available { .. }))
            .map(|w| (w.workspace.id, PathBuf::from(w.workspace.root_path)))
            .collect())
    }

    /// 解析、按禁区判断、读取并分类；返回归属 Workspace ID、真实路径、相对路径、字节与分类结果。
    fn read_in(
        &self,
        joined: &Path,
        as_text: bool,
        preferred: Option<(&str, &Path)>,
        candidates: &[(String, PathBuf)],
        prefer_longest: bool,
    ) -> Result<LoadedFile, FileRefusal> {
        let real = joined.canonicalize().map_err(|e| unreadable(&e))?;
        let target = self.allowed(&real)?;
        let bytes = read_file(&real)?;
        let (workspace_id, in_workspace) =
            match match_workspace(&real, preferred, candidates, prefer_longest) {
                Some((id, rel)) => (Some(id), Some(rel)),
                None => (None, None),
            };
        let content = classify(&bytes, as_text).into_content(in_workspace.is_some());
        Ok(LoadedFile {
            workspace_id,
            target,
            in_workspace,
            bytes,
            content,
        })
    }

    /// 真实路径可以读取时返回它的文本形式：不在控制数据中，且是有效的 UTF-8。
    fn allowed(&self, real: &Path) -> Result<String, FileRefusal> {
        if self.workbench.protected().holds(real) {
            return Err(FileRefusal::ControlData);
        }
        real.to_str()
            .map(str::to_owned)
            .ok_or(FileRefusal::InvalidPath)
    }

    /// 保存一个编辑缓冲（见模块说明）。只有返回 `Saved` 时写入了内容。写入前登记意图、之后记录实际结果
    /// （票 51、票 146）；显式给出 `request.workspace_id` 时经 `begin_publication_for` 绑定目标根并在
    /// `file_save` 记录其 `workspace_id`。登记失败时不写入。`Err` 只表示核心库读取失败。
    pub fn save(&self, request: &SaveFile) -> Result<SaveOutcome, String> {
        let publication = match request.workspace_id.as_deref() {
            Some(workspace_id) => self
                .workbench
                .begin_publication_for(workspace_id, &self.writes)?,
            None => self.workbench.begin_publication(&self.writes)?,
        };
        let (workspace, _publication) = match publication {
            Ok(writable) => writable,
            Err(reason) => return Ok(SaveOutcome::Refused { reason }),
        };
        let root = Path::new(&workspace.root_path);
        // 记下实际写入的真实路径与所属 Workspace：只有按 `path` 解析仍是 `target` 时才写入。
        let attempt = Attempt {
            workspace_id: &workspace.id,
            kind: SaveKind::Save,
            path: &request.target,
            base: Some(&request.base),
            decision: request.decision.as_deref(),
        };
        Ok(self
            .recorded(attempt, || {
                let outcome = self.save_in(root, request);
                let written = match &outcome {
                    SaveOutcome::Saved { version } => Some(version.sha256.clone()),
                    _ => None,
                };
                (outcome, written)
            })
            .unwrap_or_else(|detail| SaveOutcome::Refused {
                reason: FileRefusal::NotRecorded { detail },
            }))
    }

    /// 登记一次保存的意图，执行 `act`，再记录它交回的结果与写入的版本。登记失败时不执行 `act`，返回原因。
    /// 结果没能记下只报告：写入已经发生，交回真实结果；记录里这次保存保持「结果未知」。
    fn recorded<T: serde::Serialize>(
        &self,
        attempt: Attempt<'_>,
        act: impl FnOnce() -> (T, Option<String>),
    ) -> Result<T, String> {
        let store = self.workbench.store();
        let id = CoreStore::lock(store)?
            .begin_save(
                Some(attempt.workspace_id),
                attempt.kind,
                attempt.path,
                attempt.base,
                attempt.decision,
            )
            .map_err(|e| format!("没能登记这次保存：{e}"))?;
        let (outcome, written) = act();
        let json = serde_json::to_string(&outcome).expect("保存结果可序列化");
        let ended = CoreStore::lock(store).and_then(|mut s| {
            s.end_save(id, &json, written.as_deref())
                .map_err(|e| e.to_string())
        });
        if let Err(e) = ended {
            eprintln!("[durio] 保存记录 {id} 的结果没有记下（结果未知）：{e}");
        }
        Ok(outcome)
    }

    fn save_in(&self, root: &Path, request: &SaveFile) -> SaveOutcome {
        match self.verified(root, request) {
            Ok((real, encoding)) => write(&real, &encode(&request.text, encoding, request.eol)),
            Err(outcome) => outcome,
        }
    }

    /// 写入前的核对：仍指向打开时的文件、在当前 Workspace 内、磁盘内容仍是缓冲依据的版本、此刻仍可编辑。
    /// 通过时返回真实路径与原文件的编码；否则是不写入的结果。
    fn verified(
        &self,
        root: &Path,
        request: &SaveFile,
    ) -> Result<(PathBuf, TextEncoding), SaveOutcome> {
        let real = self.current_target(request)?;
        if real.strip_prefix(root).is_err() {
            return Err(SaveOutcome::ReadOnly {
                reason: ReadOnly::OutsideWorkspace,
            });
        }
        let bytes = read_file(&real).map_err(|reason| SaveOutcome::Refused { reason })?;
        let current = version(&bytes);
        if current.sha256 != request.base {
            return Err(SaveOutcome::Conflict {
                conflict: SaveConflict::Changed { current },
            });
        }
        let encoding =
            editable_encoding(&bytes).map_err(|reason| SaveOutcome::ReadOnly { reason })?;
        Ok((real, encoding))
    }

    /// 按请求的路径重新解析：仍是打开时的那个文件、且不在控制数据中时返回真实路径。
    fn current_target(&self, request: &SaveFile) -> Result<PathBuf, SaveOutcome> {
        self.resolve(&request.path, &request.target)
    }

    /// 按 `path` 重新解析，核对它仍指向 `target` 且不在控制数据中。
    fn resolve(&self, path: &str, target: &str) -> Result<PathBuf, SaveOutcome> {
        let refused = |reason| SaveOutcome::Refused { reason };
        let path = Path::new(path);
        if !path.is_absolute() {
            return Err(refused(FileRefusal::InvalidPath));
        }
        let real = path.canonicalize().map_err(|e| match unreadable(&e) {
            FileRefusal::Unreadable {
                problem: FileProblem::Missing { .. },
            } => SaveOutcome::Conflict {
                conflict: SaveConflict::Deleted,
            },
            reason => refused(reason),
        })?;
        let now = self.allowed(&real).map_err(refused)?;
        if now != target {
            return Err(SaveOutcome::Conflict {
                conflict: SaveConflict::Retargeted { now },
            });
        }
        Ok(real)
    }

    /// 打开的文件此刻在磁盘上的状态（票 51）：按 `path` 重新解析并读取，与打开时的 `target` 比较。
    /// 只读取，不写入；不判断变化来自谁。
    pub fn check(&self, file: &CheckFile) -> DiskState {
        let read = self
            .resolve(&file.path, &file.target)
            .and_then(|real| read_file(&real).map_err(|reason| SaveOutcome::Refused { reason }));
        match read {
            Ok(bytes) => DiskState::Present {
                version: version(&bytes),
            },
            Err(SaveOutcome::Conflict {
                conflict: SaveConflict::Retargeted { now },
            }) => DiskState::Retargeted { now },
            Err(SaveOutcome::Refused {
                reason:
                    FileRefusal::Unreadable {
                        problem: FileProblem::Missing { .. },
                    },
            })
            | Err(SaveOutcome::Conflict { .. }) => DiskState::Deleted,
            Err(SaveOutcome::Refused { reason }) => DiskState::Unreadable { reason },
            Err(other) => unreachable!("重新解析只交回冲突或拒绝：{other:?}"),
        }
    }

    /// 另存为（票 51、票 146）：在目标 Workspace 内新建 `request.path` 并写入缓冲，不覆盖已有文件。
    /// 写入前登记意图、写入后记录结果（含 `file_save.workspace_id`）；登记失败时不写入。`Err` 只表示核心库读取失败。
    pub fn save_as(&self, request: &SaveAs, buffers: &Buffers) -> Result<SaveAsOutcome, String> {
        let publication = match request.workspace_id.as_deref() {
            Some(workspace_id) => self
                .workbench
                .begin_publication_for(workspace_id, &self.writes)?,
            None => self.workbench.begin_publication(&self.writes)?,
        };
        let (workspace, _publication) = match publication {
            Ok(writable) => writable,
            Err(reason) => return Ok(SaveAsOutcome::Refused { reason }),
        };
        let root = Path::new(&workspace.root_path);
        let joined = root.join(&request.path);
        let target = self.new_target(root, &joined, request);
        let reservation = target
            .as_ref()
            .ok()
            .and_then(|real| buffers.reserve_save_as(real.display().to_string()));
        let recorded = target.as_ref().unwrap_or(&joined);
        let attempt = Attempt {
            workspace_id: &workspace.id,
            kind: SaveKind::SaveAs,
            path: &recorded.display().to_string(),
            base: None,
            decision: request.decision.as_deref(),
        };
        Ok(self
            .recorded(attempt, || {
                let outcome = match (target, &reservation) {
                    (Ok(real), Some(reservation)) => {
                        self.create(&workspace.id, root, &real, request, reservation)
                    }
                    (Ok(real), None) => SaveAsOutcome::Busy {
                        path: real.display().to_string(),
                    },
                    (Err(no_target), _) => no_target.outcome(),
                };
                let written = match &outcome {
                    SaveAsOutcome::Saved { file } => Some(file.version.sha256.clone()),
                    _ => None,
                };
                (outcome, written)
            })
            .unwrap_or_else(|detail| SaveAsOutcome::Refused {
                reason: FileRefusal::NotRecorded { detail },
            }))
    }

    /// 新建已经解析并保护的目标，再按打开规则读回。
    fn create(
        &self,
        workspace_id: &str,
        root: &Path,
        real: &Path,
        request: &SaveAs,
        reservation: &EditorSaveAs<'_>,
    ) -> SaveAsOutcome {
        let shown = real.display().to_string();
        match write_new(
            real,
            &encode(&request.text, request.encoding, request.eol),
            reservation,
            #[cfg(test)]
            self.save_as_created.get(),
        ) {
            Ok(NewFile::Written) => {}
            Ok(NewFile::Busy) => return SaveAsOutcome::Busy { path: shown },
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return SaveAsOutcome::Exists { path: shown };
            }
            Err(e) => {
                return SaveAsOutcome::WriteFailed {
                    problem: problem(&e),
                };
            }
        }
        match self.read_in(real, false, Some((workspace_id, root)), &[], false) {
            Ok(loaded) => SaveAsOutcome::Saved {
                file: OpenedFile {
                    workspace_id: loaded.workspace_id,
                    path: shown,
                    target: loaded.target,
                    in_workspace: loaded.in_workspace,
                    version: version(&loaded.bytes),
                    content: loaded.content,
                },
            },
            Err(reason) => SaveAsOutcome::Refused { reason },
        }
    }

    /// 另存的目标：上级目录必须已存在；不在控制数据中，且在 Workspace 内。是否已存在由新建时判断。
    fn new_target(
        &self,
        root: &Path,
        joined: &Path,
        request: &SaveAs,
    ) -> Result<PathBuf, NoTarget> {
        let refused = NoTarget::Refused;
        let (Some(parent), Some(name)) = (joined.parent(), joined.file_name()) else {
            return Err(refused(FileRefusal::InvalidPath));
        };
        if request.path.is_empty() {
            return Err(refused(FileRefusal::InvalidPath));
        }
        let real = parent
            .canonicalize()
            .map_err(|e| refused(unreadable(&e)))?
            .join(name);
        if self.workbench.protected().holds(&real) {
            return Err(refused(FileRefusal::ControlData));
        }
        if real.strip_prefix(root).is_err() {
            return Err(NoTarget::Outside(real.display().to_string()));
        }
        Ok(real)
    }

    /// 让系统用默认应用打开 `path`，或在访达中显示它（`reveal`）。控制数据中的文件不打开也不显示。
    pub fn show(&self, path: &str, reveal: bool) -> Result<(), String> {
        let path = Path::new(path);
        if !path.is_absolute() {
            return Err(format!("不是绝对路径：{}", path.display()));
        }
        let real = path
            .canonicalize()
            .map_err(|e| format!("找不到 {}：{e}", path.display()))?;
        if self.workbench.protected().holds(&real) {
            return Err("durio 不打开、也不在访达中显示应用数据区或系统凭证库中的文件".to_owned());
        }
        durio_platform::current()
            .open_externally(&real, reveal)
            .map_err(|e| format!("无法交给系统打开 {}：{e}", real.display()))
    }
}

/// 将真实路径归属到项目内活动的 `Available` Workspace：
/// - 相对路径打开时优先匹配调用方指定的 `preferred` 根；
/// - 绝对路径或经链接跨根时取最长前缀匹配的同项目根（相同时优先 `preferred`）；
/// - 不落在任何活动根内则返回 `None`（`ReadOnly::OutsideWorkspace`）。
fn match_workspace(
    real: &Path,
    preferred: Option<(&str, &Path)>,
    candidates: &[(String, PathBuf)],
    prefer_longest: bool,
) -> Option<(String, String)> {
    let strip = |root: &Path| {
        real.strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .map(str::to_owned)
    };
    if !prefer_longest
        && let Some((id, root)) = preferred
        && let Some(rel) = strip(root)
    {
        return Some((id.to_owned(), rel));
    }
    let preferred_id = preferred.map(|(id, _)| id);
    let mut best: Option<(usize, bool, String, String)> = None;
    let mut consider = |id: &str, root: &Path| {
        let Some(rel) = strip(root) else { return };
        let depth = root.components().count();
        let is_pref = preferred_id == Some(id);
        let better = match &best {
            None => true,
            Some((best_depth, best_pref, _, _)) => {
                depth > *best_depth || (depth == *best_depth && is_pref && !*best_pref)
            }
        };
        if better {
            best = Some((depth, is_pref, id.to_owned(), rel));
        }
    };
    if let Some((id, root)) = preferred {
        consider(id, root);
    }
    for (id, root) in candidates {
        consider(id, root);
    }
    best.map(|(_, _, id, rel)| (id, rel))
}

fn unavailable_project_reason(project: &durio_protocol::app::ProjectView) -> FileRefusal {
    let primary = project
        .active_workspace
        .as_ref()
        .or_else(|| project.workspaces.first());
    match primary.map(|w| &w.directory) {
        Some(DirectoryState::Unavailable { problem }) => FileRefusal::WorkspaceUnavailable {
            problem: problem.clone(),
        },
        _ => FileRefusal::NoWorkspace,
    }
}

/// 读取普通文件的全部内容；不是普通文件或超过打开上限时不读取。
fn read_file(real: &Path) -> Result<Vec<u8>, FileRefusal> {
    let metadata = std::fs::metadata(real).map_err(|e| unreadable(&e))?;
    if !metadata.is_file() {
        return Err(FileRefusal::NotAFile);
    }
    if metadata.len() > OPEN_BYTES {
        return Err(FileRefusal::TooLarge {
            size: metadata.len(),
            limit: OPEN_BYTES,
        });
    }
    std::fs::read(real).map_err(|e| unreadable(&e))
}

/// 此刻的内容能否按原编码编辑；不能时是只读原因。
pub(crate) fn editable_encoding(bytes: &[u8]) -> Result<TextEncoding, ReadOnly> {
    match classify(bytes, false) {
        Classified::Text {
            access: Access::Editable(encoding),
            ..
        } => Ok(encoding),
        Classified::Text {
            access: Access::ReadOnly { reason, .. },
            ..
        } => Err(reason),
        Classified::Image { .. } | Classified::Binary => Err(ReadOnly::Binary),
    }
}

/// 写入并报告结果；失败时重新读取磁盘，交回此刻的版本。
fn write(real: &Path, encoded: &[u8]) -> SaveOutcome {
    match write_in_place(real, encoded) {
        Ok(()) => SaveOutcome::Saved {
            version: version(encoded),
        },
        Err(e) => SaveOutcome::WriteFailed {
            problem: problem(&e),
            disk: std::fs::read(real).ok().map(|bytes| version(&bytes)),
        },
    }
}

/// 原地写入：截断后写入全部内容并落盘。不改变文件对象、权限与链接；中途失败可能留下部分内容。
fn write_in_place(real: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(real)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// 新建文件并写入全部内容后落盘；目标已存在时失败（`AlreadyExists`），不覆盖。
fn write_new(
    real: &Path,
    bytes: &[u8],
    reservation: &EditorSaveAs<'_>,
    #[cfg(test)] created: Option<&SaveAsCreated>,
) -> io::Result<NewFile> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(real)?;
    #[cfg(test)]
    if let Some(created) = created {
        created(real);
    }
    let opened = rustix::fs::fstat(&file)?;
    // 缺失的叶名可能是同一目标的别名。以刚创建的对象确认，冲突时只清理仍完好的空占位。
    if reservation.conflicts_after_create(&opened) {
        remove_empty_target(real, &opened)?;
        return Ok(NewFile::Busy);
    }
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(NewFile::Written)
}

fn remove_empty_target(real: &Path, opened: &rustix::fs::Stat) -> io::Result<()> {
    let current = rustix::fs::lstat(real)?;
    if opened.st_size != 0 || require_version(opened, Some(&current)).is_err() {
        return Err(io::Error::other("另存的空文件已变化，已保留磁盘上的内容"));
    }
    std::fs::remove_file(real)
}

enum NewFile {
    Written,
    Busy,
}

/// 另存的目标不能用：拒绝的原因，或不在 Workspace 内的真实路径。
enum NoTarget {
    Refused(FileRefusal),
    Outside(String),
}

impl NoTarget {
    fn outcome(self) -> SaveAsOutcome {
        match self {
            Self::Refused(reason) => SaveAsOutcome::Refused { reason },
            Self::Outside(path) => SaveAsOutcome::OutsideWorkspace { path },
        }
    }
}

/// 一次保存的登记内容。
struct Attempt<'a> {
    workspace_id: &'a str,
    kind: SaveKind,
    path: &'a str,
    base: Option<&'a str>,
    decision: Option<&'a str>,
}

pub(crate) fn version(bytes: &[u8]) -> FileVersion {
    FileVersion {
        sha256: hex(&Sha256::digest(bytes)),
        size: bytes.len() as u64,
    }
}

pub(crate) fn unreadable(error: &io::Error) -> FileRefusal {
    FileRefusal::Unreadable {
        problem: problem(error),
    }
}

/// 文件内容按工作台规则的分类。
#[derive(Debug)]
enum Classified {
    Image { mime: &'static str, data: String },
    Binary,
    Text { text: String, access: Access },
}

/// 文本能否编辑：可编辑的文本一定有可靠的编码。
#[derive(Debug)]
enum Access {
    Editable(TextEncoding),
    ReadOnly {
        encoding: Option<TextEncoding>,
        reason: ReadOnly,
    },
}

impl Classified {
    /// 交给编辑器的内容；不在当前 Workspace 内的可编辑文本改为只读。
    fn into_content(self, in_workspace: bool) -> FileContent {
        let (text, access) = match self {
            Classified::Image { mime, data } => {
                return FileContent::Image {
                    mime: mime.to_owned(),
                    data,
                };
            }
            Classified::Binary => return FileContent::Binary,
            Classified::Text { text, access } => (text, access),
        };
        let (encoding, read_only) = match access {
            Access::Editable(encoding) if in_workspace => (Some(encoding), None),
            Access::Editable(encoding) => (Some(encoding), Some(ReadOnly::OutsideWorkspace)),
            Access::ReadOnly { encoding, reason } => (encoding, Some(reason)),
        };
        let (eol, mixed_eol) = line_endings(&text);
        FileContent::Text {
            text,
            encoding,
            eol,
            mixed_eol,
            read_only,
        }
    }
}

/// 分类：图片（不超过可编辑上限）→ 带 BOM 的文本 → 含 NUL 的二进制 → UTF-8 文本 → 不能可靠解码的文本。
/// `as_text` 时不做图片预览，二进制以有损文本只读显示。
fn classify(bytes: &[u8], as_text: bool) -> Classified {
    if let Some(mime) = image(bytes).filter(|_| !as_text && bytes.len() as u64 <= EDIT_BYTES) {
        return Classified::Image {
            mime,
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        };
    }
    let read_only = |reason| Classified::Text {
        text: String::from_utf8_lossy(bytes).into_owned(),
        access: Access::ReadOnly {
            encoding: None,
            reason,
        },
    };
    match decode(bytes) {
        Decoded::Text(encoding, text) => {
            let access = match large(bytes.len() as u64, &text) {
                None => Access::Editable(encoding),
                Some(limit) => Access::ReadOnly {
                    encoding: Some(encoding),
                    reason: ReadOnly::Large { limit },
                },
            };
            Classified::Text { text, access }
        }
        Decoded::Binary if !as_text => Classified::Binary,
        Decoded::Binary => read_only(ReadOnly::Binary),
        Decoded::Undecodable => read_only(ReadOnly::Undecodable),
    }
}

/// 按文件头识别可内嵌预览的图片格式。
fn image(bytes: &[u8]) -> Option<&'static str> {
    const SIGNATURES: [(&[u8], &str); 4] = [
        (b"\x89PNG\r\n\x1a\n", "image/png"),
        (b"\xFF\xD8\xFF", "image/jpeg"),
        (b"GIF87a", "image/gif"),
        (b"GIF89a", "image/gif"),
    ];
    let webp = bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP";
    SIGNATURES
        .iter()
        .find(|(signature, _)| bytes.starts_with(signature))
        .map(|(_, mime)| *mime)
        .or(webp.then_some("image/webp"))
}

/// 按编码规则解码的结果；全局搜索（票 52）按同一规则决定哪些文件是文本。
pub(crate) enum Decoded {
    Text(TextEncoding, String),
    Binary,
    Undecodable,
}

pub(crate) fn decode(bytes: &[u8]) -> Decoded {
    let decoded = if let Some(rest) = bytes.strip_prefix(UTF8_BOM) {
        String::from_utf8(rest.to_vec())
            .ok()
            .map(|text| (TextEncoding::Utf8Bom, text))
    } else if let Some(rest) = bytes.strip_prefix(UTF16_LE_BOM) {
        from_utf16(rest, u16::from_le_bytes).map(|text| (TextEncoding::Utf16LeBom, text))
    } else if let Some(rest) = bytes.strip_prefix(UTF16_BE_BOM) {
        from_utf16(rest, u16::from_be_bytes).map(|text| (TextEncoding::Utf16BeBom, text))
    } else if bytes.contains(&0) {
        return Decoded::Binary;
    } else {
        std::str::from_utf8(bytes)
            .ok()
            .map(|text| (TextEncoding::Utf8, text.to_owned()))
    };
    decoded.map_or(Decoded::Undecodable, |(encoding, text)| {
        Decoded::Text(encoding, text)
    })
}

/// 严格解码 UTF-16：字节数为奇数或有不成对的代理项时失败。
fn from_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    char::decode_utf16(pairs.iter().map(|pair| unit(*pair)))
        .collect::<Result<String, _>>()
        .ok()
}

/// 超过哪一项可编辑上限；都不超过为 None。
fn large(size: u64, text: &str) -> Option<LargeLimit> {
    if size > EDIT_BYTES {
        return Some(LargeLimit::Bytes);
    }
    if text.lines().count() > EDIT_LINES {
        return Some(LargeLimit::Lines);
    }
    text.lines()
        .any(|line| line.chars().count() > EDIT_LINE_CHARS)
        .then_some(LargeLimit::LineLength)
}

/// 原文件以哪种行尾为主（CRLF 多于单独的 LF 时为 CRLF），以及是否混用（含单独的 CR）。
pub(crate) fn line_endings(text: &str) -> (LineEnding, bool) {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    let cr = text.matches('\r').count() - crlf;
    let eol = if crlf > lf {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    };
    (eol, cr > 0 || (crlf > 0 && lf > 0))
}

/// 按原编码与 BOM 写回字节，完整保留文本中每一行原有的行尾字节（含混合 LF／CRLF 与非 BMP 字符；票 157）。
/// 全局替换绝不走会统一全文件行尾的常规保存 [`encode`] 路径。
pub(crate) fn encode_preserving_eol(text: &str, encoding: TextEncoding) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf8Bom => [UTF8_BOM, text.as_bytes()].concat(),
        TextEncoding::Utf16LeBom => utf16(UTF16_LE_BOM, text, u16::to_le_bytes),
        TextEncoding::Utf16BeBom => utf16(UTF16_BE_BOM, text, u16::to_be_bytes),
    }
}

/// 写入的字节：各种换行统一为 `eol`，按原编码编码并带回原有的 BOM。
fn encode(text: &str, encoding: TextEncoding, eol: LineEnding) -> Vec<u8> {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = match eol {
        LineEnding::Lf => unified,
        LineEnding::Crlf => unified.replace('\n', "\r\n"),
    };
    encode_preserving_eol(&text, encoding)
}

fn utf16(bom: &[u8], text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    bom.iter()
        .copied()
        .chain(text.encode_utf16().flat_map(unit))
        .collect()
}

#[cfg(test)]
mod tests;
