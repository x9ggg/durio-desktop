//! 文件树、用户文件操作、快速打开与全局搜索：在临时目录、合成主目录与临时应用数据区上，经宿主入口
//! [`ProjectFiles`] 操作当前 Workspace，核对返回的事实与磁盘上实际留下的内容。废纸篓换成测试目录。

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    EntryKind, FileMatches, FileOperation, FileOperationOutcome, FileProblem, FileRefusal,
    ListDirectory, ListFiles, OpenWorkspace, SearchLimit, SearchOutcome, SearchQuery, SearchStats,
    TextMatch, TreeEntry,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::CoreStore;
use crate::workspace::{ProtectedDirs, Workbench};

struct Fx {
    _base: tempfile::TempDir,
    _area: Arc<AppDataArea>,
    home: PathBuf,
    /// 与 Workspace 并列、在它之外的目录。
    outside: PathBuf,
    /// 当前 Workspace 的根目录（真实路径）。
    ws: PathBuf,
    /// 测试用的废纸篓：删除的项移到这里。
    trash: PathBuf,
    trash_fails: Arc<AtomicBool>,
    workbench: Arc<Workbench>,
    files: ProjectFiles,
}

/// 还没有打开任何文件夹的宿主。
fn bare() -> Fx {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join("Library").join("Keychains")).unwrap();
    let data = root.join("apps").join("durio-data");
    std::fs::create_dir_all(&data).unwrap();
    let ws = root.join("projects").join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let outside = root.join("projects").join("elsewhere");
    std::fs::create_dir_all(&outside).unwrap();
    let trash = root.join("trash");
    std::fs::create_dir_all(&trash).unwrap();
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Arc::new(Workbench::new(
        store,
        ProtectedDirs::new(&home, area.root()),
    ));
    let trash_fails = Arc::new(AtomicBool::new(false));
    let (into, fails) = (trash.clone(), trash_fails.clone());
    let move_to_trash: Trash = Box::new(move |path: &Path| {
        if fails.load(Ordering::SeqCst) {
            return Err(std::io::Error::from_raw_os_error(libc::EACCES));
        }
        std::fs::rename(path, into.join(path.file_name().unwrap()))
    });
    Fx {
        _base: base,
        _area: area,
        home,
        outside,
        ws,
        trash,
        trash_fails,
        files: ProjectFiles::new(workbench.clone(), WriteCoordinator::new(), move_to_trash),
        workbench,
    }
}

/// 已打开 `ws` 为当前 Workspace 的宿主。
async fn fx() -> Fx {
    let fx = bare();
    let ws = fx.ws.clone();
    let opened = fx.workbench.open(async move { Ok(Some(ws)) }).await;
    assert!(
        matches!(opened, OpenWorkspace::Opened { .. }),
        "the workspace folder opens: {opened:?}"
    );
    fx
}

