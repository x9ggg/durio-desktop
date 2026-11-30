//! 打开、编辑并保存文件：在临时目录、合成主目录与临时应用数据区上，经宿主入口 [`Editor`] 打开当前 Workspace
//! 的文件，再以编辑缓冲保存；核对内容、文件类型、版本核对与写入失败，以及磁盘上实际留下的字节。

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    CheckFile, DiskState, FileContent, FileProblem, FileRefusal, FileVersion, LargeLimit,
    LineEnding, OpenFile, OpenedFile, ReadOnly, SaveAs, SaveAsOutcome, SaveConflict, SaveFile,
    SaveOutcome, TextEncoding,
};
use sha2::{Digest, Sha256};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::CoreStore;
use crate::workspace::{ProtectedDirs, Workbench};

struct Fx {
    _base: tempfile::TempDir,
    home: PathBuf,
    area: Arc<AppDataArea>,
    /// 与 Workspace 并列、在它之外的目录。
    outside: PathBuf,
    /// 当前 Workspace 的根目录（真实路径）。
    ws: PathBuf,
    workbench: Arc<Workbench>,
    editor: Editor,
    buffers: Arc<Buffers>,
}

/// 已打开 `ws` 为当前 Workspace 的宿主。
async fn fx() -> Fx {
    let fx = bare();
    let ws = fx.ws.clone();
    let opened = fx.workbench.open(async move { Ok(Some(ws)) }).await;
    assert!(
        matches!(opened, durio_protocol::app::OpenWorkspace::Opened { .. }),
        "the workspace folder opens: {opened:?}"
    );
    fx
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
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let workbench = Arc::new(Workbench::new(
        store,
        ProtectedDirs::new(&home, area.root()),
    ));
    let buffers = Buffers::new(workbench.store().clone(), Arc::new(|_| {}));
    Fx {
        _base: base,
        home,
        area,
        outside,
        ws,
        editor: Editor::new(workbench.clone(), WriteCoordinator::new()),
        workbench,
        buffers,
    }
}

