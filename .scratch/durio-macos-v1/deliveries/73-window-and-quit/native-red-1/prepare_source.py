#!/usr/bin/env python3
"""Freeze only repository sources; prepare a native guard overlay without build, app data, or launch."""
import difflib
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
DEST = ROOT / "target/native73-source-red-1"
assert not DEST.exists(), "preserve every prior snapshot"
DEST.mkdir(parents=True)
raw = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT)
files = [Path(p.decode()) for p in raw.split(b"\0") if p]
allowed = {"apps", "crates", "packages", "scripts", "docs"}
inputs = {}
for relative in files:
    if len(relative.parts) > 1 and relative.parts[0] not in allowed:
        continue
    if any(p in {".scratch", ".git", "target", "node_modules", "dist", "sidecars"} for p in relative.parts):
        continue
    if relative.name.startswith(".env"):
        continue
    source = ROOT / relative
    assert source.is_file() and not source.is_symlink(), relative
    target = DEST / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, target)
    inputs[str(relative)] = hashlib.sha256(source.read_bytes()).hexdigest()

patch = []
changed = {}
def change(relative, transform):
    path = DEST / relative
    before = path.read_text()
    after = transform(before)
    assert before != after, relative
    path.write_text(after)
    changed[relative] = hashlib.sha256(path.read_bytes()).hexdigest()
    patch.extend(difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                    fromfile="a/" + relative, tofile="b/" + relative))

change("apps/desktop/src-tauri/Cargo.toml", lambda s: s.replace('name = "durio-desktop"', 'name = "durio-desktop-native73"', 1))
change("Cargo.lock", lambda s: s.replace('name = "durio-desktop"', 'name = "durio-desktop-native73"', 1))
change("apps/desktop/src-tauri/tauri.conf.json", lambda s: s.replace('"identifier": "app.durio.desktop.dev"', '"identifier": "app.durio.t73q1"', 1).replace('"productName": "durio"', '"productName": "Durio73"', 1))
def guard_main(s):
    old = "    let handle = app.handle().clone();\n    let launched"
    assert s.count(old) == 1
    s = "mod native73_guard;\n" + s.replace(old, "    let handle = app.handle().clone();\n    let checked = native73_guard::before_host(\n        app.path().app_data_dir().map_err(|e| e.to_string())?,\n        app.path().app_cache_dir().map_err(|e| e.to_string())?,\n    )?;\n    let launched", 1)
    old_paths = "        app.path().app_data_dir().map_err(|e| e.to_string()),\n        app.path().app_cache_dir().map_err(|e| e.to_string()),"
    assert s.count(old_paths) == 1
    s = s.replace(old_paths, "        Ok(checked.data),\n        Ok(checked.cache),", 1)
    for old, new in [('environment: Box::new(|name| std::env::var(name).ok()),', 'environment: Box::new(|_| None),'),
                     ('credentials: std::sync::Arc::new(durio_platform::login_keychain()),', 'credentials: std::sync::Arc::new(native73_guard::NoCredentials),')]:
        assert s.count(old) == 1
        s = s.replace(old, new, 1)
    return s
change("apps/desktop/src-tauri/src/main.rs", guard_main)
change("crates/platform/src/macos.rs", lambda s: s.replace('account_field(|entry| entry.pw_dir, "主目录")', 'Ok(PathBuf::from("/private/tmp/d73q1/account-home"))', 1))
guard = DEST / "apps/desktop/src-tauri/src/native73_guard.rs"
shutil.copy2(HERE / "native73_guard.rs.txt", guard)
(HERE / "test-shell.patch").write_text("".join(patch))
metadata = {"productHead": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "snapshot": str(DEST), "productInputSha256": inputs, "changedOverlaySha256": changed,
            "guardSha256": hashlib.sha256(guard.read_bytes()).hexdigest(),
            "scope": "sources only; no dependency copy, build, bundle, app data/cache/account directory, marker enablement, or launch"}
(HERE / "source-binding.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"snapshot": str(DEST), "sourceFiles": len(inputs), "binding": str(HERE / "source-binding.json")}))