impl Fx {
    /// 在 Workspace 内写入 `rel`（含上级目录），返回其绝对路径。
    fn put(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.ws.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let path = self.ws.join(rel);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn listed(&self, path: &str) -> (Vec<TreeEntry>, u64, u64) {
        match self.files.list_directory(path).unwrap() {
            ListDirectory::Listed {
                path: listed,
                entries,
                total,
                unnamed,
            } => {
                assert_eq!(listed, path);
                (entries, total, unnamed)
            }
            other => panic!("expected {path:?} to be listed: {other:?}"),
        }
    }

    fn not_listed(&self, path: &str) -> FileRefusal {
        match self.files.list_directory(path).unwrap() {
            ListDirectory::NotListed { reason, .. } => reason,
            other => panic!("expected {path:?} not to be listed: {other:?}"),
        }
    }

    /// 列出时看到的 `rel` 的对象。
    fn object(&self, rel: &str) -> String {
        let (parent, name) = rel.rsplit_once('/').unwrap_or(("", rel));
        self.listed(parent)
            .0
            .into_iter()
            .find(|e| e.name == name)
            .unwrap_or_else(|| panic!("{rel} is listed"))
            .object
    }

    fn perform(&self, operation: FileOperation) -> FileOperationOutcome {
        self.files.perform(&operation).unwrap()
    }

    fn rename(&self, rel: &str, name: &str) -> FileOperationOutcome {
        self.perform(FileOperation::Rename {
            path: rel.to_owned(),
            object: self.object(rel),
            name: name.to_owned(),
        })
    }

    fn delete(&self, rel: &str) -> FileOperationOutcome {
        self.perform(FileOperation::Delete {
            path: rel.to_owned(),
            object: self.object(rel),
        })
    }

    fn files_listed(&self, limit: usize) -> (Vec<String>, bool, Vec<(String, FileProblem)>) {
        match self.files.list_files_up_to(limit).unwrap() {
            ListFiles::Listed {
                files,
                truncated,
                unreadable,
                ..
            } => (
                files.into_iter().map(|f| f.path).collect(),
                truncated,
                unreadable
                    .into_iter()
                    .map(|u| (u.path, u.problem))
                    .collect(),
            ),
            other => panic!("expected the files to be listed: {other:?}"),
        }
    }

    fn search(&self, query: SearchQuery) -> (Vec<FileMatches>, SearchStats) {
        self.search_within(query, SEARCH_LIMITS)
    }

    fn search_within(&self, query: SearchQuery, limits: Limits) -> (Vec<FileMatches>, SearchStats) {
        match self.files.search_within(&query, limits).unwrap() {
            SearchOutcome::Searched { files, stats } => (files, stats),
            other => panic!("expected a search to run: {other:?}"),
        }
    }

    fn inject(&self, sql: &str) {
        CoreStore::lock(self.workbench.store())
            .unwrap()
            .inject_failure_for_test(sql);
    }

    fn operations(&self) -> Vec<(String, FileOperation, Option<FileOperationOutcome>)> {
        CoreStore::lock(self.workbench.store())
            .unwrap()
            .file_operations_for_test()
    }

    fn shown(&self, rel: &str) -> String {
        self.ws.join(rel).display().to_string()
    }
}

fn query(text: &str) -> SearchQuery {
    SearchQuery {
        scope: None,
        text: text.to_owned(),
        case_sensitive: false,
        whole_word: false,
        regex: false,
        include: vec![],
        exclude: vec![],
        include_ignored: false,
    }
}

fn names(entries: &[TreeEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

fn ignored(entries: &[TreeEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter(|e| e.ignored)
        .map(|e| e.name.as_str())
        .collect()
}

fn paths(files: &[FileMatches]) -> Vec<&str> {
    files.iter().map(|f| f.path.as_str()).collect()
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn done(path: &str, absolute: String, previous: Option<String>) -> FileOperationOutcome {
    FileOperationOutcome::Done {
        path: path.to_owned(),
        absolute,
        previous,
    }
}

fn refused(reason: FileRefusal) -> FileOperationOutcome {
    FileOperationOutcome::Refused { reason }
}

// —— 文件树 ——

#[tokio::test]
async fn the_tree_lists_one_level_with_folders_first_in_natural_order_showing_dotfiles_but_not_git()
{
    let fx = fx().await;
    for rel in [
        "b10.txt",
        "b2.txt",
        "0.txt",
        "A.txt",
        ".env",
        ".gitignore",
        ".git/HEAD",
    ] {
        fx.put(rel, b"x");
    }
    fx.put("src/main.ts", b"x");
    fx.dir("Lib");
    fx.dir("img9");
    fx.dir("img10");
    symlink(&fx.outside, fx.ws.join("out")).unwrap();

    let (entries, total, unnamed) = fx.listed("");

    assert_eq!(
        names(&entries),
        [
            "img9",
            "img10",
            "Lib",
            "src",
            ".env",
            ".gitignore",
            "0.txt",
            "A.txt",
            "b2.txt",
            "b10.txt",
            "out"
        ]
    );
    assert_eq!((total, unnamed), (11, 0));
    let kind = |name: &str| entries.iter().find(|e| e.name == name).unwrap().kind;
    assert_eq!(kind("src"), EntryKind::Directory);
    assert_eq!(kind("A.txt"), EntryKind::File);
    assert_eq!(
        kind("out"),
        EntryKind::Link,
        "a link is listed as itself, not as the folder it points to"
    );
    let src = entries.iter().find(|e| e.name == "src").unwrap();
    assert_eq!(src.path, "src");
    let (inner, ..) = fx.listed("src");
    assert_eq!(inner[0].path, "src/main.ts");
    assert!(ignored(&entries).is_empty(), "{entries:?}");
}

#[tokio::test]
async fn ignored_entries_are_listed_but_marked_and_rules_apply_inside_folders() {
    let fx = fx().await;
    fx.put(".gitignore", b"dist/\n*.log\n");
    fx.put("dist/bundle.js", b"x");
    fx.put("debug.log", b"x");
    fx.put("keep.txt", b"x");
    fx.put("node_modules/pkg/index.js", b"x");
    fx.put("src/.gitignore", b"gen/\n");
    fx.put("src/gen/out.ts", b"x");
    fx.put("other/gen/kept.ts", b"x");
    fx.put("src/app.ts", b"x");
    fx.put("src/trace.log", b"x");

    let (root, ..) = fx.listed("");
    let (src, ..) = fx.listed("src");
    let (dist, ..) = fx.listed("dist");

    assert_eq!(
        ignored(&root),
        ["dist", "node_modules", "debug.log"],
        "without a Git repository the .gitignore rules still apply, and node_modules is excluded by default"
    );
    assert_eq!(ignored(&src), ["gen", "trace.log"]);
    assert_eq!(
        ignored(&dist),
        ["bundle.js"],
        "everything under an ignored folder is ignored"
    );
}

#[tokio::test]
async fn a_folder_over_the_per_level_limit_lists_its_first_entries_and_says_how_many_there_are() {
    let fx = fx().await;
    for i in 0..2_005 {
        fx.put(&format!("many/f{i}.txt"), b"");
    }

    let (entries, total, _) = fx.listed("many");

    assert_eq!(entries.len(), 2_000);
    assert_eq!(total, 2_005);
    assert_eq!(entries[0].name, "f0.txt");
    assert_eq!(entries[1_999].name, "f1999.txt");
}

#[tokio::test]
async fn listing_refuses_paths_that_leave_the_workspace_or_are_not_readable_folders() {
    let fx = fx().await;
    fx.put("a.txt", b"x");
    fx.dir("locked");
    symlink(&fx.outside, fx.ws.join("out")).unwrap();

    for path in ["../elsewhere", "/etc", "a/../..", "out", "./a"] {
        assert_eq!(
            fx.not_listed(path),
            FileRefusal::InvalidPath,
            "{path} is not a folder of the workspace"
        );
    }
    assert_eq!(fx.not_listed("a.txt"), FileRefusal::NotAFile);
    assert!(matches!(
        fx.not_listed("missing"),
        FileRefusal::Unreadable {
            problem: FileProblem::Missing { .. }
        }
    ));
    set_mode(&fx.ws.join("locked"), 0o000);
    let locked = fx.not_listed("locked");
    set_mode(&fx.ws.join("locked"), 0o755);
    assert!(
        matches!(
            locked,
            FileRefusal::Unreadable {
                problem: FileProblem::PermissionDenied { .. }
            }
        ),
        "{locked:?}"
    );
}

#[tokio::test]
async fn without_a_usable_workspace_nothing_is_listed_searched_or_changed() {
    let none = bare();
    assert_eq!(none.not_listed(""), FileRefusal::NoWorkspace);

    let fx = fx().await;
    std::fs::rename(&fx.ws, fx.outside.join("moved")).unwrap();
    std::fs::create_dir(&fx.ws).unwrap();
    assert!(matches!(
        fx.not_listed(""),
        FileRefusal::WorkspaceUnavailable { .. }
    ));
    assert!(matches!(
        fx.files.list_files().unwrap(),
        ListFiles::NotListed {
            reason: FileRefusal::WorkspaceUnavailable { .. }
        }
    ));
    assert!(matches!(
        fx.files.search(&query("x")).unwrap(),
        SearchOutcome::Refused {
            reason: FileRefusal::WorkspaceUnavailable { .. }
        }
    ));
    assert!(matches!(
        fx.perform(FileOperation::CreateFile {
            parent: String::new(),
            name: "new.txt".to_owned()
        }),
        FileOperationOutcome::Refused {
            reason: FileRefusal::WorkspaceUnavailable { .. }
        }
    ));
    assert!(!fx.ws.join("new.txt").exists());
}

// —— 用户文件操作 ——

#[tokio::test]
async fn creating_a_file_or_folder_never_replaces_what_is_already_there() {
    let fx = fx().await;
    fx.put("taken.txt", b"keep me");
    fx.dir("src");

    let file = fx.perform(FileOperation::CreateFile {
        parent: "src".to_owned(),
        name: "new.ts".to_owned(),
    });
    let folder = fx.perform(FileOperation::CreateDirectory {
        parent: String::new(),
        name: "docs".to_owned(),
    });
    let again = fx.perform(FileOperation::CreateFile {
        parent: String::new(),
        name: "taken.txt".to_owned(),
    });
    let over_folder = fx.perform(FileOperation::CreateFile {
        parent: String::new(),
        name: "src".to_owned(),
    });
    let folder_again = fx.perform(FileOperation::CreateDirectory {
        parent: String::new(),
        name: "taken.txt".to_owned(),
    });

    assert_eq!(file, done("src/new.ts", fx.shown("src/new.ts"), None));
    assert_eq!(std::fs::read(fx.ws.join("src/new.ts")).unwrap(), b"");
    assert_eq!(folder, done("docs", fx.shown("docs"), None));
    assert!(fx.ws.join("docs").is_dir());
    for outcome in [again, folder_again] {
        assert_eq!(
            outcome,
            FileOperationOutcome::Exists {
                path: "taken.txt".to_owned()
            }
        );
    }
    assert_eq!(
        over_folder,
        FileOperationOutcome::Exists {
            path: "src".to_owned()
        }
    );
    assert_eq!(std::fs::read(fx.ws.join("taken.txt")).unwrap(), b"keep me");
    assert!(fx.ws.join("src/new.ts").exists());
}

#[tokio::test]
async fn renaming_moves_the_same_object_and_never_replaces_an_existing_name() {
    let fx = fx().await;
    fx.put("a.txt", b"mine");
    fx.put("b.txt", b"theirs");
    fx.put("dir/inner.txt", b"inner");

    let renamed = fx.rename("a.txt", "c.txt");
    let clash = fx.rename("c.txt", "b.txt");
    let folder = fx.rename("dir", "lib");

    assert_eq!(
        renamed,
        done("c.txt", fx.shown("c.txt"), Some(fx.shown("a.txt")))
    );
    assert_eq!(std::fs::read(fx.ws.join("c.txt")).unwrap(), b"mine");
    assert!(!fx.ws.join("a.txt").exists());
    assert_eq!(
        clash,
        FileOperationOutcome::Exists {
            path: "b.txt".to_owned()
        }
    );
    assert_eq!(std::fs::read(fx.ws.join("b.txt")).unwrap(), b"theirs");
    assert_eq!(std::fs::read(fx.ws.join("c.txt")).unwrap(), b"mine");
    assert_eq!(folder, done("lib", fx.shown("lib"), Some(fx.shown("dir"))));
    assert_eq!(
        std::fs::read(fx.ws.join("lib/inner.txt")).unwrap(),
        b"inner"
    );
}

#[tokio::test]
async fn deleting_moves_the_item_to_the_trash_and_a_refused_trash_leaves_it_in_place() {
    let fx = fx().await;
    fx.put("a.txt", b"a");
    fx.put("dir/inner.txt", b"inner");
    fx.put("b.txt", b"b");

    let file = fx.delete("a.txt");
    let folder = fx.delete("dir");
    fx.trash_fails.store(true, Ordering::SeqCst);
    let refused = fx.delete("b.txt");

    assert_eq!(file, done("a.txt", fx.shown("a.txt"), None));
    assert_eq!(folder, done("dir", fx.shown("dir"), None));
    assert!(!fx.ws.join("a.txt").exists() && !fx.ws.join("dir").exists());
    assert_eq!(std::fs::read(fx.trash.join("a.txt")).unwrap(), b"a");
    assert_eq!(
        std::fs::read(fx.trash.join("dir/inner.txt")).unwrap(),
        b"inner"
    );
    assert!(
        matches!(
            refused,
            FileOperationOutcome::Failed {
                problem: FileProblem::PermissionDenied { .. }
            }
        ),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(fx.ws.join("b.txt")).unwrap(), b"b");
}

#[tokio::test]
async fn an_operation_on_an_object_that_changed_since_it_was_listed_does_nothing() {
    let fx = fx().await;
    fx.put("a.txt", b"listed");
    fx.put("gone.txt", b"x");
    let listed = fx.object("a.txt");
    let gone = fx.object("gone.txt");
    // 列出之后，原路径上换成了另一个文件（另一个对象）。
    std::fs::remove_file(fx.ws.join("a.txt")).unwrap();
    fx.put("other.txt", b"placeholder");
    fx.put("a.txt", b"replaced");
    std::fs::remove_file(fx.ws.join("gone.txt")).unwrap();

    let rename = fx.perform(FileOperation::Rename {
        path: "a.txt".to_owned(),
        object: listed.clone(),
        name: "b.txt".to_owned(),
    });
    let delete = fx.perform(FileOperation::Delete {
        path: "a.txt".to_owned(),
        object: listed,
    });
    let missing = fx.perform(FileOperation::Delete {
        path: "gone.txt".to_owned(),
        object: gone,
    });

    for (outcome, path) in [(rename, "a.txt"), (delete, "a.txt"), (missing, "gone.txt")] {
        assert_eq!(
            outcome,
            FileOperationOutcome::Changed {
                path: path.to_owned()
            }
        );
    }
    assert_eq!(std::fs::read(fx.ws.join("a.txt")).unwrap(), b"replaced");
    assert!(!fx.ws.join("b.txt").exists());
    assert!(std::fs::read_dir(&fx.trash).unwrap().next().is_none());
}

#[tokio::test]
async fn names_and_paths_that_would_leave_the_folder_or_the_workspace_are_refused() {
    let fx = fx().await;
    fx.put("a.txt", b"a");
    symlink(&fx.outside, fx.ws.join("out")).unwrap();
    symlink(fx.home.join("Library/Keychains"), fx.ws.join("keys")).unwrap();
    let object = fx.object("a.txt");

    for name in ["", ".", "..", "x/y", "/abs"] {
        for operation in [
            FileOperation::CreateFile {
                parent: String::new(),
                name: name.to_owned(),
            },
            FileOperation::CreateDirectory {
                parent: String::new(),
                name: name.to_owned(),
            },
            FileOperation::Rename {
                path: "a.txt".to_owned(),
                object: object.clone(),
                name: name.to_owned(),
            },
        ] {
            assert_eq!(
                fx.perform(operation.clone()),
                refused(FileRefusal::InvalidPath),
                "{operation:?}"
            );
        }
    }
    for parent in ["..", "../elsewhere", "/tmp", "a/../.."] {
        assert_eq!(
            fx.perform(FileOperation::CreateFile {
                parent: parent.to_owned(),
                name: "x".to_owned()
            }),
            refused(FileRefusal::InvalidPath),
            "{parent}"
        );
    }
    assert_eq!(
        fx.perform(FileOperation::Delete {
            path: String::new(),
            object: String::new()
        }),
        refused(FileRefusal::InvalidPath),
        "the workspace folder itself is not deleted from the tree"
    );
    assert_eq!(
        fx.perform(FileOperation::CreateFile {
            parent: "out".to_owned(),
            name: "x".to_owned()
        }),
        FileOperationOutcome::OutsideWorkspace {
            path: fx.outside.join("x").display().to_string()
        }
    );
    assert_eq!(
        fx.perform(FileOperation::CreateFile {
            parent: "keys".to_owned(),
            name: "x".to_owned()
        }),
        refused(FileRefusal::ControlData)
    );
    assert!(!fx.outside.join("x").exists());
    assert!(!fx.home.join("Library/Keychains/x").exists());
    assert_eq!(std::fs::read(fx.ws.join("a.txt")).unwrap(), b"a");
}

#[tokio::test]
async fn every_operation_records_its_intent_and_then_its_actual_outcome() {
    let fx = fx().await;
    fx.put("b.txt", b"b");
    let workspace = fx.workbench.current().unwrap().unwrap().workspace.id;

    let created = FileOperation::CreateFile {
        parent: String::new(),
        name: "a.txt".to_owned(),
    };
    fx.perform(created.clone());
    let clash = FileOperation::Rename {
        path: "a.txt".to_owned(),
        object: fx.object("a.txt"),
        name: "b.txt".to_owned(),
    };
    let outcome = fx.perform(clash.clone());

    assert_eq!(
        fx.operations(),
        [
            (
                workspace.clone(),
                created,
                Some(done("a.txt", fx.shown("a.txt"), None))
            ),
            (workspace, clash, Some(outcome)),
        ]
    );
}

#[tokio::test]
async fn an_operation_whose_intent_cannot_be_recorded_changes_nothing() {
    let fx = fx().await;
    fx.put("a.txt", b"a");
    let object = fx.object("a.txt");
    fx.inject("DROP TABLE file_operation");

    let create = fx.perform(FileOperation::CreateFile {
        parent: String::new(),
        name: "new.txt".to_owned(),
    });
    let delete = fx.perform(FileOperation::Delete {
        path: "a.txt".to_owned(),
        object,
    });

    for outcome in [create, delete] {
        assert!(
            matches!(
                outcome,
                FileOperationOutcome::Refused {
                    reason: FileRefusal::NotRecorded { .. }
                }
            ),
            "{outcome:?}"
        );
    }
    assert!(!fx.ws.join("new.txt").exists());
    assert_eq!(std::fs::read(fx.ws.join("a.txt")).unwrap(), b"a");
}

// —— 快速打开 ——

#[tokio::test]
async fn quick_open_lists_files_by_walking_the_folder_and_follows_the_ignore_rules() {
    let fx = fx().await;
    fx.put(".gitignore", b"dist/\n");
    fx.put(".ignore", b"private/\n");
    fx.put(".git/info/exclude", b"local-only.txt\n");
    for rel in [
        "src/a.ts",
        "src/deep/b.ts",
        ".env",
        "README.md",
        "dist/x.js",
        "private/note.txt",
        "local-only.txt",
        "node_modules/m/i.js",
        ".git/HEAD",
    ] {
        fx.put(rel, b"x");
    }
    fx.dir("empty");
    symlink(fx.ws.join("README.md"), fx.ws.join("readme-link")).unwrap();

    let (files, truncated, unreadable) = fx.files_listed(FILE_LIST_LIMIT);

    assert_eq!(
        files,
        [
            ".env",
            ".gitignore",
            ".ignore",
            "README.md",
            "readme-link",
            "src/a.ts",
            "src/deep/b.ts"
        ]
    );
    assert!(!truncated);
    assert!(unreadable.is_empty());
}

#[tokio::test]
async fn quick_open_only_reports_truncation_when_another_file_exists() {
    let fx = fx().await;
    let empty = fx.files_listed(0);
    fx.put("a.txt", b"x");
    fx.put("b.txt", b"x");
    assert_eq!(
        fx.files_listed(2),
        (
            vec!["a.txt".to_owned(), "b.txt".to_owned()],
            false,
            Vec::new()
        ),
        "a complete quick-open list is not truncated"
    );
    assert_eq!(
        empty,
        (Vec::new(), false, Vec::new()),
        "an empty quick-open list is complete even with a zero limit"
    );
    assert_eq!(
        fx.files_listed(3),
        (
            vec!["a.txt".to_owned(), "b.txt".to_owned()],
            false,
            Vec::new()
        )
    );
    assert_eq!(
        fx.files_listed(1),
        (vec!["a.txt".to_owned()], true, Vec::new()),
        "an omitted file makes the quick-open list truncated"
    );
}

#[tokio::test]
async fn quick_open_reports_folders_it_cannot_read_and_stops_at_its_limit() {
    let fx = fx().await;
    for rel in ["a.txt", "b.txt", "c.txt", "locked/secret.txt"] {
        fx.put(rel, b"x");
    }
    set_mode(&fx.ws.join("locked"), 0o000);
    let (files, truncated, unreadable) = fx.files_listed(FILE_LIST_LIMIT);
    let (first, cut, _) = fx.files_listed(2);
    set_mode(&fx.ws.join("locked"), 0o755);

    assert_eq!(files, ["a.txt", "b.txt", "c.txt"]);
    assert!(!truncated);
    assert!(
        matches!(
            unreadable.as_slice(),
            [(path, FileProblem::PermissionDenied { .. })] if path == "locked"
        ),
        "{unreadable:?}"
    );
    assert_eq!(first, ["a.txt", "b.txt"]);
    assert!(cut);
}

/// 全局忽略配置影响进程级环境；只对子测试设置 HOME，不修改并发测试的环境。
#[tokio::test]
async fn workspace_traversal_does_not_use_parent_or_global_ignore_rules() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".gitconfig");
    let global = home.path().join("global-ignore");
    std::fs::write(&global, b"global-only.txt\n").unwrap();
    std::fs::write(
        &config,
        format!("[core]\nexcludesFile = {}\n", global.display()),
    )
    .unwrap();
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "project_files::tests::outside_ignore_rules_child",
            "--ignored",
        ])
        .env_clear()
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("GIT_CONFIG_GLOBAL", &config)
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("DURIO_TEST_IGNORE_HOME", home.path())
        .stdin(std::process::Stdio::null());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let child = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success(),
        "isolated ignore-rule check: Workspace traversal ignores parent and global rules; {:?}\n{}\n{}",
        child.status,
        stdout,
        String::from_utf8_lossy(&child.stderr)
    );
    assert!(
        stdout.contains("test result: ok. 1 passed; 0 failed;"),
        "the isolated helper must run once: {stdout}"
    );
}

