//! Verification 输入从已登记的 Workspace 目录句柄读取。忽略规则也只从普通的本地文件加载。

use std::collections::BTreeMap;
use std::ffi::{CStr, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use durio_protocol::app::FileVersion;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rustix::fs::{FileType, Stat};
use serde::{Deserialize, Serialize};

use crate::baseline::MAX_FILE_BYTES;
use crate::editor::version;
use crate::project_files::FILE_LIST_LIMIT;
use crate::workspace_files::{Directory, RegisteredRoot, missing_parent, require_version};

/// 与快速打开相同的优先级。Git 管理目录的间接路径不在 Workspace 清单范围。
const RULE_FILES: [&str; 3] = [".ignore", ".gitignore", ".git/info/exclude"];
const MAX_RULE_BYTES: u64 = 1024 * 1024;

/// 一次清单：相对路径的磁盘版本和无法安全核实的路径。超过枚举上限时另记缺口。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub files: BTreeMap<String, FileVersion>,
    pub unreadable: Vec<String>,
}

pub(super) fn manifest(root: &RegisteredRoot) -> Manifest {
    capture(root).unwrap_or_else(|_| Manifest {
        unreadable: vec![".".into()],
        ..Manifest::default()
    })
}

fn capture(root: &RegisteredRoot) -> io::Result<Manifest> {
    let dir = root.open()?;
    let mut walk = Walk {
        root: Path::new(&root.path),
        out: Manifest::default(),
        listed: 0,
        truncated: false,
    };
    walk.directory(Path::new(""), &dir, None)?;
    root.open()?;
    if walk.truncated {
        walk.out
            .unreadable
            .push(format!("（超过 {FILE_LIST_LIMIT} 个文件，其余未列入）"));
    }
    walk.out.unreadable.sort();
    walk.out.unreadable.dedup();
    Ok(walk.out)
}

struct Walk<'a> {
    root: &'a Path,
    out: Manifest,
    listed: usize,
    truncated: bool,
}

impl Walk<'_> {
    fn directory(
        &mut self,
        path: &Path,
        dir: &Directory,
        parent: Option<&Rules<'_>>,
    ) -> io::Result<()> {
        path.to_str().ok_or(io::ErrorKind::InvalidData)?;
        let before = dir.stat()?;
        let rules = Rules {
            parent,
            matchers: RULE_FILES.map(|name| self.rules(path, dir, name)),
        };
        for name in dir.entries()? {
            if self.truncated {
                break;
            }
            let relative = path.join(OsStr::from_bytes(name.to_bytes()));
            if self.entry(dir, &name, &relative, &rules).is_err() {
                self.out
                    .unreadable
                    .push(relative.to_string_lossy().into_owned());
            }
        }
        require_version(&before, Some(&dir.stat()?))
    }

    fn rules(&mut self, path: &Path, dir: &Directory, name: &str) -> Gitignore {
        match ignore_rules(self.root.join(path).as_path(), dir, name) {
            Ok(matcher) => matcher,
            Err(_) => {
                self.out
                    .unreadable
                    .push(path.join(name).to_string_lossy().into_owned());
                Gitignore::empty()
            }
        }
    }

    fn entry(
        &mut self,
        dir: &Directory,
        name: &CStr,
        path: &Path,
        rules: &Rules<'_>,
    ) -> io::Result<()> {
        if matches!(name.to_bytes(), b".git" | b"node_modules") {
            return Ok(());
        }
        let stat = dir.entry_stat(name)?.ok_or(io::ErrorKind::NotFound)?;
        let is_dir = FileType::from_raw_mode(stat.st_mode) == FileType::Directory;
        if rules.excludes(&self.root.join(path), is_dir) {
            return Ok(());
        }
        if is_dir {
            let child = dir.child(name)?;
            require_version(&stat, Some(&child.stat()?))?;
            self.directory(path, &child, Some(rules))
        } else {
            self.record_file(dir, name, path, &stat)
        }
    }

    fn record_file(
        &mut self,
        dir: &Directory,
        name: &CStr,
        path: &Path,
        stat: &Stat,
    ) -> io::Result<()> {
        if self.listed == FILE_LIST_LIMIT {
            self.truncated = true;
            return Ok(());
        }
        self.listed += 1;
        let relative = path.to_str().ok_or(io::ErrorKind::InvalidData)?;
        let bytes = regular_bytes(dir, name, stat, MAX_FILE_BYTES)?;
        self.out.files.insert(relative.to_owned(), version(&bytes));
        Ok(())
    }
}

struct Rules<'a> {
    parent: Option<&'a Rules<'a>>,
    matchers: [Gitignore; RULE_FILES.len()],
}

impl Rules<'_> {
    fn excludes(&self, path: &Path, is_dir: bool) -> bool {
        (0..RULE_FILES.len())
            .find_map(|index| {
                std::iter::successors(Some(self), |rules| rules.parent)
                    .map(|rules| rules.matchers[index].matched(path, is_dir))
                    .find(|decision| !decision.is_none())
            })
            .is_some_and(|decision| decision.is_ignore())
    }
}

fn ignore_rules(root: &Path, dir: &Directory, name: &str) -> io::Result<Gitignore> {
    let Some(bytes) = path_bytes(dir, name, MAX_RULE_BYTES)? else {
        return Ok(Gitignore::empty());
    };
    let text = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
    let mut builder = GitignoreBuilder::new(root);
    for line in text.trim_start_matches('\u{feff}').lines() {
        builder.add_line(None, line).map_err(io::Error::other)?;
    }
    builder.build().map_err(io::Error::other)
}

/// 问题面板读取当前文件版本时也用同一文件类型、身份和读取上限。
pub(super) fn file_version(dir: &Directory, path: &str) -> Option<FileVersion> {
    path_bytes(dir, path, MAX_FILE_BYTES)
        .ok()
        .flatten()
        .map(|bytes| version(&bytes))
}

fn path_bytes(dir: &Directory, path: &str, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let at = match dir.at(path) {
        Ok(at) => at,
        Err(error) if missing_parent(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    at.stat()?
        .map(|stat| regular_bytes(&at.parent, at.name, &stat, limit))
        .transpose()
}

fn regular_bytes(
    dir: &Directory,
    name: impl rustix::path::Arg,
    stat: &Stat,
    limit: u64,
) -> io::Result<Vec<u8>> {
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile || stat.st_size as u64 > limit
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    dir.read_file(name, stat, limit)
}

/// 两次清单之间：内容改变或消失的路径，以及新出现的路径（各按路径排序）。
pub fn drift(before: &Manifest, after: &Manifest) -> (Vec<String>, Vec<String>) {
    let changed = before
        .files
        .iter()
        .filter(|(path, v)| after.files.get(*path) != Some(v))
        .map(|(path, _)| path.clone())
        .collect();
    let created = after
        .files
        .keys()
        .filter(|path| !before.files.contains_key(*path))
        .cloned()
        .collect();
    (changed, created)
}
