//! 写入前基线的捕获：已有内容原样保存、保护范围（排除与缺口）如实列出、不能准确保护时不完整。
//! 只用临时目录与合成秘密；不读取真实用户目录。

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::data_area::AppDataArea;
use crate::redact::REDACTED;
use crate::test_support::{SYNTHETIC_UPSTREAM_KEY, all_file_bytes, contains};

struct Fx {
    _data: tempfile::TempDir,
    data: PathBuf,
    _project: tempfile::TempDir,
    root: PathBuf,
    blobs: BlobStore,
    secrets: Redactor,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    Fx {
        data: data.path().to_path_buf(),
        _data: data,
        root: project.path().canonicalize().unwrap(),
        _project: project,
        blobs: BlobStore::new(area),
        secrets: Redactor::new([SYNTHETIC_UPSTREAM_KEY.to_owned()]),
    }
}

impl Fx {
    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn capture(&self) -> Capture {
        self.capture_with(&|_| {})
    }

    fn capture_with(&self, after_read: &dyn Fn(&Path)) -> Capture {
        capture(&self.root, &self.secrets, &self.blobs, after_read).unwrap()
    }

    fn entry<'a>(capture: &'a Capture, path: &str) -> &'a Entry {
        capture
            .entries
            .iter()
            .find(|e| e.path == path)
            .unwrap_or_else(|| panic!("{path} in the baseline: {capture:?}"))
    }

    fn content(&self, capture: &Capture, path: &str) -> Vec<u8> {
        match &Self::entry(capture, path).kind {
            EntryKind::File(blob) => self.blobs.get(blob.id()).unwrap(),
            other => panic!("{path} is not a file: {other:?}"),
        }
    }

    fn saved(&self) -> Vec<(PathBuf, Vec<u8>)> {
        all_file_bytes(&self.data.join("blobs"))
    }
}

fn paths(capture: &Capture) -> Vec<&str> {
    capture.entries.iter().map(|e| e.path.as_str()).collect()
}

fn gaps(capture: &Capture) -> Vec<(&str, &GapReason)> {
    capture
        .gaps
        .iter()
        .map(|g| (g.path.as_str(), &g.reason))
        .collect()
}

fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    all_file_bytes(root)
}

#[test]
fn existing_content_is_captured_byte_for_byte_with_its_metadata_and_nothing_is_written_to_the_workspace()
 {
    let fx = fx();
    fx.write("README.md", b"# user notes\r\nkept as is\n");
    let binary: Vec<u8> = (0..=255).collect();
    fx.write("assets/logo.bin", &binary);
    fx.write("empty.txt", b"");
    let script = fx.write("bin/run.sh", b"#!/bin/sh\necho hi\n");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o751)).unwrap();
    std::os::unix::fs::symlink("../outside/secret-dir", fx.root.join("link")).unwrap();
    fs::hard_link(fx.root.join("README.md"), fx.root.join("same-inode.md")).unwrap();
    fs::create_dir(fx.root.join("empty-dir")).unwrap();
    let before = tree(&fx.root);

    let captured = fx.capture();

    assert!(captured.complete(), "{captured:?}");
    assert_eq!(
        paths(&captured),
        [
            "README.md",
            "assets",
            "assets/logo.bin",
            "bin",
            "bin/run.sh",
            "empty-dir",
            "empty.txt",
            "link",
            "same-inode.md"
        ]
    );
    assert_eq!(
        fx.content(&captured, "README.md"),
        b"# user notes\r\nkept as is\n"
    );
    assert_eq!(fx.content(&captured, "assets/logo.bin"), binary);
    assert_eq!(fx.content(&captured, "empty.txt"), b"");
    assert_eq!(
        fx.content(&captured, "same-inode.md"),
        b"# user notes\r\nkept as is\n",
        "a hard link is kept as an independent file"
    );
    let run = Fx::entry(&captured, "bin/run.sh");
    assert_eq!(run.mode, 0o751);
    let seen = fs::metadata(&script).unwrap();
    assert_eq!(
        run.modified_ns,
        seen.mtime() * 1_000_000_000 + seen.mtime_nsec()
    );
    assert_eq!(
        Fx::entry(&captured, "link").kind,
        EntryKind::Symlink("../outside/secret-dir".into()),
        "the link itself, not followed"
    );
    assert_eq!(Fx::entry(&captured, "empty-dir").kind, EntryKind::Directory);
    assert_eq!(
        tree(&fx.root),
        before,
        "capturing writes nothing into the Workspace"
    );
    assert!(
        !fx.root.join(".git").exists(),
        "no shadow Git is created in the Workspace"
    );
}

