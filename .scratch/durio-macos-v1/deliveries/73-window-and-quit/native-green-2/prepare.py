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
BASE = Path("/private/tmp/d73q2")
SNAP = ROOT / "target/native73-source-green-2"
TARGET = ROOT / "target/native73-build-green-2"
ID = "app.durio.t73q2"
APP = "Durio73Green"
PKG = "durio-desktop-native73"
NODE_SHA = "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
DEP_ROOTS = ("node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules")
KEY = "durio73-synthetic-q2-never-real"
PORT = 45373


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
                    "environment: Box::new(native73_guard::synthetic_model),")
    s = replaced(s, "credentials: std::sync::Arc::new(durio_platform::login_keychain()),",
                    "credentials: std::sync::Arc::new(native73_guard::NoCredentials),")
    return replaced(s, "    launched.register(app);",
        '    if let crate::host::Launched::Ready(host) = &launched {\n'
        '        host.toolchain.register_native_fixture(std::path::Path::new("/private/tmp/d73q2/tools"))?;\n'
        '    }\n    launched.register(app);')


def adjust_tools(s):
    entry = "    /// 整体替换登记。"
    snippet = '''    // Native73 shell only: inspect and register fixed owned paths using this Host's Locations.
    pub fn register_native_fixture(&self, root: &Path) -> Result<(), String> {
        let selection = [(ToolKind::Node, "node"), (ToolKind::Npm, "npm")]
            .into_iter()
            .map(|(kind, name)| {
                inspect(kind, &root.join("bin").join(name), &self.locations)
                    .map(|item| item.candidate())
                    .map_err(|error| format!("native73 synthetic tool rejected: {error:?}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        match self.register(&selection) {
            RegisterToolchain::Registered { toolchain } if toolchain.execution.is_some() => Ok(()),
            other => Err(format!("native73 synthetic toolchain not ready: {other:?}")),
        }
    }

'''
    return replaced(s, entry, snippet + entry)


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
    change("apps/desktop/src-tauri/src/toolchain.rs", adjust_tools)
    change("crates/platform/src/macos.rs", lambda s: replaced(
        s, 'account_field(|entry| entry.pw_dir, "主目录")',
        'Ok(PathBuf::from("/private/tmp/d73q2/account-home"))'))
    guard_source = (RED / "native73_guard.rs.txt").read_text().replace("d73q1", "d73q2").replace("t73q1", "t73q2").replace(
        "durio-73-native-261106-q1", "durio-73-native-261107-q2")
    guard_source += f'''
// Fixed loopback only; no model or credential values are read from the environment.
pub fn synthetic_model(name: &str) -> Option<String> {{
    Some(match name {{
        "DURIO_MODEL_SERVICE" => "synthetic-native73",
        "DURIO_MODEL_BASE_URL" => "http://127.0.0.1:{PORT}/v1",
        "DURIO_MODEL_ID" => "fake-model",
        "DURIO_MODEL_CREDENTIAL_ENV" => "DURIO_FAKE_UPSTREAM_KEY",
        "DURIO_FAKE_UPSTREAM_KEY" => "{KEY}",
        _ => return None,
    }}.into())
}}
'''
    guard = SNAP / "apps/desktop/src-tauri/src/native73_guard.rs"
    guard.write_text(guard_source)
    (HERE / "native73_guard.rs.txt").write_text(guard_source)
    (HERE / "test-shell.patch").write_text("".join(patch))
    write(HERE / "source-binding.json", {
        "productBaseHead": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "sourceSnapshot": str(SNAP), "nativeTarget": str(TARGET), "productInputSha256": sources,
        "changedOverlaySha256": overlays, "addedGuardSha256": sha(guard), "syntheticPort": PORT,
        "note": "Actual WIP product bytes. Native shell only; startup toolchain registers fixed owned files. Lifecycle modules unchanged."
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
        source = (RED / name).read_text().replace("d73q1", "d73q2").replace("t73q1", "t73q2").replace("Durio73.app", APP + ".app").replace(
            "durio-73-native-261106-q1", "durio-73-native-261107-q2")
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


def seed_external():
    normal = ROOT / "target/native73-build-green-1/debug"
    stage = TARGET / "debug"
    for name in (".fingerprint", "deps", "build"):
        (stage / name).mkdir(parents=True, exist_ok=True)
    external = {}
    for entry in sorted((normal / ".fingerprint").iterdir()):
        if entry.is_dir() and not entry.is_symlink() and not entry.name.startswith("durio-"):
            external[entry.name.rsplit("-", 1)[-1]] = entry.name
            cp(entry, stage / ".fingerprint" / entry.name)
    for entry in sorted((normal / "build").iterdir()):
        if entry.name in external.values() and entry.is_dir() and not entry.is_symlink():
            cp(entry, stage / "build" / entry.name)
    ext_files = {}
    for p in sorted((normal / "deps").iterdir()):
        if p.suffix in {".d", ".rlib", ".rmeta", ".dylib"} and p.stem.rsplit("-", 1)[-1] in external:
            assert p.is_file() and not p.is_symlink(), p
            cp(p, stage / "deps" / p.name)
            ext_files[p.name] = p.stat().st_size
    write(HERE / "target-seed.json", {"source": str(normal), "target": str(stage), "externalFingerprintDirectories": list(external.values()),
          "seededBuildDirectories": sorted(p.name for p in (stage / "build").iterdir()), "artifactSizes": ext_files,
          "localPackagesCopied": [], "incrementalCopied": False,
          "note": "APFS clone of external fingerprint, build and dependency libraries/dep-info only; Cargo reports actual artifact lineage."})
    return len(ext_files)


if __name__ == "__main__":
    assert ROOT.parent.name == "durio-p1-73-window-quit"
    for path in (BASE, SNAP, TARGET):
        assert not path.exists() and not path.is_symlink(), path
    SNAP.mkdir()
    count = freeze_source()
    deps, assets = freeze_runtime()
    print(json.dumps({"snapshot": str(SNAP), "nativeTarget": str(TARGET), "sources": count,
                      "dependencyFiles": deps, "assetFiles": assets, "seededExternalFiles": seed_external()}))
