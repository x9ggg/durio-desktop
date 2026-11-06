#!/usr/bin/env python3
"""只准备 source overlay 与 guard diff，不构建、不启动、不创建/读取应用数据区。"""
import difflib
import hashlib
import json
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
DEST = ROOT / "target/native72a-source-short-id-1"
CHANGED = {"Cargo.toml", "Cargo.lock", "apps/desktop/src-tauri/Cargo.toml", "apps/desktop/src-tauri/tauri.conf.json", "apps/desktop/src-tauri/src/main.rs", "crates/platform/Cargo.toml", "crates/platform/src/macos.rs", "apps/desktop/src-tauri/src/run_manager/tests/recovery/user_release.rs", "crates/protocol/Cargo.toml", "crates/supervisor/Cargo.toml"}
assert not DEST.exists(), "use a new overlay; preserve earlier source evidence"

def mirror(source, destination, relative=""):
    destination.mkdir()
    for path in source.iterdir():
        name = f"{relative}/{path.name}".lstrip("/")
        if not relative and path.name in {"target", ".git", ".metrics", "node_modules", ".scratch"}:
            continue
        target = destination / path.name
        if name in CHANGED:
            shutil.copyfile(path, target)
        elif any(entry.startswith(name + "/") for entry in CHANGED):
            mirror(path, target, name)
        else:
            target.symlink_to(path, target_is_directory=path.is_dir())

mirror(ROOT, DEST)
patches = []
original_hashes = {}
def change(relative, transform):
    path = DEST / relative
    original = path.read_text()
    modified = transform(original)
    assert original != modified
    original_hashes[relative] = hashlib.sha256(original.encode()).hexdigest()
    path.write_text(modified)
    patches.extend(difflib.unified_diff(original.splitlines(True), modified.splitlines(True), fromfile="a/" + relative, tofile="b/" + relative))

change("apps/desktop/src-tauri/Cargo.toml", lambda text: text.replace('name = "durio-desktop"', 'name = "durio-desktop-native72a"', 1))
change("apps/desktop/src-tauri/tauri.conf.json", lambda text: text.replace('"identifier": "app.durio.desktop.dev"', '"identifier": "app.durio.t72a1106"', 1).replace('"productName": "durio"', '"productName": "Durio72A"', 1))
def guarded(text):
    text = "mod native72a_guard;\n" + text
    before = "    let handle = app.handle().clone();\n    let launched"
    assert text.count(before) == 1
    text = text.replace(before, "    let handle = app.handle().clone();\n    let checked = native72a_guard::before_host(\n        app.path().app_data_dir().map_err(|e| e.to_string())?,\n        app.path().app_cache_dir().map_err(|e| e.to_string())?,\n    )?;\n    let launched", 1)
    paths = "        app.path().app_data_dir().map_err(|e| e.to_string()),\n        app.path().app_cache_dir().map_err(|e| e.to_string()),"
    assert text.count(paths) == 1
    text = text.replace(paths, "        Ok(checked.data),\n        Ok(checked.cache),", 1)
    environment = "environment: Box::new(|name| std::env::var(name).ok()),"
    credentials = "credentials: std::sync::Arc::new(durio_platform::login_keychain()),"
    assert text.count(environment) == text.count(credentials) == 1
    text = text.replace(environment, "environment: Box::new(|_| None),", 1)
    text = text.replace(credentials, "credentials: std::sync::Arc::new(native72a_guard::NoCredentials),", 1)
    return text
change("apps/desktop/src-tauri/src/main.rs", guarded)
change("crates/platform/src/macos.rs", lambda text: text.replace('account_field(|entry| entry.pw_dir, "主目录")', 'Ok(PathBuf::from("/private/tmp/durio-t72-user-release-20261106-1/account-home"))', 1))
change("apps/desktop/src-tauri/src/run_manager/tests/recovery/user_release.rs", lambda text: text.replace('"durio-t72a-native-20261106-1-v1"', '"durio-t72a-native-20261106-1-v3-short-id"', 1).replace('app.durio.desktop.dev.native72a20261106', 'app.durio.t72a1106'))
guard = DEST / "apps/desktop/src-tauri/src/native72a_guard.rs"
shutil.copyfile(HERE / "native72a_guard.rs.txt", guard)
(HERE / "test-shell.patch").write_text("".join(patches))
metadata = {"overlay": str(DEST), "originalHashes": original_hashes, "overlayHashes": {relative: hashlib.sha256((DEST / relative).read_bytes()).hexdigest() for relative in CHANGED if relative != "Cargo.lock"}, "guardSha256": hashlib.sha256(guard.read_bytes()).hexdigest(), "purpose": "source only; Host data/cache guard precedes acquire; model environment disabled and credential read/write stubbed; no build/launch/seed yet"}
(HERE / "source-binding.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
print(DEST)