#[test]
fn ignored_files_are_protected_and_only_git_metadata_and_dependencies_are_excluded() {
    let fx = fx();
    fx.write(".gitignore", b"notes.txt\nbuild/\n.env.local\n");
    fx.write("notes.txt", b"user notes the ignore file names");
    fx.write("build/out.js", b"hand-edited output");
    fx.write(".env.local", b"LOCAL=1\n");
    fx.write(".git/HEAD", b"ref: refs/heads/main\n");
    fx.write("node_modules/left-pad/index.js", b"module.exports = 1;\n");
    fx.write("packages/web/node_modules/x/y.js", b"x");
    fx.write("packages/web/.git", b"gitdir: ../../.git/worktrees/web\n");
    fx.write(
        "packages/web/src/node_modules",
        b"a file that only has the name",
    );

    let captured = fx.capture();

    assert!(captured.complete(), "{captured:?}");
    for kept in [
        ".gitignore",
        "notes.txt",
        "build/out.js",
        ".env.local",
        "packages/web/src/node_modules",
    ] {
        assert!(
            paths(&captured).contains(&kept),
            "{kept} is protected: {captured:?}"
        );
    }
    let excluded: Vec<(&str, ExclusionRule)> = captured
        .exclusions
        .iter()
        .map(|e| (e.path.as_str(), e.rule))
        .collect();
    assert_eq!(
        excluded,
        [
            (".git", ExclusionRule::GitMetadata),
            ("node_modules", ExclusionRule::Dependencies),
            ("packages/web/.git", ExclusionRule::GitMetadata),
            ("packages/web/node_modules", ExclusionRule::Dependencies),
        ]
    );
    assert!(
        paths(&captured)
            .iter()
            .all(|p| !p.contains("node_modules/") && !p.starts_with(".git/")),
        "nothing inside an excluded directory is captured: {captured:?}"
    );
}

#[test]
fn a_file_changed_while_it_was_read_leaves_a_gap_and_no_saved_version() {
    let fx = fx();
    let target = fx.write("src/app.ts", b"export const a = 1;\n");
    fx.write("src/other.ts", b"export const b = 2;\n");

    let captured = fx.capture_with(&|read| {
        if read == target {
            fs::write(read, b"export const a = 2; // edited meanwhile\n").unwrap();
        }
    });

    assert!(!captured.complete());
    assert_eq!(
        gaps(&captured),
        [("src/app.ts", &GapReason::ChangedDuringCapture)]
    );
    assert!(
        !paths(&captured).contains(&"src/app.ts"),
        "an unconfirmed version is not part of the baseline"
    );
    assert_eq!(
        fx.content(&captured, "src/other.ts"),
        b"export const b = 2;\n"
    );
    assert!(
        fx.saved()
            .iter()
            .all(|(_, bytes)| !contains(bytes, "export const a")),
        "neither version of the changed file was saved"
    );
}

#[test]
fn entries_added_or_removed_while_a_directory_was_captured_leave_a_gap_on_that_directory() {
    let fx = fx();
    let first = fx.write("src/a.ts", b"a");
    fx.write("src/b.ts", b"b");
    let added = fx.root.join("src/late.ts");

    let captured = fx.capture_with(&|read| {
        if read == first {
            fs::write(&added, b"created during capture").unwrap();
            fs::remove_file(read.with_file_name("b.ts")).unwrap();
        }
    });

    assert!(!captured.complete());
    assert_eq!(
        gaps(&captured),
        [
            ("src/b.ts", &GapReason::ChangedDuringCapture),
            ("src", &GapReason::ChangedDuringCapture),
        ]
    );
}

