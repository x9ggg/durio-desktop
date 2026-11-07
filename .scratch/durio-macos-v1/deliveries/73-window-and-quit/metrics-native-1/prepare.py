#!/usr/bin/env python3
"""Freeze actual source and private runtime; copy only external artifact families into a distinct target."""
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "Cargo.toml").is_file() and (p / "AGENTS.md").is_file())
RED = HERE.parent / "native-red-1"
BASE = Path("/private/tmp/d73q3")
SNAP = ROOT / "target/native73-source-coverage-1"
TARGET = ROOT / "target/native73-build-green-2"
ID = "app.durio.t73q3"
APP = "Durio73Coverage"
PKG = "durio-desktop-native73-cov"
NODE_SHA = "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
DEP_ROOTS = ("node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules")


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2, sort_keys=True)
        f.write("\n")


def cp(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/cp", "-cRp", str(source), str(target)], check=True)


def change(relative, transform):
    path = SNAP / relative
    before = path.read_text()
    after = transform(before)
    assert before != after, relative
    path.write_text(after)
    overlays[relative] = sha(path)
    patch.extend(difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                     fromfile="a/" + relative, tofile="b/" + relative))


def replaced(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new, 1)


def adjust_main(s):
    s = "mod native73_guard;\n" + s
    s = replaced(s, "    let handle = app.handle().clone();\n    let launched",
        "    let handle = app.handle().clone();\n"
        "    let checked = native73_guard::before_host(\n"
        "        app.path().app_data_dir().map_err(|e| e.to_string())?,\n"
        "        app.path().app_cache_dir().map_err(|e| e.to_string())?,\n"
        "    )?;\n    let launched")
    s = replaced(s, "        app.path().app_data_dir().map_err(|e| e.to_string()),\n"
                    "        app.path().app_cache_dir().map_err(|e| e.to_string()),",
                    "        Ok(checked.data),\n        Ok(checked.cache),")
    s = replaced(s, "environment: Box::new(|name| std::env::var(name).ok()),",
                    "environment: Box::new(|_| None),")
    s = replaced(s, "credentials: std::sync::Arc::new(durio_platform::login_keychain()),",
                    "credentials: std::sync::Arc::new(native73_guard::NoCredentials),")
    return s


def freeze_source():
    global overlays, patch
    sources = {}
    raw = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT)
    for item in raw.split(b"\0"):
        if not item:
            continue
        rel = Path(os.fsdecode(item))
        if len(rel.parts) > 1 and rel.parts[0] not in {"apps", "crates", "packages", "scripts", "docs"}:
            continue
        if {".git", "target", "node_modules", "dist", "sidecars", "gen"} & set(rel.parts) or rel.name.startswith(".env"):
            continue
        source = ROOT / rel
        if not source.exists():
            assert subprocess.run(["git", "ls-files", "-t", "--", str(rel)], cwd=ROOT, capture_output=True, text=True).stdout.startswith("S ")
            continue
        assert source.is_file() and not source.is_symlink(), rel
        dst = SNAP / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, dst)
        sources[str(rel)] = sha(source)
        assert sha(dst) == sources[str(rel)], rel
    patch, overlays = [], {}
    for rel in ("apps/desktop/src-tauri/Cargo.toml", "Cargo.lock"):
        change(rel, lambda s: replaced(s, 'name = "durio-desktop"', f'name = "{PKG}"'))
    change("apps/desktop/src-tauri/tauri.conf.json", lambda s: replaced(
        replaced(s, '"identifier": "app.durio.desktop.dev"', f'"identifier": "{ID}"'),
        '"productName": "durio"', f'"productName": "{APP}"'))
    change("apps/desktop/src-tauri/src/main.rs", adjust_main)
    change("crates/platform/src/macos.rs", lambda s: replaced(
        s, 'account_field(|entry| entry.pw_dir, "主目录")',
        'Ok(PathBuf::from("/private/tmp/d73q3/account-home"))'))
    guard_source = (RED / "native73_guard.rs.txt").read_text().replace("d73q1", "d73q3").replace("t73q1", "t73q3").replace(
        "durio-73-native-261106-q1", "durio-73-native-261107-q3")
    guard = SNAP / "apps/desktop/src-tauri/src/native73_guard.rs"
    guard.write_text(guard_source)
    (HERE / "native73_guard.rs.txt").write_text(guard_source)
    (HERE / "test-shell.patch").write_text("".join(patch))
    write(HERE / "source-binding.json", {
        "productBaseHead": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "sourceSnapshot": str(SNAP), "nativeTarget": str(TARGET), "productInputSha256": sources,
        "changedOverlaySha256": overlays, "addedGuardSha256": sha(guard),
        "note": "Actual product WIP bytes and narrow Native-only overlay, model unconfigured; lifecycle and Cocoa handlers match current production."
    })
    return len(sources)