impl Fx {
    /// 在 Workspace 内写入 `rel`（含上级目录），返回其绝对路径。
    fn put(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.ws.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn open_as(&self, path: &str, as_text: bool) -> OpenFile {
        self.editor.open(path, as_text).unwrap()
    }

    fn opened(&self, path: &str) -> OpenedFile {
        match self.open_as(path, false) {
            OpenFile::Opened { file } => file,
            other => panic!("expected {path} to open: {other:?}"),
        }
    }

    fn refused(&self, path: &str) -> FileRefusal {
        match self.open_as(path, false) {
            OpenFile::NotOpened { reason, .. } => reason,
            other => panic!("expected {path} not to open: {other:?}"),
        }
    }

    /// 以 `file` 为依据保存缓冲 `text`。
    fn save(&self, file: &OpenedFile, text: &str, eol: LineEnding) -> SaveOutcome {
        self.save_on(file, &file.version.sha256, text, eol)
    }

    fn save_on(&self, file: &OpenedFile, base: &str, text: &str, eol: LineEnding) -> SaveOutcome {
        self.editor
            .save(&SaveFile {
                workspace_id: file.workspace_id.clone(),
                path: file.path.clone(),
                target: file.target.clone(),
                base: base.to_owned(),
                text: text.to_owned(),
                eol,
                decision: None,
            })
            .unwrap()
    }
}

fn version(bytes: &[u8]) -> FileVersion {
    FileVersion {
        sha256: Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        size: bytes.len() as u64,
    }
}

struct Text {
    text: String,
    encoding: Option<TextEncoding>,
    eol: LineEnding,
    mixed_eol: bool,
    read_only: Option<ReadOnly>,
}

fn text(file: &OpenedFile) -> Text {
    match &file.content {
        FileContent::Text {
            text,
            encoding,
            eol,
            mixed_eol,
            read_only,
        } => Text {
            text: text.clone(),
            encoding: *encoding,
            eol: *eol,
            mixed_eol: *mixed_eol,
            read_only: *read_only,
        },
        other => panic!("expected text: {other:?}"),
    }
}

fn saved(outcome: SaveOutcome) -> FileVersion {
    match outcome {
        SaveOutcome::Saved { version } => version,
        other => panic!("expected the save to succeed: {other:?}"),
    }
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn shown(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_text_file_in_the_workspace_opens_editable_with_its_content_and_disk_version() {
    let fx = fx().await;
    let bytes = b"export const a = 1;\n";
    let path = fx.put("src/main.ts", bytes);

    let file = fx.opened("src/main.ts");

    assert_eq!(
        file.path,
        shown(&path),
        "a relative path is taken from the workspace root"
    );
    assert_eq!(file.target, shown(&path));
    assert_eq!(file.in_workspace.as_deref(), Some("src/main.ts"));
    assert_eq!(file.version, version(bytes));
    let t = text(&file);
    assert_eq!(t.text, "export const a = 1;\n");
    assert_eq!(t.encoding, Some(TextEncoding::Utf8));
    assert_eq!(t.eol, LineEnding::Lf);
    assert!(!t.mixed_eol);
    assert_eq!(
        t.read_only, None,
        "a decodable file in the workspace is editable"
    );
    assert_eq!(
        fx.opened(&shown(&path)),
        file,
        "the absolute path opens the same file"
    );
}

#[tokio::test]
async fn saving_writes_the_buffer_and_reports_the_disk_version_it_wrote() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");

    let written = saved(fx.save(&file, "one\ntwo\n", LineEnding::Lf));

    assert_eq!(std::fs::read(&path).unwrap(), b"one\ntwo\n");
    assert_eq!(written, version(b"one\ntwo\n"));
    assert_eq!(
        fx.opened("notes.md").version,
        written,
        "the disk now holds that version"
    );
}

#[tokio::test]
async fn a_save_based_on_a_version_the_disk_no_longer_holds_writes_nothing_until_the_user_overwrites_that_version()
 {
    let fx = fx().await;
    let path = fx.put("app.ts", b"mine\n");
    let file = fx.opened("app.ts");
    std::fs::write(&path, b"theirs\n").unwrap();

    let conflict = fx.save(&file, "my edit\n", LineEnding::Lf);

    assert_eq!(
        conflict,
        SaveOutcome::Conflict {
            conflict: SaveConflict::Changed {
                current: version(b"theirs\n")
            }
        }
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"theirs\n",
        "nothing written"
    );

    // 用户明确选择覆盖：以冲突时看到的版本为依据再保存。
    let written = saved(fx.save_on(
        &file,
        &version(b"theirs\n").sha256,
        "my edit\n",
        LineEnding::Lf,
    ));
    assert_eq!(written, version(b"my edit\n"));
    assert_eq!(std::fs::read(&path).unwrap(), b"my edit\n");

    // 一次保存之后，旧依据不再成立。
    assert!(matches!(
        fx.save(&file, "stale\n", LineEnding::Lf),
        SaveOutcome::Conflict {
            conflict: SaveConflict::Changed { .. }
        }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"my edit\n");
}

#[tokio::test]
async fn a_file_deleted_on_disk_is_a_conflict_and_is_not_recreated() {
    let fx = fx().await;
    let path = fx.put("gone.txt", b"x\n");
    let file = fx.opened("gone.txt");
    std::fs::remove_file(&path).unwrap();

    assert_eq!(
        fx.save(&file, "x\ny\n", LineEnding::Lf),
        SaveOutcome::Conflict {
            conflict: SaveConflict::Deleted
        }
    );
    assert!(!path.exists(), "the deleted file is not written back");
}

#[tokio::test]
async fn a_link_that_now_points_at_another_file_is_a_conflict_and_neither_file_changes() {
    let fx = fx().await;
    let a = fx.put("a.txt", b"a\n");
    let b = fx.put("b.txt", b"b\n");
    let link = fx.ws.join("current.txt");
    symlink(&a, &link).unwrap();
    let file = fx.opened("current.txt");
    assert_eq!(file.path, shown(&link));
    assert_eq!(file.target, shown(&a), "a link opens its target");
    assert_eq!(file.in_workspace.as_deref(), Some("a.txt"));

    std::fs::remove_file(&link).unwrap();
    symlink(&b, &link).unwrap();

    assert_eq!(
        fx.save(&file, "edited\n", LineEnding::Lf),
        SaveOutcome::Conflict {
            conflict: SaveConflict::Retargeted { now: shown(&b) }
        }
    );
    assert_eq!(std::fs::read(&a).unwrap(), b"a\n");
    assert_eq!(std::fs::read(&b).unwrap(), b"b\n");
}

#[tokio::test]
async fn a_file_without_write_permission_fails_to_save_and_the_disk_keeps_its_version() {
    let fx = fx().await;
    let path = fx.put("locked.txt", b"keep\n");
    let file = fx.opened("locked.txt");
    set_mode(&path, 0o444);

    let outcome = fx.save(&file, "lost?\n", LineEnding::Lf);

    set_mode(&path, 0o644);
    let SaveOutcome::WriteFailed {
        problem: FileProblem::PermissionDenied { detail },
        disk,
    } = outcome
    else {
        panic!("expected a permission failure: {outcome:?}");
    };
    assert!(detail.contains("ermission denied"), "{detail}");
    assert_eq!(
        disk,
        Some(version(b"keep\n")),
        "the disk still holds the base version"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"keep\n");
}

#[tokio::test]
async fn a_file_that_cannot_be_read_back_for_the_version_check_is_refused_and_not_written() {
    let fx = fx().await;
    let path = fx.put("write-only.txt", b"secret\n");
    let file = fx.opened("write-only.txt");
    set_mode(&path, 0o200);

    let outcome = fx.save(&file, "blind\n", LineEnding::Lf);

    set_mode(&path, 0o644);
    assert!(
        matches!(
            outcome,
            SaveOutcome::Refused {
                reason: FileRefusal::Unreadable {
                    problem: FileProblem::PermissionDenied { .. }
                }
            }
        ),
        "{outcome:?}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"secret\n");
}

#[tokio::test]
async fn crlf_and_a_utf8_bom_are_kept_when_saving_and_the_line_ending_can_be_switched() {
    let fx = fx().await;
    let path = fx.put("win.txt", b"\xEF\xBB\xBFa\r\nb\r\n");
    let file = fx.opened("win.txt");
    let t = text(&file);
    assert_eq!(t.text, "a\r\nb\r\n", "the BOM is not part of the text");
    assert_eq!(t.encoding, Some(TextEncoding::Utf8Bom));
    assert_eq!(t.eol, LineEnding::Crlf);
    assert!(!t.mixed_eol);

    let written = saved(fx.save(&file, "a\nb\nc\n", LineEnding::Crlf));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"\xEF\xBB\xBFa\r\nb\r\nc\r\n"
    );
    assert_eq!(written, version(b"\xEF\xBB\xBFa\r\nb\r\nc\r\n"));

    let again = fx.opened("win.txt");
    saved(fx.save(&again, "a\r\nb\rc\n", LineEnding::Lf));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"\xEF\xBB\xBFa\nb\nc\n",
        "every break becomes LF"
    );
}

#[tokio::test]
async fn mixed_line_endings_are_reported_with_the_dominant_one() {
    let fx = fx().await;
    fx.put("mixed.txt", b"a\r\nb\nc\r\n");
    fx.put("lone-cr.txt", b"a\nb\rc\n");
    fx.put("even.txt", b"a\r\nb\n");

    let t = text(&fx.opened("mixed.txt"));
    assert_eq!((t.eol, t.mixed_eol), (LineEnding::Crlf, true));
    let t = text(&fx.opened("lone-cr.txt"));
    assert_eq!((t.eol, t.mixed_eol), (LineEnding::Lf, true));
    let t = text(&fx.opened("even.txt"));
    assert_eq!(
        (t.eol, t.mixed_eol),
        (LineEnding::Lf, true),
        "one of each: mixed, and LF wins a tie"
    );
}

#[tokio::test]
async fn utf16_files_with_a_bom_open_as_text_and_are_saved_in_the_same_encoding() {
    let fx = fx().await;
    let le: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain("hé\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let be: Vec<u8> = [0xFE, 0xFF]
        .into_iter()
        .chain("hé\n".encode_utf16().flat_map(u16::to_be_bytes))
        .collect();
    let le_path = fx.put("le.txt", &le);
    let be_path = fx.put("be.txt", &be);

    let le_file = fx.opened("le.txt");
    let be_file = fx.opened("be.txt");
    assert_eq!(text(&le_file).text, "hé\n");
    assert_eq!(text(&le_file).encoding, Some(TextEncoding::Utf16LeBom));
    assert_eq!(text(&be_file).text, "hé\n");
    assert_eq!(text(&be_file).encoding, Some(TextEncoding::Utf16BeBom));

    saved(fx.save(&le_file, "ok\n", LineEnding::Lf));
    saved(fx.save(&be_file, "ok\n", LineEnding::Lf));
    let expect = |bom: [u8; 2], unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
        bom.into_iter()
            .chain("ok\n".encode_utf16().flat_map(unit))
            .collect()
    };
    assert_eq!(
        std::fs::read(&le_path).unwrap(),
        expect([0xFF, 0xFE], u16::to_le_bytes)
    );
    assert_eq!(
        std::fs::read(&be_path).unwrap(),
        expect([0xFE, 0xFF], u16::to_be_bytes)
    );
}

#[tokio::test]
async fn a_file_that_cannot_be_decoded_reliably_opens_read_only_and_saving_it_is_refused() {
    let fx = fx().await;
    let latin1 = b"caf\xE9\n";
    let path = fx.put("latin1.txt", latin1);
    let odd_utf16 = fx.put("odd.txt", &[0xFF, 0xFE, 0x41]);

    let file = fx.opened("latin1.txt");
    let t = text(&file);
    assert_eq!(t.encoding, None);
    assert_eq!(t.read_only, Some(ReadOnly::Undecodable));
    assert_eq!(
        t.text, "caf\u{FFFD}\n",
        "shown with the undecodable byte replaced"
    );
    assert_eq!(
        text(&fx.opened(&shown(&odd_utf16))).read_only,
        Some(ReadOnly::Undecodable)
    );

    assert_eq!(
        fx.save(&file, "café\n", LineEnding::Lf),
        SaveOutcome::ReadOnly {
            reason: ReadOnly::Undecodable
        }
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        latin1,
        "the original bytes are untouched"
    );
}

#[tokio::test]
async fn a_binary_file_gets_an_information_card_and_can_be_shown_as_read_only_text() {
    let fx = fx().await;
    // NUL 是二进制依据；样例不能同时含另一个控制字节而掩盖依据被替换。
    let bytes = b"\x7FELF\x00\x02text";
    let path = fx.put("tool.bin", bytes);

    let file = fx.opened("tool.bin");
    assert_eq!(
        file.content,
        FileContent::Binary,
        "a NUL byte selects the binary information card"
    );
    assert_eq!(file.version, version(bytes), "the card shows the real size");

    let OpenFile::Opened { file: as_text } = fx.open_as("tool.bin", true) else {
        panic!("opening a binary file as text succeeds");
    };
    let t = text(&as_text);
    assert_eq!(t.read_only, Some(ReadOnly::Binary));
    assert_eq!(t.encoding, None);
    assert!(t.text.contains("ELF"), "{:?}", t.text);
    assert_eq!(
        fx.save(&as_text, "patched", LineEnding::Lf),
        SaveOutcome::ReadOnly {
            reason: ReadOnly::Binary
        }
    );
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    fx.put("control.txt", b"text\x01still UTF-8\n");
    let control = text(&fx.opened("control.txt"));
    assert_eq!(control.text, "text\x01still UTF-8\n");
    assert_eq!(control.encoding, Some(TextEncoding::Utf8));
    assert_eq!(
        control.read_only, None,
        "a non-NUL control byte is not binary"
    );
}

#[tokio::test]
async fn an_image_is_previewed_from_its_bytes() {
    let fx = fx().await;
    let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR";
    fx.put("logo.png", png);
    let jpeg = b"\xFF\xD8\xFF\xE0\x00\x10JFIF";
    fx.put("photo.jpg", jpeg);

    assert_eq!(
        fx.opened("logo.png").content,
        FileContent::Image {
            mime: "image/png".to_owned(),
            data: "iVBORw0KGgoAAAANSUhEUg==".to_owned(),
        }
    );
    assert!(matches!(
        fx.opened("photo.jpg").content,
        FileContent::Image { ref mime, .. } if mime == "image/jpeg"
    ));
}

#[tokio::test]
async fn an_image_header_cannot_be_overwritten_by_a_text_save() {
    let fx = fx().await;
    // 宿主按文件头识别图片，不验证图片体是否能解码；这两个头本身也都是合法 UTF-8。
    for bytes in [b"GIF87a", b"GIF89a"] {
        let path = fx.put("picture.gif", bytes);
        let file = fx.opened("picture.gif");
        assert!(matches!(
            file.content,
            FileContent::Image { ref mime, .. } if mime == "image/gif"
        ));

        assert_eq!(
            fx.save(&file, "overwrite", LineEnding::Lf),
            SaveOutcome::ReadOnly {
                reason: ReadOnly::Binary
            },
            "a text save cannot overwrite a file classified as an image"
        );
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
}

#[tokio::test]
async fn a_webp_preview_requires_the_complete_header_and_the_webp_marker() {
    let fx = fx().await;
    // 只证明宿主的文件头分类，不把一个只有头的文件当作 WebView 可解码图片的证据。
    fx.put("header.webp", b"RIFF\x04\0\0\0WEBP");
    fx.put("other.riff", b"RIFF\x04\0\0\0WAVE");
    fx.put("short.riff", b"RIFF\x04\0\0\0WEB");

    assert_eq!(
        fx.opened("header.webp").content,
        FileContent::Image {
            mime: "image/webp".to_owned(),
            data: "UklGRgQAAABXRUJQ".to_owned(),
        },
        "the complete 12-byte WebP header is recognized"
    );
    assert_eq!(
        fx.opened("other.riff").content,
        FileContent::Binary,
        "a different RIFF container is not a WebP image"
    );
    assert_eq!(
        fx.opened("short.riff").content,
        FileContent::Binary,
        "a partial WebP marker does not identify an image"
    );
}

#[tokio::test]
async fn image_previews_respect_the_text_request_and_the_byte_limit() {
    let fx = fx().await;
    let png = b"\x89PNG\r\n\x1a\n\0";
    fx.put("picture.png", png);
    let OpenFile::Opened { file } = fx.open_as("picture.png", true) else {
        panic!("an image can be requested as read-only text");
    };
    assert_eq!(text(&file).read_only, Some(ReadOnly::Binary));
    assert_eq!(text(&file).encoding, None);

    let large = fx.put("large.png", png);
    std::fs::OpenOptions::new()
        .write(true)
        .open(large)
        .unwrap()
        .set_len(20 * 1024 * 1024 + 1)
        .unwrap();
    let file = fx.opened("large.png");
    assert_eq!(file.version.size, 20 * 1024 * 1024 + 1);
    assert_eq!(
        file.content,
        FileContent::Binary,
        "an image above the preview limit falls back to its binary information card"
    );
}

#[tokio::test]
async fn a_file_at_the_editing_byte_limit_remains_editable_and_can_be_saved() {
    let fx = fx().await;
    // 20 MiB，20,480 行，每行 1,023 字符：另外两个只读阈值均未触发。
    let bytes = format!("{}\n", "a".repeat(1023)).repeat(20 * 1024);
    let path = fx.put("at-limit.txt", bytes.as_bytes());

    let file = fx.opened("at-limit.txt");
    assert_eq!(file.version.size, 20 * 1024 * 1024);
    assert_eq!(text(&file).read_only, None, "20 MiB is still editable");
    assert_eq!(text(&file).encoding, Some(TextEncoding::Utf8));
    assert_eq!(
        saved(fx.save(&file, "edited\n", LineEnding::Lf)),
        version(b"edited\n")
    );
    assert_eq!(std::fs::read(path).unwrap(), b"edited\n");
}

#[tokio::test]
async fn a_file_over_an_editing_limit_opens_as_read_only_plain_text_and_cannot_be_saved() {
    let fx = fx().await;
    fx.put("many-lines.txt", "x\n".repeat(300_001).as_bytes());
    fx.put("long-line.txt", "y".repeat(20_001).as_bytes());
    fx.put("just-fits.txt", "z".repeat(20_000).as_bytes());
    fx.put("lines-fit.txt", "x\n".repeat(300_000).as_bytes());
    let big = fx.ws.join("big.log");
    let mut bytes = "a".repeat(20 * 1024 * 1024).into_bytes();
    bytes.push(b'\n');
    std::fs::write(&big, &bytes).unwrap();

    let lines = fx.opened("many-lines.txt");
    assert_eq!(
        text(&lines).read_only,
        Some(ReadOnly::Large {
            limit: LargeLimit::Lines
        })
    );
    assert_eq!(
        text(&fx.opened("long-line.txt")).read_only,
        Some(ReadOnly::Large {
            limit: LargeLimit::LineLength
        })
    );
    assert_eq!(text(&fx.opened("just-fits.txt")).read_only, None);
    assert_eq!(text(&fx.opened("lines-fit.txt")).read_only, None);
    assert_eq!(
        text(&fx.opened("big.log")).read_only,
        Some(ReadOnly::Large {
            limit: LargeLimit::Bytes
        })
    );
    assert!(matches!(
        fx.save(&lines, "x\n", LineEnding::Lf),
        SaveOutcome::ReadOnly {
            reason: ReadOnly::Large { .. }
        }
    ));
}

#[tokio::test]
async fn a_file_over_the_opening_limit_is_refused_without_being_read() {
    let fx = fx().await;
    let huge = fx.ws.join("huge.bin");
    let file = std::fs::File::create(&huge).unwrap();
    file.set_len(100 * 1024 * 1024 + 1).unwrap();
    // 读不了也要按大小拒绝：说明没有读取内容。
    set_mode(&huge, 0o000);

    let reason = fx.refused("huge.bin");

    set_mode(&huge, 0o644);
    assert_eq!(
        reason,
        FileRefusal::TooLarge {
            size: 100 * 1024 * 1024 + 1,
            limit: 100 * 1024 * 1024
        }
    );
}

#[tokio::test]
async fn a_file_at_the_opening_limit_is_still_opened() {
    let fx = fx().await;
    let path = fx.ws.join("at-limit.bin");
    std::fs::File::create(path)
        .unwrap()
        .set_len(100 * 1024 * 1024)
        .unwrap();

    let file = fx.opened("at-limit.bin");

    assert_eq!(file.version.size, 100 * 1024 * 1024);
    assert_eq!(file.content, FileContent::Binary);
}

#[tokio::test]
async fn a_file_outside_the_workspace_opens_read_only_and_saving_it_is_refused() {
    let fx = fx().await;
    let path = fx.outside.join("readme.txt");
    std::fs::write(&path, b"outside\n").unwrap();

    let file = fx.opened(&shown(&path));

    assert_eq!(file.in_workspace, None);
    assert_eq!(text(&file).read_only, Some(ReadOnly::OutsideWorkspace));
    assert_eq!(text(&file).encoding, Some(TextEncoding::Utf8));
    assert_eq!(
        fx.save(&file, "changed\n", LineEnding::Lf),
        SaveOutcome::ReadOnly {
            reason: ReadOnly::OutsideWorkspace
        }
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"outside\n");
}

#[tokio::test]
async fn a_link_in_the_workspace_to_a_file_outside_it_opens_read_only_and_names_its_target() {
    let fx = fx().await;
    let target = fx.outside.join("shared.txt");
    std::fs::write(&target, b"shared\n").unwrap();
    symlink(&target, fx.ws.join("shared.txt")).unwrap();

    let file = fx.opened("shared.txt");

    assert_eq!(file.path, shown(&fx.ws.join("shared.txt")));
    assert_eq!(file.target, shown(&target));
    assert_eq!(file.in_workspace, None);
    assert_eq!(text(&file).read_only, Some(ReadOnly::OutsideWorkspace));
    assert_eq!(
        fx.save(&file, "x\n", LineEnding::Lf),
        SaveOutcome::ReadOnly {
            reason: ReadOnly::OutsideWorkspace
        }
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"shared\n");
}

#[tokio::test]
async fn files_in_control_data_are_refused_without_being_read_even_through_a_link() {
    let fx = fx().await;
    let store_file = fx.area.root().join("secret.db");
    std::fs::write(&store_file, b"control").unwrap();
    let keychain = fx.home.join("Library/Keychains/login.keychain-db");
    std::fs::write(&keychain, b"credentials").unwrap();
    symlink(&keychain, fx.ws.join("keys")).unwrap();
    // 读不了也要按禁区拒绝：说明判断在读取之前。
    set_mode(&store_file, 0o000);
    set_mode(&keychain, 0o000);

    let refusals = [
        fx.refused(&shown(&store_file)),
        fx.refused(&shown(&keychain)),
        fx.refused("keys"),
    ];

    set_mode(&store_file, 0o644);
    set_mode(&keychain, 0o644);
    assert_eq!(
        refusals,
        [
            FileRefusal::ControlData,
            FileRefusal::ControlData,
            FileRefusal::ControlData
        ]
    );
    assert_eq!(
        fx.editor.show(&shown(&keychain), true),
        Err("durio 不打开、也不在访达中显示应用数据区或系统凭证库中的文件".to_owned())
    );
}

#[tokio::test]
async fn a_save_aimed_at_control_data_is_refused_and_writes_nothing() {
    let fx = fx().await;
    let store_file = fx.area.root().join("forged.txt");
    std::fs::write(&store_file, b"control").unwrap();
    let request = SaveFile {
        workspace_id: None,
        path: shown(&store_file),
        target: shown(&store_file),
        base: version(b"control").sha256,
        text: "overwritten".to_owned(),
        eol: LineEnding::Lf,
        decision: None,
    };

    assert_eq!(
        fx.editor.save(&request).unwrap(),
        SaveOutcome::Refused {
            reason: FileRefusal::ControlData
        }
    );
    assert_eq!(std::fs::read(&store_file).unwrap(), b"control");
    let relative = SaveFile {
        path: "notes.md".to_owned(),
        ..request
    };
    assert_eq!(
        fx.editor.save(&relative).unwrap(),
        SaveOutcome::Refused {
            reason: FileRefusal::InvalidPath
        },
        "a save names the absolute path it opened"
    );
}

#[tokio::test]
async fn a_folder_a_missing_path_or_an_empty_path_is_not_opened() {
    let fx = fx().await;
    std::fs::create_dir(fx.ws.join("src")).unwrap();

    assert_eq!(fx.refused("src"), FileRefusal::NotAFile);
    assert!(matches!(
        fx.refused("nope.txt"),
        FileRefusal::Unreadable {
            problem: FileProblem::Missing { .. }
        }
    ));
    assert_eq!(fx.refused(""), FileRefusal::InvalidPath);
    let OpenFile::NotOpened { path, .. } = fx.open_as("nope.txt", false) else {
        unreachable!()
    };
    assert_eq!(
        path,
        Some(shown(&fx.ws.join("nope.txt"))),
        "the refusal names the path it tried"
    );
}

#[tokio::test]
async fn a_path_that_became_a_folder_is_not_saved_over() {
    let fx = fx().await;
    let path = fx.put("thing", b"file\n");
    let file = fx.opened("thing");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();

    assert_eq!(
        fx.save(&file, "x", LineEnding::Lf),
        SaveOutcome::Refused {
            reason: FileRefusal::NotAFile
        }
    );
    assert!(path.is_dir());
}

#[tokio::test]
async fn without_a_current_workspace_nothing_is_opened_or_saved() {
    let fx = bare();
    let path = fx.ws.join("a.txt");
    std::fs::write(&path, b"a\n").unwrap();

    assert_eq!(fx.refused(&shown(&path)), FileRefusal::NoWorkspace);
    let request = SaveFile {
        workspace_id: None,
        path: shown(&path),
        target: shown(&path),
        base: version(b"a\n").sha256,
        text: "b\n".to_owned(),
        eol: LineEnding::Lf,
        decision: None,
    };
    assert_eq!(
        fx.editor.save(&request).unwrap(),
        SaveOutcome::Refused {
            reason: FileRefusal::NoWorkspace
        }
    );
    assert_eq!(std::fs::read(&path).unwrap(), b"a\n");
}

#[tokio::test]
async fn files_of_a_workspace_whose_folder_became_unavailable_are_neither_opened_nor_saved() {
    let fx = fx().await;
    let path = fx.put("a.txt", b"a\n");
    let file = fx.opened("a.txt");
    let moved = fx.outside.join("ws-moved");
    std::fs::rename(&fx.ws, &moved).unwrap();
    // 原路径上换成另一个目录：这不是登记的 Workspace。
    std::fs::create_dir(&fx.ws).unwrap();
    std::fs::write(&path, b"a\n").unwrap();

    assert!(matches!(
        fx.refused("a.txt"),
        FileRefusal::WorkspaceUnavailable { .. }
    ));
    assert!(matches!(
        fx.save(&file, "b\n", LineEnding::Lf),
        SaveOutcome::Refused {
            reason: FileRefusal::WorkspaceUnavailable { .. }
        }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"a\n");
}

// —— 票 51：核对磁盘状态、另存为、保存的意图与结果分开记录 ——

impl Fx {
    fn check(&self, file: &OpenedFile) -> DiskState {
        self.editor.check(&CheckFile {
            path: file.path.clone(),
            target: file.target.clone(),
        })
    }

    fn save_as(
        &self,
        path: &str,
        text: &str,
        encoding: TextEncoding,
        eol: LineEnding,
    ) -> SaveAsOutcome {
        self.editor
            .save_as(
                &SaveAs {
                    workspace_id: None,
                    path: path.to_owned(),
                    text: text.to_owned(),
                    encoding,
                    eol,
                    decision: None,
                },
                &self.buffers,
            )
            .unwrap()
    }

    fn saves(&self) -> Vec<crate::store::SaveRow> {
        CoreStore::lock(self.workbench.store())
            .unwrap()
            .saves_for_test()
    }

    fn inject(&self, sql: &str) {
        CoreStore::lock(self.workbench.store())
            .unwrap()
            .inject_failure_for_test(sql);
    }
}

#[tokio::test]
async fn a_check_reports_what_the_disk_holds_now_and_never_writes() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");

    assert_eq!(
        fx.check(&file),
        DiskState::Present {
            version: version(b"one\n")
        }
    );

    std::fs::write(&path, b"two\n").unwrap();
    assert_eq!(
        fx.check(&file),
        DiskState::Present {
            version: version(b"two\n")
        },
        "a change is seen by reading, whoever made it"
    );

    set_mode(&path, 0o000);
    assert!(matches!(
        fx.check(&file),
        DiskState::Unreadable {
            reason: FileRefusal::Unreadable {
                problem: FileProblem::PermissionDenied { .. }
            }
        }
    ));
    set_mode(&path, 0o644);

    std::fs::remove_file(&path).unwrap();
    assert_eq!(fx.check(&file), DiskState::Deleted);
    assert!(!path.exists(), "checking does not recreate the file");
}

#[tokio::test]
async fn a_check_through_a_link_that_now_points_elsewhere_reports_the_new_target() {
    let fx = fx().await;
    let first = fx.put("a.txt", b"a\n");
    let second = fx.put("b.txt", b"b\n");
    let link = fx.ws.join("current.txt");
    symlink(&first, &link).unwrap();
    let file = fx.opened("current.txt");

    std::fs::remove_file(&link).unwrap();
    symlink(&second, &link).unwrap();

    assert_eq!(
        fx.check(&file),
        DiskState::Retargeted {
            now: shown(&second)
        }
    );
}

#[tokio::test]
async fn a_check_aimed_at_control_data_is_refused_without_reading_it() {
    let fx = fx().await;
    let store_file = fx.area.root().join("core.db");

    assert_eq!(
        fx.editor.check(&CheckFile {
            path: shown(&store_file),
            target: shown(&store_file),
        }),
        DiskState::Unreadable {
            reason: FileRefusal::ControlData
        }
    );
}

#[tokio::test]
async fn save_as_creates_a_new_file_in_the_workspace_with_the_buffer_encoding_and_line_endings() {
    let fx = fx().await;

    let path = fx.ws.join("drafts/copy.txt");
    std::fs::create_dir_all(fx.ws.join("drafts")).unwrap();
    let SaveAsOutcome::Saved { file: created } = fx.save_as(
        "drafts/copy.txt",
        "first\nsecond\n",
        TextEncoding::Utf8Bom,
        LineEnding::Crlf,
    ) else {
        panic!("a new file inside the workspace is created");
    };
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(bytes, b"\xEF\xBB\xBFfirst\r\nsecond\r\n");
    assert_eq!(created.target, shown(&path));
    assert_eq!(created.in_workspace.as_deref(), Some("drafts/copy.txt"));
    assert_eq!(created.version, version(&bytes));
    assert_eq!(text(&created).encoding, Some(TextEncoding::Utf8Bom));
}

#[tokio::test]
async fn save_as_classifies_an_image_header_like_opening_the_written_file() {
    let fx = fx().await;
    let path = fx.ws.join("copy.txt");
    let SaveAsOutcome::Saved { file } =
        fx.save_as("copy.txt", "GIF89a", TextEncoding::Utf8, LineEnding::Lf)
    else {
        panic!("a new file inside the workspace is created");
    };
    assert_eq!(std::fs::read(&path).unwrap(), b"GIF89a");
    assert_eq!(
        file.content,
        FileContent::Image {
            mime: "image/gif".to_owned(),
            data: "R0lGODlh".to_owned(),
        },
        "save as reports the image preview selected by the written bytes"
    );
    assert_eq!(file, fx.opened("copy.txt"));
    assert_eq!(file.version, version(b"GIF89a"));
}

#[tokio::test]
async fn save_as_never_overwrites_and_never_leaves_the_workspace_or_enters_control_data() {
    let fx = fx().await;
    let existing = fx.put("taken.txt", b"keep me\n");
    let outside = fx.outside.join("out.txt");
    let control = fx.area.root().join("note.txt");

    assert_eq!(
        fx.save_as("taken.txt", "mine\n", TextEncoding::Utf8, LineEnding::Lf),
        SaveAsOutcome::Exists {
            path: shown(&existing)
        }
    );
    assert_eq!(std::fs::read(&existing).unwrap(), b"keep me\n");

    assert_eq!(
        fx.save_as(
            &shown(&outside),
            "mine\n",
            TextEncoding::Utf8,
            LineEnding::Lf
        ),
        SaveAsOutcome::OutsideWorkspace {
            path: shown(&outside)
        }
    );
    assert!(!outside.exists());

    assert!(matches!(
        fx.save_as(
            &shown(&control),
            "mine\n",
            TextEncoding::Utf8,
            LineEnding::Lf
        ),
        SaveAsOutcome::Refused {
            reason: FileRefusal::ControlData
        } | SaveAsOutcome::OutsideWorkspace { .. }
    ));
    assert!(!control.exists());

    assert!(matches!(
        fx.save_as(
            "missing/dir/x.txt",
            "mine\n",
            TextEncoding::Utf8,
            LineEnding::Lf
        ),
        SaveAsOutcome::Refused {
            reason: FileRefusal::Unreadable {
                problem: FileProblem::Missing { .. }
            }
        }
    ));
    assert_eq!(
        fx.save_as("", "mine\n", TextEncoding::Utf8, LineEnding::Lf),
        SaveAsOutcome::Refused {
            reason: FileRefusal::InvalidPath
        }
    );
    let saves = fx.saves();
    assert_eq!(saves.len(), 5, "every attempt is recorded: {saves:?}");
    assert!(
        saves
            .iter()
            .all(|s| s.written.is_none() && s.outcome.is_some()),
        "none of them wrote anything: {saves:?}"
    );
}

#[tokio::test]
async fn a_file_deleted_on_disk_can_be_recreated_from_the_buffer_by_saving_it_as_its_own_path() {
    let fx = fx().await;
    let path = fx.put("gone.txt", b"old\n");
    let file = fx.opened("gone.txt");
    std::fs::remove_file(&path).unwrap();

    assert_eq!(
        fx.save(&file, "kept in the buffer\n", LineEnding::Lf),
        SaveOutcome::Conflict {
            conflict: SaveConflict::Deleted
        },
        "a plain save still does not recreate it"
    );
    assert!(matches!(
        fx.save_as(
            &file.path,
            "kept in the buffer\n",
            TextEncoding::Utf8,
            LineEnding::Lf
        ),
        SaveAsOutcome::Saved { .. }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"kept in the buffer\n");
}

#[tokio::test]
async fn every_save_records_its_intent_and_then_what_actually_reached_the_disk() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");

    let written = saved(fx.save(&file, "two\n", LineEnding::Lf));
    // 依据已过时：冲突，不写。
    let stale = fx.save(&file, "three\n", LineEnding::Lf);
    let copy = fx.save_as("copy.md", "two\n", TextEncoding::Utf8, LineEnding::Lf);

    assert!(matches!(stale, SaveOutcome::Conflict { .. }));
    assert!(matches!(copy, SaveAsOutcome::Saved { .. }));
    assert_eq!(std::fs::read(&path).unwrap(), b"two\n");
    let workspace_id = fx.workbench.current().unwrap().unwrap().workspace.id;
    let saves = fx.saves();
    assert_eq!(saves.len(), 3, "{saves:?}");
    assert!(
        saves
            .iter()
            .all(|save| save.workspace_id.as_deref() == Some(workspace_id.as_str())),
        "new saves and save-as rows record workspace_id: {saves:?}"
    );
    assert_eq!(saves[0].kind, "save");
    assert_eq!(saves[0].base.as_deref(), Some(file.version.sha256.as_str()));
    assert_eq!(saves[0].written.as_deref(), Some(written.sha256.as_str()));
    assert!(saves[0].outcome.as_deref().unwrap().contains("\"saved\""));
    assert_eq!(saves[1].written, None, "a conflict wrote nothing");
    assert!(
        saves[1]
            .outcome
            .as_deref()
            .unwrap()
            .contains("\"conflict\"")
    );
    assert_eq!(saves[2].kind, "saveAs");
    assert_eq!(saves[2].base, None);
    assert_eq!(saves[2].path, shown(&fx.ws.join("copy.md")));
    assert_eq!(saves[2].written.as_deref(), Some(written.sha256.as_str()));
}

#[tokio::test]
async fn a_save_whose_intent_cannot_be_recorded_writes_nothing() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");
    fx.inject(
        "CREATE TRIGGER no_saves BEFORE INSERT ON file_save
         BEGIN SELECT RAISE(ABORT, 'injected: intent not recorded'); END;",
    );

    assert!(matches!(
        fx.save(&file, "two\n", LineEnding::Lf),
        SaveOutcome::Refused {
            reason: FileRefusal::NotRecorded { .. }
        }
    ));
    assert!(matches!(
        fx.save_as("copy.md", "two\n", TextEncoding::Utf8, LineEnding::Lf),
        SaveAsOutcome::Refused {
            reason: FileRefusal::NotRecorded { .. }
        }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"one\n");
    assert!(!fx.ws.join("copy.md").exists());
}

#[tokio::test]
async fn a_result_that_cannot_be_recorded_stays_unknown_and_the_write_is_still_reported() {
    let fx = fx().await;
    let path = fx.put("notes.md", b"one\n");
    let file = fx.opened("notes.md");
    fx.inject(
        "CREATE TRIGGER no_results BEFORE UPDATE ON file_save
         BEGIN SELECT RAISE(ABORT, 'injected: result not recorded'); END;",
    );

    let written = saved(fx.save(&file, "two\n", LineEnding::Lf));

    assert_eq!(written, version(b"two\n"));
    assert_eq!(std::fs::read(&path).unwrap(), b"two\n");
    let saves = fx.saves();
    assert_eq!(saves.len(), 1);
    assert_eq!(
        (saves[0].outcome.clone(), saves[0].written.clone()),
        (None, None),
        "the intent stays without a result: unknown, not saved"
    );
}

/// 子进程：打开文件后让本进程不能把文件写到 6 MiB 以上（写入返回 EFBIG），然后保存 8 MiB 的缓冲；把结果打印到
/// 标准输出。上限高于核心库与 WAL 的大小，保存的意图仍能登记（票 51），只有文件写入被截断。
#[tokio::test]
#[ignore = "由 a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards 以子进程运行"]
async fn save_cut_short_child_process() {
    let fx = fx().await;
    let path = fx.put("cut.txt", b"original content\n");
    let file = fx.opened("cut.txt");
    unsafe {
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        let mut limit: libc::rlimit = std::mem::zeroed();
        assert_eq!(libc::getrlimit(libc::RLIMIT_FSIZE, &mut limit), 0);
        limit.rlim_cur = 6 * 1024 * 1024;
        assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
    }
    let outcome = fx.save(&file, &"new content\n".repeat(700_000), LineEnding::Lf);
    let left = std::fs::read(&path).unwrap();
    println!(
        "\nOUTCOME {}",
        serde_json::json!({ "outcome": outcome, "left": left })
    );
}

#[test]
fn a_write_cut_short_is_reported_with_what_the_disk_holds_afterwards() {
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "editor::tests::save_cut_short_child_process",
            "--ignored",
            "--nocapture",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success(),
        "{:?}\n{stdout}\n{}",
        child.status,
        String::from_utf8_lossy(&child.stderr)
    );
    let report: serde_json::Value = stdout
        .lines()
        .find_map(|line| line.strip_prefix("OUTCOME "))
        .map(|json| serde_json::from_str(json).unwrap())
        .expect("the child reports the outcome");
    let outcome: SaveOutcome = serde_json::from_value(report["outcome"].clone()).unwrap();
    let left: Vec<u8> = serde_json::from_value(report["left"].clone()).unwrap();

    let SaveOutcome::WriteFailed { problem, disk } = outcome else {
        panic!("a write that cannot finish is not reported as saved: {outcome:?}");
    };
    assert!(matches!(problem, FileProblem::Other { .. }), "{problem:?}");
    assert_eq!(
        disk,
        Some(version(&left)),
        "the result names what the disk holds now"
    );
    assert_ne!(
        disk,
        Some(version(b"original content\n")),
        "and that it is no longer the base"
    );
}

/// 实机核对用：在 `DURIO_SEED_DATA`（应用数据区）经宿主的打开流程登记 `DURIO_SEED_WORKSPACE` 并设为当前
/// Workspace，代替只能由用户操作的系统目录面板。禁区按账户记录中的主目录核对，与宿主相同。
#[tokio::test]
#[ignore = "实机核对前手动运行，见票 50 交付 README"]
async fn seed_a_current_workspace_for_a_desktop_check() {
    use durio_platform::Platform;
    let data = PathBuf::from(std::env::var("DURIO_SEED_DATA").expect("DURIO_SEED_DATA"));
    let folder =
        PathBuf::from(std::env::var("DURIO_SEED_WORKSPACE").expect("DURIO_SEED_WORKSPACE"));
    std::fs::create_dir_all(&data).unwrap();
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    let home = durio_platform::current().user_home().unwrap();
    let workbench = Workbench::new(store, ProtectedDirs::new(&home, area.root()));
    let opened = workbench.open(async move { Ok(Some(folder)) }).await;
    println!("SEEDED {opened:?}");
    assert!(matches!(
        opened,
        durio_protocol::app::OpenWorkspace::Opened { .. }
    ));
    area.exit_cleanly().unwrap();
}

// —— 票 146：多根显式 workspace_id 打开／保存／另存与跨根只读边界 ——

#[tokio::test]
async fn opening_and_saving_a_non_active_workspace_in_the_same_project_is_writable_and_records_workspace_id()
 {
    use durio_protocol::app::{AddWorkspace, OpenWorkspace};

    let fx = bare();
    let root_a = fx.ws.clone();
    let root_b = fx.outside.join("backend");
    let external = fx.outside.join("stray");
    let other_project_root = fx.outside.join("other-project");
    std::fs::create_dir_all(&root_b).unwrap();
    std::fs::create_dir_all(&external).unwrap();
    std::fs::create_dir_all(&other_project_root).unwrap();

    // 先建立另一个独立项目 P2，核实 P2 的目录对当前项目 P1 仍是 OutsideWorkspace。
    let OpenWorkspace::Opened { .. } = fx
        .workbench
        .open(async { Ok(Some(other_project_root.clone())) })
        .await
    else {
        panic!("other project opens");
    };
    let OpenWorkspace::Opened {
        view: ws_a,
        project,
        ..
    } = fx.workbench.open(async { Ok(Some(root_a.clone())) }).await
    else {
        panic!("primary workspace opens");
    };
    let AddWorkspace::Added { view: ws_b, .. } = fx
        .workbench
        .add_workspace(&project.id, async { Ok(Some(root_b.clone())) })
        .await
    else {
        panic!("secondary workspace adds to same project");
    };
    assert_eq!(
        fx.workbench.current().unwrap().unwrap().workspace.id,
        ws_a.workspace.id,
        "ws_a stays active while ws_b is the non-current root of the same project"
    );

    let file_b = root_b.join("src/api.ts");
    std::fs::create_dir_all(file_b.parent().unwrap()).unwrap();
    std::fs::write(&file_b, b"export const v = 1;\n").unwrap();

    // 1. 显式传入非当前根 ws_b 打开相对路径，正常可写且带准确 workspace_id。
    let OpenFile::Opened { file: opened_rel } = fx
        .editor
        .open_in(Some(&ws_b.workspace.id), "src/api.ts", false)
        .unwrap()
    else {
        panic!("explicit workspace_id opens file in sibling root");
    };
    assert_eq!(
        opened_rel.workspace_id.as_deref(),
        Some(ws_b.workspace.id.as_str())
    );
    assert_eq!(opened_rel.in_workspace.as_deref(), Some("src/api.ts"));
    assert_eq!(text(&opened_rel).read_only, None);

    // 2. 不传 workspace_id 直接打开非当前根的绝对路径，也能解析到 ws_b 且正常可写。
    let OpenFile::Opened { file: opened_abs } =
        fx.editor.open_in(None, &shown(&file_b), false).unwrap()
    else {
        panic!("absolute path in sibling root opens writable");
    };
    assert_eq!(
        opened_abs.workspace_id.as_deref(),
        Some(ws_b.workspace.id.as_str())
    );
    assert_eq!(opened_abs.in_workspace.as_deref(), Some("src/api.ts"));
    assert_eq!(text(&opened_abs).read_only, None);

    // 3. 保存非当前根文件：写入磁盘且 file_save.workspace_id 精确记录 ws_b。
    let saved = fx
        .editor
        .save(&SaveFile {
            workspace_id: Some(ws_b.workspace.id.clone()),
            path: opened_rel.path.clone(),
            target: opened_rel.target.clone(),
            base: opened_rel.version.sha256.clone(),
            text: "export const v = 2;\n".to_owned(),
            eol: LineEnding::Lf,
            decision: None,
        })
        .unwrap();
    assert!(matches!(saved, SaveOutcome::Saved { .. }), "{saved:?}");
    assert_eq!(
        std::fs::read_to_string(&file_b).unwrap(),
        "export const v = 2;\n"
    );

    // 4. 显式用错误 workspace_id（ws_a）保存 ws_b 的文件必须被拒（ReadOnly::OutsideWorkspace）。
    let wrong_root = fx
        .editor
        .save(&SaveFile {
            workspace_id: Some(ws_a.workspace.id.clone()),
            path: opened_rel.path.clone(),
            target: opened_rel.target.clone(),
            base: version(b"export const v = 2;\n").sha256,
            text: "should not write\n".to_owned(),
            eol: LineEnding::Lf,
            decision: None,
        })
        .unwrap();
    assert_eq!(
        wrong_root,
        SaveOutcome::ReadOnly {
            reason: ReadOnly::OutsideWorkspace
        }
    );

    // 5. 显式 workspace_id 在非当前根另存为，写入 ws_b 且 file_save.workspace_id 精确记录 ws_b。
    let SaveAsOutcome::Saved { file: created } = fx
        .editor
        .save_as(
            &SaveAs {
                workspace_id: Some(ws_b.workspace.id.clone()),
                path: "src/api_v2.ts".to_owned(),
                text: "export const v2 = true;\n".to_owned(),
                encoding: TextEncoding::Utf8,
                eol: LineEnding::Lf,
                decision: None,
            },
            &fx.buffers,
        )
        .unwrap()
    else {
        panic!("save_as in sibling root succeeds");
    };
    assert_eq!(
        created.workspace_id.as_deref(),
        Some(ws_b.workspace.id.as_str())
    );
    assert_eq!(created.in_workspace.as_deref(), Some("src/api_v2.ts"));
    assert_eq!(
        std::fs::read_to_string(root_b.join("src/api_v2.ts")).unwrap(),
        "export const v2 = true;\n"
    );

    let saves = fx.saves();
    assert_eq!(
        saves
            .iter()
            .filter(|row| row.written.is_some())
            .map(|row| (row.kind.as_str(), row.workspace_id.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("save", Some(ws_b.workspace.id.as_str())),
            ("saveAs", Some(ws_b.workspace.id.as_str())),
        ]
    );

    // 6. 落在当前 Project 全部活动 Workspace 之外（外部目录、另一项目）保持 ReadOnly::OutsideWorkspace，
    //    且禁区（应用数据区／凭证库）仍拒绝打开。
    let outside_file = external.join("notes.txt");
    let other_proj_file = other_project_root.join("foreign.txt");
    std::fs::write(&outside_file, b"outside\n").unwrap();
    std::fs::write(&other_proj_file, b"foreign\n").unwrap();
    for path in [&outside_file, &other_proj_file] {
        let OpenFile::Opened { file } = fx.editor.open_in(None, &shown(path), false).unwrap()
        else {
            panic!("outside file opens read-only: {path:?}");
        };
        assert_eq!(file.workspace_id, None);
        assert_eq!(file.in_workspace, None);
        assert_eq!(text(&file).read_only, Some(ReadOnly::OutsideWorkspace));
    }

    let control = fx.area.root().join("secret.db");
    let keychain = fx.home.join("Library/Keychains/login.keychain-db");
    std::fs::write(&control, b"db").unwrap();
    std::fs::write(&keychain, b"kc").unwrap();
    for protected in [&control, &keychain] {
        assert_eq!(
            fx.editor
                .open_in(Some(&ws_b.workspace.id), &shown(protected), false)
                .unwrap(),
            OpenFile::NotOpened {
                path: Some(shown(protected)),
                reason: FileRefusal::ControlData,
            }
        );
    }
}