#[tokio::test]
#[ignore = "由 workspace_traversal_does_not_use_parent_or_global_ignore_rules 在隔离 HOME 中运行"]
async fn outside_ignore_rules_child() {
    let home = std::env::var_os("DURIO_TEST_IGNORE_HOME").expect("isolated child only");
    assert_eq!(std::env::var_os("HOME"), Some(home));
    let fx = fx().await;
    std::fs::write(
        fx.ws.parent().unwrap().join(".gitignore"),
        b"parent-only.txt\n",
    )
    .unwrap();
    fx.put("parent-only.txt", b"needle\n");
    fx.put("global-only.txt", b"needle\n");
    let expected = ["global-only.txt", "parent-only.txt"];
    let (listed, ..) = fx.listed("");
    assert_eq!(
        names(&listed),
        expected,
        "Workspace traversal ignores parent and global rules"
    );
    assert!(
        ignored(&listed).is_empty(),
        "Workspace traversal ignores parent and global rules: {listed:?}"
    );
    assert_eq!(
        fx.files_listed(FILE_LIST_LIMIT).0,
        expected,
        "Workspace traversal ignores parent and global rules"
    );
    assert_eq!(
        paths(&fx.search(query("needle")).0),
        expected,
        "Workspace traversal ignores parent and global rules"
    );
}

// —— 全局搜索 ——

#[tokio::test]
async fn search_reports_each_match_with_its_line_column_and_context_grouped_by_file() {
    let fx = fx().await;
    fx.put(
        "a.txt",
        "first line\r\n中文😀 needle and Needle\nlast needle".as_bytes(),
    );
    fx.put("src/b.ts", b"const needle = 1;\n");
    fx.put("c.txt", b"nothing here\n");
    let long = format!("{}needle{}", "x".repeat(100), "y".repeat(200));
    fx.put("long.txt", long.as_bytes());

    let (files, stats) = fx.search(query("needle"));

    assert_eq!(paths(&files), ["a.txt", "long.txt", "src/b.ts"]);
    let a = &files[0];
    assert_eq!(
        a.version,
        crate::editor::version(&std::fs::read(fx.ws.join("a.txt")).unwrap())
    );
    assert_eq!(
        a.matches,
        [
            TextMatch {
                line: 2,
                // 「中文😀 」是 5 个 UTF-16 单元（😀 占两个）。
                column: 6,
                length: 6,
                before: "中文😀 ".to_owned(),
                text: "needle".to_owned(),
                after: " and Needle".to_owned(),
            },
            TextMatch {
                line: 2,
                column: 17,
                length: 6,
                before: "中文😀 needle and ".to_owned(),
                text: "Needle".to_owned(),
                after: String::new(),
            },
            TextMatch {
                line: 3,
                column: 6,
                length: 6,
                before: "last ".to_owned(),
                text: "needle".to_owned(),
                after: String::new(),
            },
        ]
    );
    let cut = &files[1].matches[0];
    assert_eq!((cut.line, cut.column), (1, 101));
    assert!(
        cut.before.chars().count() <= 40 && cut.after.chars().count() <= 80,
        "long lines are trimmed around the match: {cut:?}"
    );
    assert!(cut.before.ends_with('x') && cut.after.starts_with('y'));
    assert_eq!(stats.searched, 4);
    assert_eq!(stats.matches, 5);
    assert_eq!(stats.limit, None);
}

#[tokio::test]
async fn case_whole_word_regex_and_globs_narrow_the_matches() {
    let fx = fx().await;
    fx.put("a.ts", b"Foo foo foobar\n");
    fx.put("b.md", b"foo\n");
    fx.put("src/c.ts", b"foo 42\n");

    let count = |q: SearchQuery| fx.search(q).1.matches;
    assert_eq!(count(query("foo")), 5);
    assert_eq!(
        count(SearchQuery {
            case_sensitive: true,
            ..query("Foo")
        }),
        1
    );
    assert_eq!(
        count(SearchQuery {
            whole_word: true,
            ..query("foo")
        }),
        4
    );
    assert_eq!(
        count(SearchQuery {
            regex: true,
            ..query(r"foo \d+")
        }),
        1
    );
    assert_eq!(
        count(query("o.")),
        0,
        "without the regex option the text is literal"
    );
    let (files, _) = fx.search(SearchQuery {
        include: vec!["*.ts".to_owned()],
        exclude: vec!["src/**".to_owned()],
        ..query("foo")
    });
    assert_eq!(paths(&files), ["a.ts"]);
}