def freeze_runtime():
    for relative in (*DEP_ROOTS, "apps/desktop/dist", "apps/desktop/sidecars/node"):
        cp(ROOT / relative, SNAP / relative)
    assert sha(SNAP / "apps/desktop/sidecars/node/bin/node") == NODE_SHA
    dep_binding = HERE.parent / "checks/private-inputs-1/after.json"
    post = json.loads(dep_binding.read_text())
    for rel, info in post["files"].items():
        assert sha(SNAP / rel) == info["sha256"], rel
    for rel, value in post["links"].items():
        p = SNAP / rel
        assert p.is_symlink() and os.readlink(p) == value and p.resolve().is_relative_to(SNAP), rel
    assets = {str(p.relative_to(SNAP)): sha(p) for p in (SNAP / "apps/desktop/dist").rglob("*") if p.is_file()}
    assert len(assets) > 10
    write(HERE / "runtime-binding.json", {"depBindingSha256": sha(dep_binding), "assetsSha256": assets,
          "nodeSha256": NODE_SHA, "nodeLicenseSha256": sha(SNAP / "apps/desktop/sidecars/node/LICENSE")})
    for name in ("fail_closed_launcher.py", "test_launcher.py"):
        source = (RED / name).read_text().replace("d73q1", "d73q3").replace("t73q1", "t73q3").replace(
            "Durio73.app", APP + ".app").replace("durio-desktop-native73", PKG).replace(
            "durio-73-native-261106-q1", "durio-73-native-261107-q3")
        source = source.replace('"PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}',
            '"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LLVM_PROFILE_FILE": str(base / "native-%p.profraw")}')
        (HERE / name).write_text(source)
    config = json.loads((SNAP / "apps/desktop/src-tauri/tauri.conf.json").read_text())
    launcher = (HERE / "fail_closed_launcher.py").read_text()
    guard = (HERE / "native73_guard.rs.txt").read_text()
    assert config["identifier"] == ID and config["productName"] == APP
    assert f'ID = "{ID}"' in launcher and f'const ID: &str = "{ID}";' in guard
    assert "t73q1" not in launcher and "t73q1" not in guard
    sockets = {name: len(os.fsencode(BASE / f"home/Library/Application Support/{ID}/run" / name))
               for name in ("gateway.sock", "supervisor.sock")}
    assert all(n < 104 for n in sockets.values())
    write(HERE / "identifier-binding.json", {"config": config["identifier"], "guard": ID, "launcher": ID,
          "data": str(BASE / f"home/Library/Application Support/{ID}"),
          "cache": str(BASE / f"home/Library/Caches/{ID}"), "accountHome": str(BASE / "account-home"),
          "actualSocketPathUtf8Bytes": sockets})
    return len(post["files"]), len(assets)


if __name__ == "__main__":
    assert ROOT.parent.name == "durio-p1-73-window-quit"
    for path in (BASE, SNAP):
        assert not path.exists() and not path.is_symlink(), path
    # Reuse only the warmed independent native target; different package/product names preserve v2 artifacts.
    assert TARGET == ROOT / "target/native73-build-green-2" and TARGET.is_dir() and not TARGET.is_symlink()
    SNAP.mkdir()
    count = freeze_source()
    deps, assets = freeze_runtime()
    print(json.dumps({"snapshot": str(SNAP), "nativeTarget": str(TARGET), "sources": count,
                      "dependencyFiles": deps, "assetFiles": assets, "model": "unconfigured"}))
