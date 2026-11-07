//! Bound directory access for checkpoint capture, live review and restore.
//! A path component is resolved at most once per open. Children are accessed
//! relative to that directory, even if an external writer renames it.

use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::{Component, Path};

use durio_platform::DirectoryIdentity;
use rustix::fs::{self, AtFlags, CWD, Dir, Mode, OFlags, Stat};
use rustix::io::Errno;
use rustix::path::Arg;
use serde::{Deserialize, Serialize};

const SEARCH: OFlags = OFlags::from_bits_retain(libc::O_SEARCH as u32);

/// Checkpoint root together with the identity from its Workspace registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegisteredRoot {
    pub(crate) path: String,
    pub(crate) identity: Option<DirectoryIdentity>,
}

impl RegisteredRoot {
    pub(crate) fn open(&self) -> io::Result<Directory> {
        let path = Path::new(&self.path);
        let dir = Directory::absolute(path)
            .map_err(|error| io::Error::other(format!("Workspace 根目录无法打开：{error}")))?;
        crate::workspace::check_identity(path, self.identity, &dir.0.metadata()?).map_err(
            |problem| io::Error::other(format!("Workspace 根目录无法确认（{problem:?}）")),
        )?;
        Ok(dir)
    }
}

#[derive(Debug)]
pub(crate) struct Directory(File);

impl AsFd for Directory {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Directory {
    fn open_at(parent: impl AsFd, name: impl Arg, access: OFlags) -> io::Result<Self> {
        let flags = access | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        Ok(Self(File::from(fs::openat(
            parent,
            name,
            flags,
            Mode::empty(),
        )?)))
    }

    fn absolute(path: &Path) -> io::Result<Self> {
        let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let mut parts = parent.components();
        if parts.next() != Some(Component::RootDir) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let parent = parts.try_fold(
            Self::open_at(CWD, "/", SEARCH)?,
            |parent, part| match part {
                Component::Normal(name) => Self::open_at(&parent, name, SEARCH),
                _ => Err(io::ErrorKind::InvalidInput.into()),
            },
        )?;
        parent.child(name)
    }

    #[cfg(test)]
    pub(crate) fn open_for_test(path: &Path) -> io::Result<Self> {
        Self::open_at(CWD, path, OFlags::RDONLY)
    }

    pub(crate) fn child(&self, name: impl Arg) -> io::Result<Self> {
        Self::open_at(self, name, OFlags::RDONLY)
    }

    pub(crate) fn stat(&self) -> io::Result<Stat> {
        Ok(fs::fstat(self)?)
    }

    pub(crate) fn entries(&self) -> io::Result<Vec<CString>> {
        let mut names = Vec::new();
        for entry in Dir::read_from(self)? {
            let entry = entry?;
            let name = entry.file_name();
            if !matches!(name.to_bytes(), b"." | b"..") {
                names.push(name.to_owned());
            }
        }
        names.sort();
        Ok(names)
    }

    pub(crate) fn at<'a>(&self, relative: &'a str) -> io::Result<EntryAt<'a>> {
        let mut parent = Self(self.0.try_clone()?);
        let mut parts = relative.split('/').peekable();
        while let Some(name) = parts.next() {
            if matches!(name, "" | "." | "..") {
                break;
            }
            if parts.peek().is_none() {
                return Ok(EntryAt { parent, name });
            }
            parent = Self::open_at(&parent, name, SEARCH)?;
        }
        Err(io::ErrorKind::InvalidInput.into())
    }

    pub(crate) fn entry_stat(&self, name: impl Arg) -> io::Result<Option<Stat>> {
        match fs::statat(self, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => Ok(Some(stat)),
            Err(Errno::NOENT) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub(crate) fn read_file(
        &self,
        name: impl Arg,
        expected: &Stat,
        limit: u64,
    ) -> io::Result<Vec<u8>> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = File::from(fs::openat(self, name, flags, Mode::empty())?);
        require_version(expected, Some(&fs::fstat(&file)?))?;
        let mut bytes = Vec::new();
        (&file).take(limit + 1).read_to_end(&mut bytes)?;
        require_version(expected, Some(&fs::fstat(&file)?))?;
        if bytes.len() as u64 != expected.st_size as u64 {
            return Err(Errno::STALE.into());
        }
        Ok(bytes)
    }

    pub(crate) fn read_link(&self, name: impl Arg) -> io::Result<CString> {
        Ok(fs::readlinkat(self, name, Vec::new())?)
    }
}

/// The parent is already open. The leaf is a single component from a checkpoint path.
pub(crate) struct EntryAt<'a> {
    pub(crate) parent: Directory,
    pub(crate) name: &'a str,
}

impl EntryAt<'_> {
    pub(crate) fn stat(&self) -> io::Result<Option<Stat>> {
        self.parent.entry_stat(self.name)
    }
}

/// Unlike a content digest, this distinguishes new objects at the same path.
/// A device number change makes an older identity unusable, even on the same volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ObjectIdentity {
    device: i32,
    inode: u64,
    generation: u32,
    birth: (i64, i64),
}

impl From<&Stat> for ObjectIdentity {
    fn from(stat: &Stat) -> Self {
        Self {
            device: stat.st_dev,
            inode: stat.st_ino,
            generation: stat.st_gen,
            birth: (stat.st_birthtime, stat.st_birthtime_nsec),
        }
    }
}

pub(crate) fn require_version(expected: &Stat, now: Option<&Stat>) -> io::Result<()> {
    if now.is_some_and(|now| version_fields(expected) == version_fields(now)) {
        Ok(())
    } else {
        Err(Errno::STALE.into())
    }
}

fn version_fields(stat: &Stat) -> (ObjectIdentity, i64, (i64, i64), (i64, i64)) {
    (
        stat.into(),
        stat.st_size,
        (stat.st_mtime, stat.st_mtime_nsec),
        (stat.st_ctime, stat.st_ctime_nsec),
    )
}

pub(crate) fn missing_parent(error: &io::Error) -> bool {
    [Errno::NOENT, Errno::NOTDIR, Errno::LOOP]
        .into_iter()
        .any(|errno| error.raw_os_error() == Some(errno.raw_os_error()))
}