#[tokio::test]
async fn search_follows_the_ignore_rules_unless_asked_and_never_reads_git() {
    let fx = fx().await;
    fx.put(".gitignore", b"dist/\n");
    fx.put(".ignore", b"private/\n");
    fx.put(".git/info/exclude", b"local-only.txt\n");
    for rel in [
        "src/a.ts",
        "dist/b.js",
        "private/note.txt",
        "local-only.txt",
        "node_modules/m/c.js",
        ".git/config",
        ".env",
    ] {
        fx.put(rel, b"token\n");
    }

    let (default, _) = fx.search(query("token"));
    let (all, _) = fx.search(SearchQuery {
        include_ignored: true,
        ..query("token")
    });

    assert_eq!(paths(&default), [".env", "src/a.ts"]);
    assert_eq!(
        paths(&all),
        [
            ".env",
            "dist/b.js",
            "local-only.txt",
            "node_modules/m/c.js",
            "private/note.txt",
            "src/a.ts"
        ]
    );
}

#[tokio::test]
async fn binary_large_unreadable_and_linked_files_are_counted_but_not_searched() {
    let fx = fx().await;
    fx.put("text.txt", b"hit\n");
    fx.put(
        "utf16.txt",
        &[
            b"\xFF\xFE".as_slice(),
            &"hit"
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        ]
        .concat(),
    );
    fx.put("bin.dat", b"hit\0\0\0");
    fx.put("latin1.txt", b"hit \xE9\n");
    let large = std::fs::File::create(fx.ws.join("large.txt")).unwrap();
    large.set_len(21 * 1024 * 1024).unwrap();
    let locked = fx.put("locked.txt", b"hit\n");
    set_mode(&locked, 0o000);
    std::fs::write(fx.home.join("Library/Keychains/login.txt"), b"hit secret\n").unwrap();
    symlink(
        fx.home.join("Library/Keychains/login.txt"),
        fx.ws.join("keys.txt"),
    )
    .unwrap();
    std::fs::write(fx.outside.join("other.txt"), b"hit outside\n").unwrap();
    symlink(fx.outside.join("other.txt"), fx.ws.join("other.txt")).unwrap();

    let (files, stats) = fx.search(query("hit"));
    set_mode(&locked, 0o644);

    assert_eq!(paths(&files), ["text.txt", "utf16.txt"]);
    assert_eq!(
        (stats.binary, stats.too_large, stats.restricted, stats.links),
        (2, 1, 1, 1),
        "{stats:?}"
    );
    assert!(
        matches!(
            stats.unreadable.as_slice(),
            [u] if u.path == "locked.txt" && matches!(u.problem, FileProblem::PermissionDenied { .. })
        ),
        "{stats:?}"
    );
    assert_eq!(stats.searched, 2);
}

#[tokio::test]
async fn search_reads_text_at_the_editable_size_limit_and_skips_larger_files() {
    let fx = fx().await;
    let mut text = vec![b' '; crate::editor::EDIT_BYTES as usize];
    text[..4].copy_from_slice(b"hit\n");
    fx.put("exact.txt", &text);
    text.push(b' ');
    fx.put("over.txt", &text);

    let (files, stats) = fx.search(query("hit"));

    assert_eq!(
        paths(&files),
        ["exact.txt"],
        "text at the editable byte limit remains searchable"
    );
    assert_eq!(files[0].matches[0].line, 1);
    assert_eq!(files[0].matches[0].text, "hit");
    assert_eq!((stats.searched, stats.matches, stats.too_large), (1, 1, 1));
    assert!(stats.unreadable.is_empty());
}

#[tokio::test]
async fn search_stops_at_its_limits_and_says_which_one() {
    let fx = fx().await;
    fx.put("a.txt", b"x x x\nx\n");
    fx.put("b.txt", b"x\n");
    fx.put("c.txt", b"x\n");
    let limits = |matches, files, time| Limits {
        matches,
        files,
        time: Duration::from_secs(time),
    };

    let (by_matches, matches) = fx.search_within(query("x"), limits(3, 100, 30));
    let (by_files, files) = fx.search_within(query("x"), limits(100, 2, 30));
    let (_, time) = fx.search_within(query("x"), limits(100, 100, 0));

    assert_eq!(matches.limit, Some(SearchLimit::Matches));
    assert_eq!((matches.matches, by_matches[0].matches.len()), (3, 3));
    assert_eq!(files.limit, Some(SearchLimit::Files));
    assert_eq!(paths(&by_files), ["a.txt", "b.txt"]);
    assert_eq!(time.limit, Some(SearchLimit::Time));
}

#[tokio::test]
async fn invalid_patterns_and_globs_are_reported_and_nothing_is_searched() {
    let fx = fx().await;
    fx.put("a.txt", b"x\n");

    let outcome = |q: SearchQuery| fx.files.search(&q).unwrap();
    assert!(matches!(
        outcome(SearchQuery {
            regex: true,
            ..query("(")
        }),
        SearchOutcome::InvalidPattern { .. }
    ));
    assert!(matches!(
        outcome(query("")),
        SearchOutcome::InvalidPattern { .. }
    ));
    assert!(matches!(
        outcome(SearchQuery {
            exclude: vec!["a[".to_owned()],
            ..query("x")
        }),
        SearchOutcome::InvalidGlob { glob, .. } if glob == "a["
    ));
}

// —— 票 146：多根目录操作、快速打开与全项目搜索（含来源标注、跨根上限与诚实跳过） ——

#[tokio::test]
async fn list_directory_and_file_operations_target_explicit_non_current_workspace() {
    use durio_protocol::app::AddWorkspace;

    let fx = bare();
    let root_a = fx.ws.clone();
    let root_b = fx.outside.join("backend");
    std::fs::create_dir_all(root_b.join("src")).unwrap();
    std::fs::write(root_b.join("src/index.ts"), b"backend\n").unwrap();
    std::fs::write(root_a.join("only-a.txt"), b"a\n").unwrap();

    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = fx.workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("root A opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("root B adds");
    };
    assert_eq!(
        fx.workbench.current().unwrap().unwrap().workspace.id,
        ws_a.workspace.id
    );

    let ListDirectory::Listed { entries, .. } = fx
        .files
        .list_directory_in(Some(&ws_b.workspace.id), "src")
        .unwrap()
    else {
        panic!("non-current workspace lists");
    };
    assert_eq!(names(&entries), ["index.ts"]);

    let created = fx
        .files
        .perform_in(
            Some(&ws_b.workspace.id),
            &FileOperation::CreateFile {
                parent: "src".to_owned(),
                name: "created.ts".to_owned(),
            },
        )
        .unwrap();
    assert!(
        matches!(created, FileOperationOutcome::Done { ref path, .. } if path == "src/created.ts"),
        "{created:?}"
    );
    assert!(root_b.join("src/created.ts").is_file());
    assert!(!root_a.join("src/created.ts").exists());

    let ops = fx.operations();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].0, ws_b.workspace.id);
}