#[test]
fn oversized_special_and_unreadable_objects_are_gaps_not_silently_skipped() {
    let fx = fx();
    let big = fs::File::create(fx.root.join("video.mov")).unwrap();
    big.set_len(MAX_FILE_BYTES + 1).unwrap();
    fx.write("fits.bin", &[0u8; 16]);
    let fifo = std::ffi::CString::new(fx.root.join("pipe").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let locked_file = fx.write("locked.txt", b"no read permission");
    fs::set_permissions(&locked_file, fs::Permissions::from_mode(0o000)).unwrap();
    let locked_dir = fx.root.join("private");
    fs::create_dir(&locked_dir).unwrap();
    fx.write("private/inside.txt", b"x");
    fs::set_permissions(&locked_dir, fs::Permissions::from_mode(0o000)).unwrap();

    let captured = fx.capture();
    fs::set_permissions(&locked_dir, fs::Permissions::from_mode(0o700)).unwrap();

    assert!(!captured.complete());
    let denied = GapReason::Unreadable {
        detail: "Permission denied (os error 13)".into(),
    };
    assert_eq!(
        gaps(&captured),
        [
            ("locked.txt", &denied),
            (
                "pipe",
                &GapReason::SpecialFile {
                    file_type: "fifo".into()
                }
            ),
            ("private", &denied),
            (
                "video.mov",
                &GapReason::TooLarge {
                    bytes: MAX_FILE_BYTES + 1,
                    limit: MAX_FILE_BYTES
                }
            ),
        ]
    );
    assert_eq!(fx.content(&captured, "fits.bin"), [0u8; 16]);
    assert_eq!(
        fx.saved().len(),
        1,
        "only the file that fits was saved: {:?}",
        fx.saved()
    );
}

#[test]
fn content_names_and_link_targets_holding_a_known_secret_are_never_saved_and_leave_gaps() {
    let fx = fx();
    fx.write(
        ".env",
        format!("API_KEY={SYNTHETIC_UPSTREAM_KEY}\n").as_bytes(),
    );
    fx.write(
        &format!("keys/{SYNTHETIC_UPSTREAM_KEY}.txt"),
        b"named after the key",
    );
    std::os::unix::fs::symlink(
        format!("/tmp/{SYNTHETIC_UPSTREAM_KEY}"),
        fx.root.join("key-link"),
    )
    .unwrap();
    fx.write("app.ts", b"export {};\n");

    let captured = fx.capture();

    assert!(!captured.complete(), "safe and exact cannot both hold");
    assert_eq!(
        gaps(&captured),
        [
            (".env", &GapReason::SecretContent),
            ("key-link", &GapReason::SecretContent),
            (
                format!("keys/{REDACTED}.txt").as_str(),
                &GapReason::SecretContent
            ),
        ]
    );
    assert_eq!(paths(&captured), ["app.ts", "keys"]);
    for (path, bytes) in fx.saved() {
        assert!(
            !contains(&bytes, SYNTHETIC_UPSTREAM_KEY),
            "{} holds the secret",
            path.display()
        );
        assert!(
            !contains(&bytes, REDACTED),
            "no redacted stand-in is saved as if it were the file"
        );
    }
}

#[test]
fn a_link_whose_target_is_not_utf8_is_a_gap() {
    use std::os::unix::ffi::OsStrExt;
    let fx = fx();
    let target = std::ffi::OsStr::from_bytes(b"target-\xff");
    std::os::unix::fs::symlink(target, fx.root.join("odd-link")).unwrap();

    let captured = fx.capture();

    assert_eq!(gaps(&captured), [("odd-link", &GapReason::NonUtf8Name)]);
}

#[test]
fn a_blob_store_that_cannot_save_is_an_error_not_a_gap() {
    let fx = fx();
    fx.write("a.txt", b"payload to save");
    fx.blobs.fail_puts_containing_for_test("payload");

    let result = capture(&fx.root, &fx.secrets, &fx.blobs, &|_| {});

    assert!(result.is_err(), "{result:?}");
}

#[test]
fn a_workspace_root_that_cannot_be_read_is_a_gap_on_the_root() {
    let fx = fx();
    let gone = fx.root.join("missing");

    let captured = capture(&gone, &fx.secrets, &fx.blobs, &|_| {}).unwrap();

    assert!(matches!(
        gaps(&captured)[..],
        [(".", GapReason::Unreadable { .. })]
    ));
}