#[tokio::test]
async fn multi_root_list_files_and_search_attribute_provenance_accumulate_limits_and_report_skipped_roots()
 {
    use durio_protocol::app::{AddWorkspace, DirectoryProblem, SearchScope};

    let fx = bare();
    let root_a = fx.outside.join("team-a/app");
    let root_b = fx.outside.join("team-b/app");
    let root_c = fx.outside.join("missing-svc");
    std::fs::create_dir_all(root_a.join("src")).unwrap();
    std::fs::create_dir_all(root_b.join("src")).unwrap();
    std::fs::create_dir_all(&root_c).unwrap();
    std::fs::write(root_a.join("src/index.ts"), b"const needle = 'a';\n").unwrap();
    std::fs::write(root_a.join("extra.ts"), b"const needle = 'a2';\n").unwrap();
    std::fs::write(root_b.join("src/index.ts"), b"const needle = 'b';\n").unwrap();
    let locked = root_b.join("locked.txt");
    std::fs::write(&locked, b"const needle = 'secret';\n").unwrap();

    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = fx.workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("team-a/app opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("team-b/app adds");
    };
    let AddWorkspace::Added { view: ws_c, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_c.clone())) })
        .await
    else {
        panic!("missing-svc adds");
    };

    // 移除 root_c 模拟不可用工作目录；锁住 root_b/locked.txt 模拟读不到文件。
    std::fs::remove_dir(&root_c).unwrap();
    set_mode(&locked, 0o000);

    // 1. CurrentWorkspace 范围只包含指定根，且同名目录自动消歧为 team-a/app。
    let current_only = fx
        .files
        .list_files_in(Some(&SearchScope::CurrentWorkspace {
            workspace_id: ws_a.workspace.id.clone(),
        }))
        .unwrap();
    let ListFiles::Listed {
        files: cur_files,
        skipped_workspaces: cur_skipped,
        ..
    } = current_only
    else {
        panic!("CurrentWorkspace lists: {current_only:?}");
    };
    assert_eq!(
        cur_files
            .iter()
            .map(|f| (
                f.workspace_id.as_str(),
                f.workspace_label.as_str(),
                f.path.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            (ws_a.workspace.id.as_str(), "team-a/app", "extra.ts"),
            (ws_a.workspace.id.as_str(), "team-a/app", "src/index.ts"),
        ]
    );
    assert!(cur_skipped.is_empty());

    // 2. WholeProject 快速打开跨根返回带来源的条目、累加文件上限，并诚实报告不可用根 missing-svc。
    let whole_list = fx
        .files
        .list_files_in(Some(&SearchScope::WholeProject {
            project_id: project.id.clone(),
        }))
        .unwrap();
    let ListFiles::Listed {
        files: all_files,
        truncated,
        skipped_workspaces,
        ..
    } = whole_list
    else {
        panic!("WholeProject lists: {whole_list:?}");
    };
    assert!(!truncated);
    assert_eq!(
        all_files
            .iter()
            .map(|f| (f.workspace_label.as_str(), f.path.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("team-a/app", "extra.ts"),
            ("team-a/app", "src/index.ts"),
            ("team-b/app", "locked.txt"),
            ("team-b/app", "src/index.ts"),
        ]
    );
    assert_eq!(skipped_workspaces.len(), 1);
    assert_eq!(skipped_workspaces[0].workspace_id, ws_c.workspace.id);
    assert_eq!(skipped_workspaces[0].workspace_label, "missing-svc");
    assert!(matches!(
        skipped_workspaces[0].problem,
        DirectoryProblem::Missing { .. }
    ));

    // 跨根快速打开上限累加：limit = 3 时跨过 team-a/app 的 2 个文件，在 team-b/app 截断。
    let capped_list = fx
        .files
        .list_files_in_up_to(
            Some(&SearchScope::WholeProject {
                project_id: project.id.clone(),
            }),
            3,
        )
        .unwrap();
    let ListFiles::Listed {
        files: capped_files,
        truncated: capped_truncated,
        ..
    } = capped_list
    else {
        panic!("capped list");
    };
    assert!(capped_truncated);
    assert_eq!(capped_files.len(), 3);

    // 3. WholeProject 全局搜索：命中双根同名 src/index.ts 且均带来源，不可读文件带来源，不可用根记入 skipped_workspaces。
    let whole_search = fx
        .files
        .search(&SearchQuery {
            scope: Some(SearchScope::WholeProject {
                project_id: project.id.clone(),
            }),
            ..query("needle")
        })
        .unwrap();
    set_mode(&locked, 0o644);

    let SearchOutcome::Searched { files, stats } = whole_search else {
        panic!("WholeProject search succeeds: {whole_search:?}");
    };
    assert_eq!(
        files
            .iter()
            .map(|f| (
                f.workspace_id.as_str(),
                f.workspace_label.as_str(),
                f.path.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            (ws_a.workspace.id.as_str(), "team-a/app", "extra.ts"),
            (ws_a.workspace.id.as_str(), "team-a/app", "src/index.ts"),
            (ws_b.workspace.id.as_str(), "team-b/app", "src/index.ts"),
        ]
    );
    assert_eq!(stats.unreadable.len(), 1);
    assert_eq!(stats.unreadable[0].workspace_id, ws_b.workspace.id);
    assert_eq!(stats.unreadable[0].workspace_label, "team-b/app");
    assert_eq!(stats.unreadable[0].path, "locked.txt");
    assert_eq!(stats.skipped_workspaces.len(), 1);
    assert_eq!(stats.skipped_workspaces[0].workspace_id, ws_c.workspace.id);
    assert_eq!(stats.skipped_workspaces[0].workspace_label, "missing-svc");

    // 4. 跨根搜索上限累加：files 上限为 2 时在第一根结束后即停下，不进入第二根。
    let SearchOutcome::Searched {
        files: limited_files,
        stats: limited_stats,
    } = fx
        .files
        .search_within(
            &SearchQuery {
                scope: Some(SearchScope::WholeProject {
                    project_id: project.id.clone(),
                }),
                ..query("needle")
            },
            Limits {
                matches: 100,
                files: 2,
                time: Duration::from_secs(30),
            },
        )
        .unwrap()
    else {
        panic!("limited search runs");
    };
    assert_eq!(limited_files.len(), 2);
    assert_eq!(limited_stats.limit, Some(SearchLimit::Files));
    assert_eq!(limited_stats.skipped_workspaces.len(), 1);
}

// —— 票 158：同 Workspace 跨目录移动与多选批量操作 ——

#[tokio::test]
async fn move_succeeds_for_files_directories_and_root_targets_and_records_two_phase_intent_outcome()
{
    let fx = fx().await;
    fx.put("src/a.txt", b"hello");
    fx.put("pkg/sub/index.ts", b"export const x = 1;");
    fx.dir("dst");
    let ws_id = fx.workbench.current().unwrap().unwrap().workspace.id;

    let moved_file = fx.perform(FileOperation::Move {
        path: "src/a.txt".to_owned(),
        object: fx.object("src/a.txt"),
        target_dir: "dst".to_owned(),
    });
    assert_eq!(
        moved_file,
        done(
            "dst/a.txt",
            fx.shown("dst/a.txt"),
            Some(fx.shown("src/a.txt"))
        )
    );
    assert!(!fx.ws.join("src/a.txt").exists());
    assert_eq!(std::fs::read(fx.ws.join("dst/a.txt")).unwrap(), b"hello");

    let moved_dir = fx.perform(FileOperation::Move {
        path: "pkg".to_owned(),
        object: fx.object("pkg"),
        target_dir: "dst".to_owned(),
    });
    assert_eq!(
        moved_dir,
        done("dst/pkg", fx.shown("dst/pkg"), Some(fx.shown("pkg")))
    );
    assert!(!fx.ws.join("pkg").exists());
    assert_eq!(
        std::fs::read(fx.ws.join("dst/pkg/sub/index.ts")).unwrap(),
        b"export const x = 1;"
    );

    let moved_to_root = fx.perform(FileOperation::Move {
        path: "dst/a.txt".to_owned(),
        object: fx.object("dst/a.txt"),
        target_dir: String::new(),
    });
    assert_eq!(
        moved_to_root,
        done("a.txt", fx.shown("a.txt"), Some(fx.shown("dst/a.txt")))
    );
    assert_eq!(std::fs::read(fx.ws.join("a.txt")).unwrap(), b"hello");

    // 核对两段式意图-结果日志。
    let ops = fx.operations();
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[0].0, ws_id);
    assert!(matches!(
        ops[0].1,
        FileOperation::Move {
            ref path,
            ref target_dir,
            ..
        } if path == "src/a.txt" && target_dir == "dst"
    ));
    assert_eq!(ops[0].2, Some(moved_file));

    // 若意图无法写入核心库，绝不执行磁盘移动。
    fx.inject(
        "CREATE TRIGGER fail_file_op BEFORE INSERT ON file_operation
         BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
    );
    let unrecorded = fx.perform(FileOperation::Move {
        path: "a.txt".to_owned(),
        object: fx.object("a.txt"),
        target_dir: "dst".to_owned(),
    });
    assert!(matches!(
        unrecorded,
        FileOperationOutcome::Refused {
            reason: FileRefusal::NotRecorded { .. }
        }
    ));
    assert!(fx.ws.join("a.txt").exists());
    assert!(!fx.ws.join("dst/a.txt").exists());
}

#[tokio::test]
async fn move_rejects_cycles_same_parent_existing_target_non_directory_target_and_changed_object() {
    let fx = fx().await;
    fx.put("dir/sub/inner.txt", b"inner");
    fx.put("src/a.txt", b"src-a");
    fx.put("dst/a.txt", b"dst-existing");
    fx.put("top.txt", b"top");
    fx.put("not_a_dir.txt", b"file");
    symlink("dir/sub", fx.ws.join("alias_sub")).unwrap();
    symlink("src", fx.ws.join("alias_src")).unwrap();

    // 循环：目录移入自身、移入子孙目录、经内部 symlink 移入子孙目录。
    let dir_obj = fx.object("dir");
    for target in ["dir", "dir/sub", "alias_sub"] {
        assert_eq!(
            fx.perform(FileOperation::Move {
                path: "dir".to_owned(),
                object: dir_obj.clone(),
                target_dir: target.to_owned(),
            }),
            FileOperationOutcome::IntoSelfOrDescendant {
                path: "dir".to_owned(),
                target_dir: target.to_owned(),
            },
            "cycle move into {target} must be rejected"
        );
    }

    // 空操作：移动到原父目录（含根目录与指向原父目录的内部 symlink）。
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "src/a.txt".to_owned(),
            object: fx.object("src/a.txt"),
            target_dir: "src".to_owned(),
        }),
        FileOperationOutcome::SameParent {
            path: "src/a.txt".to_owned(),
            target_dir: "src".to_owned(),
        }
    );
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "src/a.txt".to_owned(),
            object: fx.object("src/a.txt"),
            target_dir: "alias_src".to_owned(),
        }),
        FileOperationOutcome::SameParent {
            path: "src/a.txt".to_owned(),
            target_dir: "alias_src".to_owned(),
        }
    );
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "top.txt".to_owned(),
            object: fx.object("top.txt"),
            target_dir: String::new(),
        }),
        FileOperationOutcome::SameParent {
            path: "top.txt".to_owned(),
            target_dir: String::new(),
        }
    );

    // 禁覆盖：排他改名拒绝覆盖已存在目标。
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "src/a.txt".to_owned(),
            object: fx.object("src/a.txt"),
            target_dir: "dst".to_owned(),
        }),
        FileOperationOutcome::Exists {
            path: "dst/a.txt".to_owned(),
        }
    );
    assert_eq!(std::fs::read(fx.ws.join("src/a.txt")).unwrap(), b"src-a");
    assert_eq!(
        std::fs::read(fx.ws.join("dst/a.txt")).unwrap(),
        b"dst-existing"
    );

    // 目标不是目录。
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "top.txt".to_owned(),
            object: fx.object("top.txt"),
            target_dir: "not_a_dir.txt".to_owned(),
        }),
        FileOperationOutcome::TargetNotDirectory {
            target_dir: "not_a_dir.txt".to_owned(),
        }
    );

    // 源对象已变。
    let stale_obj = fx.object("top.txt");
    std::fs::remove_file(fx.ws.join("top.txt")).unwrap();
    fx.put("placeholder.txt", b"p");
    fx.put("top.txt", b"replaced");
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "top.txt".to_owned(),
            object: stale_obj,
            target_dir: "dst".to_owned(),
        }),
        FileOperationOutcome::Changed {
            path: "top.txt".to_owned(),
        }
    );
    assert_eq!(std::fs::read(fx.ws.join("top.txt")).unwrap(), b"replaced");
    assert!(!fx.ws.join("dst/top.txt").exists());
}

#[tokio::test]
async fn move_handles_symlinks_safely_and_blocks_protected_dirs_and_escape() {
    let fx = fx().await;
    let secret = fx.outside.join("secret.txt");
    std::fs::write(&secret, b"keep-outside").unwrap();
    fx.dir("dst");
    fx.put("a.txt", b"a");
    symlink(&secret, fx.ws.join("link_out")).unwrap();
    symlink(fx.ws.join("dst"), fx.ws.join("link_to_dst")).unwrap();
    symlink(&fx.outside, fx.ws.join("escape_dir")).unwrap();
    symlink(fx.home.join("Library/Keychains"), fx.ws.join("keys_dir")).unwrap();

    // 移动源 symlink 只移动链接本身，不跟随目标。
    let moved_link = fx.perform(FileOperation::Move {
        path: "link_out".to_owned(),
        object: fx.object("link_out"),
        target_dir: "dst".to_owned(),
    });
    assert_eq!(
        moved_link,
        done(
            "dst/link_out",
            fx.shown("dst/link_out"),
            Some(fx.shown("link_out"))
        )
    );
    assert!(!fx.ws.join("link_out").exists());
    let moved_meta = std::fs::symlink_metadata(fx.ws.join("dst/link_out")).unwrap();
    assert!(moved_meta.file_type().is_symlink());
    assert_eq!(
        std::fs::read_link(fx.ws.join("dst/link_out")).unwrap(),
        secret
    );
    assert_eq!(std::fs::read(&secret).unwrap(), b"keep-outside");

    // 指向目录的 symlink 移入其目标目录时，只移动链接本身，不误判为目录循环。
    let moved_dir_link = fx.perform(FileOperation::Move {
        path: "link_to_dst".to_owned(),
        object: fx.object("link_to_dst"),
        target_dir: "dst".to_owned(),
    });
    assert_eq!(
        moved_dir_link,
        done(
            "dst/link_to_dst",
            fx.shown("dst/link_to_dst"),
            Some(fx.shown("link_to_dst"))
        )
    );
    assert!(
        std::fs::symlink_metadata(fx.ws.join("dst/link_to_dst"))
            .unwrap()
            .file_type()
            .is_symlink()
    );

    // 目标目录路径上的 symlink 逃出 Workspace 根时拒绝。
    let a_obj = fx.object("a.txt");
    for escaped in ["escape_dir", "escape_dir/nested"] {
        assert!(
            matches!(
                fx.perform(FileOperation::Move {
                    path: "a.txt".to_owned(),
                    object: a_obj.clone(),
                    target_dir: escaped.to_owned(),
                }),
                FileOperationOutcome::OutsideWorkspace { .. }
            ),
            "target {escaped} must be rejected as OutsideWorkspace"
        );
    }

    // 目标目录指向 ProtectedDirs 时以 ControlData 拒绝。
    assert_eq!(
        fx.perform(FileOperation::Move {
            path: "a.txt".to_owned(),
            object: a_obj,
            target_dir: "keys_dir".to_owned(),
        }),
        refused(FileRefusal::ControlData)
    );
    assert!(fx.ws.join("a.txt").exists());
    assert!(!fx.outside.join("a.txt").exists());
}

#[tokio::test]
async fn move_rename_and_delete_reject_registered_sub_workspace_root_and_listing_marks_it() {
    use durio_protocol::app::AddWorkspace;

    let fx = bare();
    let parent_root = fx.ws.clone();
    let sub_root = parent_root.join("packages/sub");
    std::fs::create_dir_all(&sub_root).unwrap();
    std::fs::create_dir_all(parent_root.join("packages/other")).unwrap();
    std::fs::create_dir_all(parent_root.join("dst")).unwrap();
    std::fs::write(sub_root.join("README.md"), b"sub").unwrap();
    symlink(&sub_root, parent_root.join("link_sub")).unwrap();

    let OpenWorkspace::Opened {
        view: ws_parent,
        project,
        ..
    } = fx
        .workbench
        .open(async { Ok(Some(parent_root.clone())) })
        .await
    else {
        panic!("parent workspace opens");
    };
    let AddWorkspace::Added { view: ws_sub, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(sub_root.clone())) })
        .await
    else {
        panic!("sub workspace adds");
    };

    // 列表区分已登记子 Workspace 与普通子目录。
    let ListDirectory::Listed { entries, .. } = fx
        .files
        .list_directory_in(Some(&ws_parent.workspace.id), "packages")
        .unwrap()
    else {
        panic!("packages lists");
    };
    let sub_entry = entries.iter().find(|e| e.name == "sub").unwrap();
    let other_entry = entries.iter().find(|e| e.name == "other").unwrap();
    assert_eq!(
        sub_entry.sub_workspace_id.as_deref(),
        Some(ws_sub.workspace.id.as_str())
    );
    assert_eq!(other_entry.sub_workspace_id, None);

    // 拒绝移动、重命名或删除已登记子 Workspace 根目录本身及其包含祖先。
    assert_eq!(
        fx.files
            .perform_in(
                Some(&ws_parent.workspace.id),
                &FileOperation::Move {
                    path: "packages/sub".to_owned(),
                    object: sub_entry.object.clone(),
                    target_dir: "dst".to_owned(),
                }
            )
            .unwrap(),
        FileOperationOutcome::SubWorkspaceRoot {
            path: "packages/sub".to_owned(),
            workspace_id: ws_sub.workspace.id.clone(),
        }
    );
    let packages_obj = fx.object("packages");
    assert_eq!(
        fx.files
            .perform_in(
                Some(&ws_parent.workspace.id),
                &FileOperation::Move {
                    path: "packages".to_owned(),
                    object: packages_obj,
                    target_dir: "dst".to_owned(),
                }
            )
            .unwrap(),
        FileOperationOutcome::SubWorkspaceRoot {
            path: "packages".to_owned(),
            workspace_id: ws_sub.workspace.id.clone(),
        }
    );
    assert_eq!(
        fx.files
            .perform_in(
                Some(&ws_parent.workspace.id),
                &FileOperation::Rename {
                    path: "packages/sub".to_owned(),
                    object: sub_entry.object.clone(),
                    name: "sub2".to_owned(),
                }
            )
            .unwrap(),
        FileOperationOutcome::SubWorkspaceRoot {
            path: "packages/sub".to_owned(),
            workspace_id: ws_sub.workspace.id.clone(),
        }
    );
    assert_eq!(
        fx.files
            .perform_in(
                Some(&ws_parent.workspace.id),
                &FileOperation::Delete {
                    path: "packages/sub".to_owned(),
                    object: sub_entry.object.clone(),
                }
            )
            .unwrap(),
        FileOperationOutcome::SubWorkspaceRoot {
            path: "packages/sub".to_owned(),
            workspace_id: ws_sub.workspace.id.clone(),
        }
    );

    // 指向子 Workspace 的 symlink 只移动链接本身，允许移动。
    let moved_link = fx
        .files
        .perform_in(
            Some(&ws_parent.workspace.id),
            &FileOperation::Move {
                path: "link_sub".to_owned(),
                object: fx.object("link_sub"),
                target_dir: "dst".to_owned(),
            },
        )
        .unwrap();
    assert!(matches!(moved_link, FileOperationOutcome::Done { .. }));
    assert!(sub_root.is_dir());

    // 未登记为独立 Workspace 的嵌套 Git 仓库仍属于当前 Workspace 目录，允许同根移动。
    let nested_repo = parent_root.join("nested-git");
    std::fs::create_dir_all(nested_repo.join(".git")).unwrap();
    std::fs::write(nested_repo.join("file.txt"), b"nested").unwrap();
    let moved_nested = fx
        .files
        .perform_in(
            Some(&ws_parent.workspace.id),
            &FileOperation::Move {
                path: "nested-git".to_owned(),
                object: fx.object("nested-git"),
                target_dir: "dst".to_owned(),
            },
        )
        .unwrap();
    assert!(matches!(
        moved_nested,
        FileOperationOutcome::Done { ref path, .. } if path == "dst/nested-git"
    ));

    // 软移除子 Workspace 后，不再受子 Workspace 保护，可正常移动。
    fx.inject(&format!(
        "UPDATE workspace SET removed_at = 99999 WHERE id = '{}';",
        ws_sub.workspace.id
    ));
    let moved_after_remove = fx
        .files
        .perform_in(
            Some(&ws_parent.workspace.id),
            &FileOperation::Move {
                path: "packages/sub".to_owned(),
                object: sub_entry.object.clone(),
                target_dir: "dst".to_owned(),
            },
        )
        .unwrap();
    assert!(matches!(
        moved_after_remove,
        FileOperationOutcome::Done { ref path, .. } if path == "dst/sub"
    ));
}

#[tokio::test]
async fn batch_move_rejects_cross_workspace_and_folds_component_wise_without_marking_folded_children_on_ancestor_failure()
 {
    use durio_protocol::app::{AddWorkspace, BatchFileItem, BatchMoveOutcome, BatchMoveRequest};

    let fx = bare();
    let root_a = fx.ws.clone();
    let root_b = fx.outside.join("ws-b");
    std::fs::create_dir_all(root_a.join("dir/sub")).unwrap();
    std::fs::create_dir_all(root_a.join("dir-2")).unwrap();
    std::fs::create_dir_all(root_a.join("dst/dir")).unwrap();
    std::fs::create_dir_all(root_b.join("dst")).unwrap();
    std::fs::write(root_a.join("dir/sub/a.ts"), b"a").unwrap();
    std::fs::write(root_a.join("dir-2/b.ts"), b"b").unwrap();

    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = fx.workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("ws_a opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("ws_b adds");
    };

    // 1. 显式跨 Workspace 移动被宿主整批拒绝且零副作用。
    let cross = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_a.workspace.id.clone(),
            target_workspace_id: ws_b.workspace.id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: None,
            items: vec![BatchFileItem {
                workspace_id: ws_a.workspace.id.clone(),
                path: "dir-2/b.ts".to_owned(),
                object: fx.object("dir-2/b.ts"),
            }],
        })
        .unwrap();
    assert_eq!(
        cross,
        BatchMoveOutcome::CrossWorkspace {
            source_workspace_id: ws_a.workspace.id.clone(),
            target_workspace_id: ws_b.workspace.id.clone(),
        }
    );
    // 请求头同源但单项携带其他 Workspace 同样整批拒绝。
    let mixed_item = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_a.workspace.id.clone(),
            target_workspace_id: ws_a.workspace.id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: None,
            items: vec![BatchFileItem {
                workspace_id: ws_b.workspace.id.clone(),
                path: "dst".to_owned(),
                object: "obj".to_owned(),
            }],
        })
        .unwrap();
    assert_eq!(
        mixed_item,
        BatchMoveOutcome::CrossWorkspace {
            source_workspace_id: ws_b.workspace.id.clone(),
            target_workspace_id: ws_a.workspace.id.clone(),
        }
    );
    assert!(fx.operations().is_empty());

    // 2. 分量折叠：dir 折叠 dir/sub/a.ts，但绝不折叠 dir-2/b.ts；
    //    且因 dst/dir 已存在导致 dir 失败，被折叠的 dir/sub/a.ts 绝不能记为成功。
    let dir_obj = fx.object("dir");
    let child_obj = fx.object("dir/sub/a.ts");
    let sibling_obj = fx.object("dir-2/b.ts");
    let dst_obj = fx.object("dst");

    let BatchMoveOutcome::Completed {
        succeeded,
        failed,
        folded,
        ..
    } = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_a.workspace.id.clone(),
            target_workspace_id: ws_a.workspace.id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: Some(dst_obj),
            items: vec![
                // 故意把子项放前面，验证顺序无关折叠。
                BatchFileItem {
                    workspace_id: ws_a.workspace.id.clone(),
                    path: "dir/sub/a.ts".to_owned(),
                    object: child_obj.clone(),
                },
                BatchFileItem {
                    workspace_id: ws_a.workspace.id.clone(),
                    path: "dir".to_owned(),
                    object: dir_obj.clone(),
                },
                BatchFileItem {
                    workspace_id: ws_a.workspace.id.clone(),
                    path: "dir-2/b.ts".to_owned(),
                    object: sibling_obj,
                },
            ],
        })
        .unwrap()
    else {
        panic!("same-workspace batch move completes");
    };

    assert_eq!(succeeded.len(), 1);
    assert_eq!(succeeded[0].from_path, "dir-2/b.ts");
    assert_eq!(succeeded[0].to_path, "dst/b.ts");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].path, "dir");
    assert_eq!(
        failed[0].outcome,
        FileOperationOutcome::Exists {
            path: "dst/dir".to_owned()
        }
    );
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].path, "dir/sub/a.ts");
    assert_eq!(folded[0].covered_by, "dir");
    assert!(
        !folded[0].ancestor_succeeded,
        "folded descendant must NEVER be reported as succeeded when ancestor failed"
    );
    assert!(root_a.join("dir/sub/a.ts").exists());
    assert!(root_a.join("dst/b.ts").exists());

    // 3. 移走冲突目录后重试，dir 成功，被折叠的 dir/sub/a.ts 才记为 ancestor_succeeded = true。
    std::fs::remove_dir(root_a.join("dst/dir")).unwrap();
    let BatchMoveOutcome::Completed {
        succeeded,
        failed,
        folded,
        ..
    } = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_a.workspace.id.clone(),
            target_workspace_id: ws_a.workspace.id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: Some(fx.object("dst")),
            items: vec![
                BatchFileItem {
                    workspace_id: ws_a.workspace.id.clone(),
                    path: "dir".to_owned(),
                    object: dir_obj,
                },
                BatchFileItem {
                    workspace_id: ws_a.workspace.id.clone(),
                    path: "dir/sub/a.ts".to_owned(),
                    object: child_obj,
                },
            ],
        })
        .unwrap()
    else {
        panic!("retry succeeds");
    };
    assert_eq!(succeeded.len(), 1);
    assert_eq!(succeeded[0].from_path, "dir");
    assert_eq!(succeeded[0].to_path, "dst/dir");
    assert!(failed.is_empty());
    assert_eq!(folded.len(), 1);
    assert!(folded[0].ancestor_succeeded);
    assert!(root_a.join("dst/dir/sub/a.ts").exists());
}

#[tokio::test]
async fn batch_move_re_verifies_source_object_and_target_directory_identity_before_each_publication()
 {
    use durio_protocol::app::{BatchFileItem, BatchMoveOutcome, BatchMoveRequest};

    let fx = fx().await;
    let ws_id = fx.workbench.current().unwrap().unwrap().workspace.id;
    fx.put("a.txt", b"a");
    fx.put("b.txt", b"b");
    fx.dir("dst");

    // 场景 A：第 2 项临发布前源 object_id 变化 -> 仅第 1 项成功，第 2 项失败跳过。
    let a_obj = fx.object("a.txt");
    let b_obj = fx.object("b.txt");
    let dst_obj = fx.object("dst");
    let ws_dir = fx.ws.clone();
    let BatchMoveOutcome::Completed {
        succeeded, failed, ..
    } = fx
        .files
        .batch_move_with_hook(
            &BatchMoveRequest {
                source_workspace_id: ws_id.clone(),
                target_workspace_id: ws_id.clone(),
                target_dir: "dst".to_owned(),
                target_dir_object: Some(dst_obj),
                items: vec![
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "a.txt".to_owned(),
                        object: a_obj,
                    },
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "b.txt".to_owned(),
                        object: b_obj,
                    },
                ],
            },
            |index, _| {
                if index == 1 {
                    std::fs::remove_file(ws_dir.join("b.txt")).unwrap();
                    std::fs::write(ws_dir.join("placeholder"), b"p").unwrap();
                    std::fs::write(ws_dir.join("b.txt"), b"b-replaced").unwrap();
                }
            },
        )
        .unwrap()
    else {
        panic!("completed");
    };
    assert_eq!(succeeded.len(), 1);
    assert_eq!(succeeded[0].from_path, "a.txt");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].path, "b.txt");
    assert_eq!(
        failed[0].outcome,
        FileOperationOutcome::Changed {
            path: "b.txt".to_owned()
        }
    );
    assert_eq!(std::fs::read(fx.ws.join("b.txt")).unwrap(), b"b-replaced");

    // 场景 B：第 2 项临发布前目标目录被替换成新目录（目录身份变化） -> 拒绝把第 2 项移入冒名目录。
    fx.put("c.txt", b"c");
    fx.put("d.txt", b"d");
    fx.dir("target");
    let c_obj = fx.object("c.txt");
    let d_obj = fx.object("d.txt");
    let target_obj = fx.object("target");
    let ws_dir = fx.ws.clone();
    let BatchMoveOutcome::Completed {
        succeeded, failed, ..
    } = fx
        .files
        .batch_move_with_hook(
            &BatchMoveRequest {
                source_workspace_id: ws_id.clone(),
                target_workspace_id: ws_id.clone(),
                target_dir: "target".to_owned(),
                target_dir_object: Some(target_obj),
                items: vec![
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "c.txt".to_owned(),
                        object: c_obj,
                    },
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "d.txt".to_owned(),
                        object: d_obj,
                    },
                ],
            },
            |index, _| {
                if index == 1 {
                    std::fs::rename(ws_dir.join("target"), ws_dir.join("target_old")).unwrap();
                    std::fs::create_dir(ws_dir.join("target")).unwrap();
                }
            },
        )
        .unwrap()
    else {
        panic!("completed");
    };
    assert_eq!(succeeded.len(), 1);
    assert_eq!(succeeded[0].from_path, "c.txt");
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].path, "d.txt");
    assert_eq!(
        failed[0].outcome,
        FileOperationOutcome::Changed {
            path: "target".to_owned()
        }
    );
    assert!(fx.ws.join("d.txt").exists());
    assert!(!fx.ws.join("target/d.txt").exists());

    // 场景 C：未传 target_dir_object 时，批次初始目录身份仍会被拍下；中途替换目标目录同样拦截后续项。
    fx.put("e.txt", b"e");
    fx.put("f.txt", b"f");
    fx.dir("dest_auto");
    let e_obj = fx.object("e.txt");
    let f_obj = fx.object("f.txt");
    let ws_dir = fx.ws.clone();
    let BatchMoveOutcome::Completed {
        succeeded, failed, ..
    } = fx
        .files
        .batch_move_with_hook(
            &BatchMoveRequest {
                source_workspace_id: ws_id.clone(),
                target_workspace_id: ws_id.clone(),
                target_dir: "dest_auto".to_owned(),
                target_dir_object: None,
                items: vec![
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "e.txt".to_owned(),
                        object: e_obj,
                    },
                    BatchFileItem {
                        workspace_id: ws_id.clone(),
                        path: "f.txt".to_owned(),
                        object: f_obj,
                    },
                ],
            },
            |index, _| {
                if index == 1 {
                    std::fs::rename(ws_dir.join("dest_auto"), ws_dir.join("dest_auto_old"))
                        .unwrap();
                    std::fs::create_dir(ws_dir.join("dest_auto")).unwrap();
                }
            },
        )
        .unwrap()
    else {
        panic!("completed");
    };
    assert_eq!(succeeded.len(), 1);
    assert_eq!(failed.len(), 1);
    assert_eq!(
        failed[0].outcome,
        FileOperationOutcome::Changed {
            path: "dest_auto".to_owned()
        }
    );
    assert!(fx.ws.join("f.txt").exists());
    assert!(!fx.ws.join("dest_auto/f.txt").exists());
}

#[tokio::test]
async fn batch_delete_folds_within_same_workspace_only_and_handles_partial_success_and_ancestor_failure()
 {
    use durio_protocol::app::{AddWorkspace, BatchDeleteRequest, BatchFileItem};

    let fx = bare();
    let root_a = fx.ws.clone();
    let root_b = fx.outside.join("ws-b");
    std::fs::create_dir_all(root_a.join("dir")).unwrap();
    std::fs::create_dir_all(root_a.join("dir-2")).unwrap();
    std::fs::create_dir_all(root_b.join("dir")).unwrap();
    std::fs::write(root_a.join("dir/a.ts"), b"a").unwrap();
    std::fs::write(root_a.join("dir-2/b.ts"), b"b").unwrap();
    std::fs::write(root_b.join("dir/a.ts"), b"b-in-ws-b").unwrap();

    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = fx.workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("ws_a opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("ws_b adds");
    };

    let list_obj = |ws_id: &str, parent: &str, name: &str| {
        let ListDirectory::Listed { entries, .. } =
            fx.files.list_directory_in(Some(ws_id), parent).unwrap()
        else {
            panic!("list {parent}");
        };
        entries.into_iter().find(|e| e.name == name).unwrap().object
    };

    let ws_a_dir = list_obj(&ws_a.workspace.id, "", "dir");
    let ws_a_child = list_obj(&ws_a.workspace.id, "dir", "a.ts");
    let ws_a_dir2_b = list_obj(&ws_a.workspace.id, "dir-2", "b.ts");
    let ws_b_child = list_obj(&ws_b.workspace.id, "dir", "a.ts");

    // 让 ws_a 的 dir 失败（废纸篓拒收），同时让其余项成功：
    // 验证 ws_a:dir 折叠了 ws_a:dir/a.ts（且父失败子不记成功），但不折叠 ws_a:dir-2/b.ts 或 ws_b:dir/a.ts。
    let trash_fails = fx.trash_fails.clone();
    let outcome = fx
        .files
        .batch_delete_with_hook(
            &BatchDeleteRequest {
                items: vec![
                    BatchFileItem {
                        workspace_id: ws_a.workspace.id.clone(),
                        path: "dir".to_owned(),
                        object: ws_a_dir,
                    },
                    BatchFileItem {
                        workspace_id: ws_a.workspace.id.clone(),
                        path: "dir/a.ts".to_owned(),
                        object: ws_a_child,
                    },
                    BatchFileItem {
                        workspace_id: ws_a.workspace.id.clone(),
                        path: "dir-2/b.ts".to_owned(),
                        object: ws_a_dir2_b,
                    },
                    BatchFileItem {
                        workspace_id: ws_b.workspace.id.clone(),
                        path: "dir/a.ts".to_owned(),
                        object: ws_b_child,
                    },
                ],
            },
            |_, item| {
                trash_fails.store(
                    item.workspace_id == ws_a.workspace.id && item.path == "dir",
                    Ordering::SeqCst,
                );
            },
        )
        .unwrap();
    fx.trash_fails.store(false, Ordering::SeqCst);

    assert_eq!(outcome.succeeded.len(), 2);
    assert_eq!(outcome.succeeded[0].workspace_id, ws_a.workspace.id);
    assert_eq!(outcome.succeeded[0].path, "dir-2/b.ts");
    assert_eq!(outcome.succeeded[1].workspace_id, ws_b.workspace.id);
    assert_eq!(outcome.succeeded[1].path, "dir/a.ts");

    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].workspace_id, ws_a.workspace.id);
    assert_eq!(outcome.failed[0].path, "dir");

    assert_eq!(outcome.folded.len(), 1);
    assert_eq!(outcome.folded[0].workspace_id, ws_a.workspace.id);
    assert_eq!(outcome.folded[0].path, "dir/a.ts");
    assert_eq!(outcome.folded[0].covered_by, "dir");
    assert!(!outcome.folded[0].ancestor_succeeded);

    assert!(root_a.join("dir/a.ts").exists(), "ws_a dir stayed intact");
    assert!(
        !root_a.join("dir-2/b.ts").exists(),
        "ws_a dir-2/b.ts trashed"
    );
    assert!(!root_b.join("dir/a.ts").exists(), "ws_b dir/a.ts trashed");
}

#[tokio::test]
async fn batch_folding_binds_duplicate_descendants_to_shallowest_active_ancestor() {
    use durio_protocol::app::{
        BatchDeleteRequest, BatchFileItem, BatchMoveOutcome, BatchMoveRequest,
    };

    let fx = fx().await;
    fx.put("dir/a.ts", b"a");
    fx.put("dir/sub/b.ts", b"b");
    fx.dir("dst");
    let ws_id = fx.workbench.current().unwrap().unwrap().workspace.id;

    // 1. 批量移动：父目录成功时，重复出现的子项与多层后代全部绑定到最浅层活动祖先 "dir" 且 ancestor_succeeded == true。
    let dir_obj = fx.object("dir");
    let a_obj = fx.object("dir/a.ts");
    let sub_obj = fx.object("dir/sub");
    let b_obj = fx.object("dir/sub/b.ts");
    let BatchMoveOutcome::Completed {
        succeeded,
        failed,
        folded,
        ..
    } = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_id.clone(),
            target_workspace_id: ws_id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: None,
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir".to_owned(),
                    object: dir_obj,
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/a.ts".to_owned(),
                    object: a_obj.clone(),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/a.ts".to_owned(),
                    object: a_obj,
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/sub".to_owned(),
                    object: sub_obj,
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/sub/b.ts".to_owned(),
                    object: b_obj.clone(),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/sub/b.ts".to_owned(),
                    object: b_obj,
                },
            ],
        })
        .unwrap()
    else {
        panic!("completed");
    };
    assert_eq!(succeeded.len(), 1);
    assert!(failed.is_empty());
    assert_eq!(folded.len(), 5);
    for item in &folded {
        assert_eq!(item.covered_by, "dir");
        assert!(
            item.ancestor_succeeded,
            "every duplicate/nested child must reflect succeeded active ancestor: {item:?}"
        );
    }

    // 2. 批量删除：父目录失败时，所有重复子项同样统一绑定到 "dir" 且 ancestor_succeeded == false。
    fx.trash_fails.store(true, Ordering::SeqCst);
    let del = fx
        .files
        .batch_delete(&BatchDeleteRequest {
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dst/dir".to_owned(),
                    object: fx.object("dst/dir"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dst/dir/a.ts".to_owned(),
                    object: fx.object("dst/dir/a.ts"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dst/dir/a.ts".to_owned(),
                    object: fx.object("dst/dir/a.ts"),
                },
            ],
        })
        .unwrap();
    fx.trash_fails.store(false, Ordering::SeqCst);
    assert!(del.succeeded.is_empty());
    assert_eq!(del.failed.len(), 1);
    assert_eq!(del.folded.len(), 2);
    for item in &del.folded {
        assert_eq!(item.covered_by, "dst/dir");
        assert!(!item.ancestor_succeeded);
    }
}

#[tokio::test]
async fn batch_folding_normalizes_non_canonical_slashes_and_matches_symlink_alias_ancestors() {
    use durio_protocol::app::{
        BatchDeleteRequest, BatchFileItem, BatchMoveOutcome, BatchMoveRequest,
    };

    let fx = fx().await;
    fx.put("dir/a.ts", b"a");
    fx.put("dir2/b.ts", b"b");
    fx.put("real/sub/x.ts", b"x");
    fx.put("mv_dir/c.ts", b"c");
    fx.dir("dst");
    symlink("real", fx.ws.join("alias")).unwrap();
    let ws_id = fx.workbench.current().unwrap().unwrap().workspace.id;

    // 1. batch_delete：["dir", "dir/", "dir//a.ts"] 按规范路径去重折叠，不因重复进入 active 而报 Changed。
    let del_slashes = fx
        .files
        .batch_delete(&BatchDeleteRequest {
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir".to_owned(),
                    object: fx.object("dir"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir/".to_owned(),
                    object: fx.object("dir"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir//a.ts".to_owned(),
                    object: fx.object("dir/a.ts"),
                },
            ],
        })
        .unwrap();
    assert_eq!(del_slashes.succeeded.len(), 1);
    assert!(del_slashes.failed.is_empty());
    assert_eq!(del_slashes.folded.len(), 2);
    for item in &del_slashes.folded {
        assert_eq!(item.covered_by, "dir");
        assert!(item.ancestor_succeeded);
    }

    // 2. batch_delete：尾斜杠父项 ["dir2/", "dir2/b.ts"] 成功后，被折叠子项 ancestor_succeeded == true。
    let del_trailing = fx
        .files
        .batch_delete(&BatchDeleteRequest {
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir2/".to_owned(),
                    object: fx.object("dir2"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "dir2/b.ts".to_owned(),
                    object: fx.object("dir2/b.ts"),
                },
            ],
        })
        .unwrap();
    assert_eq!(del_trailing.succeeded.len(), 1);
    assert!(del_trailing.failed.is_empty());
    assert_eq!(del_trailing.folded.len(), 1);
    assert_eq!(del_trailing.folded[0].covered_by, "dir2");
    assert!(del_trailing.folded[0].ancestor_succeeded);

    // 3. batch_delete：经工作区内 symlink 别名删除 ["alias/sub", "alias/sub/x.ts"]，即使返回规范路径 "real/sub"，
    //    折叠子项仍按执行祖先键准确标记 ancestor_succeeded == true。
    let del_alias = fx
        .files
        .batch_delete(&BatchDeleteRequest {
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "alias/sub".to_owned(),
                    object: fx.object("real/sub"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "alias/sub/x.ts".to_owned(),
                    object: fx.object("real/sub/x.ts"),
                },
            ],
        })
        .unwrap();
    assert_eq!(del_alias.succeeded.len(), 1);
    assert_eq!(del_alias.succeeded[0].path, "real/sub");
    assert!(del_alias.failed.is_empty());
    assert_eq!(del_alias.folded.len(), 1);
    assert_eq!(del_alias.folded[0].covered_by, "alias/sub");
    assert!(del_alias.folded[0].ancestor_succeeded);

    // 4. batch_move：尾斜杠与重斜杠 ["mv_dir/", "mv_dir//c.ts"] 同样按规范键匹配成功祖先。
    let BatchMoveOutcome::Completed {
        succeeded,
        failed,
        folded,
        ..
    } = fx
        .files
        .batch_move(&BatchMoveRequest {
            source_workspace_id: ws_id.clone(),
            target_workspace_id: ws_id.clone(),
            target_dir: "dst".to_owned(),
            target_dir_object: None,
            items: vec![
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "mv_dir/".to_owned(),
                    object: fx.object("mv_dir"),
                },
                BatchFileItem {
                    workspace_id: ws_id.clone(),
                    path: "mv_dir//c.ts".to_owned(),
                    object: fx.object("mv_dir/c.ts"),
                },
            ],
        })
        .unwrap()
    else {
        panic!("completed");
    };
    assert_eq!(succeeded.len(), 1);
    assert!(failed.is_empty());
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].covered_by, "mv_dir");
    assert!(folded[0].ancestor_succeeded);
}
