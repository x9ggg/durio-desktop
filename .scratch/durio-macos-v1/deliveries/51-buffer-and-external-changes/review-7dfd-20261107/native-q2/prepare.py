"""Freeze only the fixed product source and APFS-clone private runtime. Never starts the App."""
import ctypes
import difflib
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = next(parent for parent in HERE.parents if (parent / "AGENTS.md").is_file() and (parent / "Cargo.toml").is_file())
BASE = Path("/private/tmp/d51q2")
SNAP = BASE / "source"
APP = "Durio51ReviewQ2"
BINARY = "durio-desktop-native51q2"
PLATFORM = "durio-platform-native51q2"
SUPERVISOR_LIB = "durio-supervisor-native51q2"
IDENT = "app.durio.t51q2"
MARKER = "durio-51-review-native-261107-q2"
DATA = BASE / f"home/Library/Application Support/{IDENT}"
CACHE = BASE / f"home/Library/Caches/{IDENT}"
ACCOUNT = BASE / "account-home"
SHARED = Path("/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target")
NODE_SHA = "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"

def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def bind(file, value):
    with file.open("x") as f:
        json.dump(value, f, ensure_ascii=False, indent=2, sort_keys=True)
        f.write("\n")

def owned_clone(source, destination):
    if source.is_symlink() or destination.exists() or destination.is_symlink():
        raise ValueError((source, destination))
    clone = ctypes.CDLL(None, use_errno=True).clonefile
    clone.argtypes = (ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int)
    clone.restype = ctypes.c_int
    def copy_file(src, dst):
        if clone(os.fsencode(src), os.fsencode(dst), 0) != 0:
            e = ctypes.get_errno()
            raise OSError(e, os.strerror(e), src)
        return dst
    destination.parent.mkdir(parents=True, exist_ok=True)
    if clone(os.fsencode(source), os.fsencode(destination), 0) == 0:
        return
    if source.is_dir() and not destination.exists():
        shutil.copytree(source, destination, symlinks=True, copy_function=copy_file)
    else:
        e = ctypes.get_errno()
        raise OSError(e, os.strerror(e), source)

def replace_once(source, before, after):
    assert source.count(before) == 1, before
    return source.replace(before, after, 1)

def rename_lock(source):
    for old, new, count in [("durio-desktop", BINARY, 1), ("durio-platform", PLATFORM, 3),
                            ("durio-supervisor", SUPERVISOR_LIB, 2)]:
        assert source.count(f'"{old}"') == count, old
        source = source.replace(f'"{old}"', f'"{new}"')
    return source

def alias(source, name, package):
    return replace_once(source, f"{name} = {{ path = ", f'{name} = {{ package = "{package}", path = ')

def desktop_manifest(source):
    source = replace_once(source, 'name = "durio-desktop"', f'name = "{BINARY}"')
    return alias(alias(source, "durio-platform", PLATFORM), "durio-supervisor", SUPERVISOR_LIB)

def supervisor_manifest(source):
    source = replace_once(source, 'name = "durio-supervisor"', f'name = "{SUPERVISOR_LIB}"')
    return alias(source, "durio-platform", PLATFORM)

def update_main(source):
    source = "mod native51_guard;\n" + source
    source = replace_once(
        source, "    let handle = app.handle().clone();\n    let launched",
        """    let handle = app.handle().clone();
    let checked = native51_guard::before_host(
        app.path().app_data_dir().map_err(|e| e.to_string())?,
        app.path().app_cache_dir().map_err(|e| e.to_string())?,
    )?;
    let tls_port = checked.tls_port;
    let launched""",
    )
    source = replace_once(
        source, "        app.path().app_data_dir().map_err(|e| e.to_string()),\n        app.path().app_cache_dir().map_err(|e| e.to_string()),",
        "        Ok(checked.data),\n        Ok(checked.cache),",
    )
    source = replace_once(source, "Box::new(|name| std::env::var(name).ok())", "Box::new(move |name| native51_guard::synthetic_model(tls_port, name))")
    source = replace_once(source, "std::sync::Arc::new(durio_platform::login_keychain())", "std::sync::Arc::new(native51_guard::NoCredentials)")
    return replace_once(source, "    launched.register(app);", f'''    if tls_port.is_some()
        && let crate::host::Launched::Ready(host) = &launched
    {{
        host.toolchain.register_native_fixture(std::path::Path::new("{BASE / 'tools'}"))?;
    }}
    launched.register(app);''')

TOOL_METHOD = '''
    pub fn register_native_fixture(&self, root: &Path) -> Result<(), String> {
        let selection = [(ToolKind::Node, "node"), (ToolKind::Npm, "npm")]
            .into_iter()
            .map(|(kind, name)| {
                inspect(kind, &root.join("bin").join(name), &self.locations)
                    .map(|item| item.candidate())
                    .map_err(|error| format!("native51 synthetic tool rejected: {error:?}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        match self.register(&selection) {
            RegisterToolchain::Registered { toolchain } if toolchain.execution.is_some() => Ok(()),
            other => Err(format!("native51 synthetic toolchain not ready: {other:?}")),
        }
    }
'''

def main(head):
    assert re.fullmatch(r"[0-9a-f]{40}", head)
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() == head
    assert subprocess.check_output(["git", "status", "--porcelain", "--", "apps", "crates", "packages", "scripts", "Cargo.toml", "Cargo.lock"], cwd=ROOT) == b""
    BASE.mkdir(mode=0o700, exist_ok=False)
    SNAP.mkdir()
    for directory in [DATA, CACHE, ACCOUNT / "Library/Keychains", BASE / "workspace", BASE / "tools/bin"]:
        directory.mkdir(parents=True)
    paths = ["Cargo.toml", "Cargo.lock", "pnpm-lock.yaml", "pnpm-workspace.yaml", "package.json", "tsconfig.base.json", "apps", "crates", "packages", "scripts"]
    archive = subprocess.check_output(["git", "archive", head, "--", *paths], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(archive)) as archive:
        archive.extractall(SNAP, filter="data")
    product = {str(path.relative_to(SNAP)): sha(path) for path in SNAP.rglob("*") if path.is_file()}
    overlays, patch = {}, []
    def edit(relative, transform):
        path = SNAP / relative
        before = path.read_text()
        after = transform(before)
        assert after != before, relative
        path.write_text(after)
        overlays[relative] = sha(path)
        patch.extend(difflib.unified_diff(before.splitlines(True), after.splitlines(True), "a/"+relative, "b/"+relative))
    edit("Cargo.lock", rename_lock)
    edit("apps/desktop/src-tauri/Cargo.toml", desktop_manifest)
    edit("crates/platform/Cargo.toml", lambda s: replace_once(s, 'name = "durio-platform"', f'name = "{PLATFORM}"'))
    edit("crates/supervisor/Cargo.toml", supervisor_manifest)
    edit("apps/desktop/src-tauri/tauri.conf.json", lambda s: replace_once(
        replace_once(s, '"identifier": "app.durio.desktop.dev"', f'"identifier": "{IDENT}"'),
        '"productName": "durio"', f'"productName": "{APP}"',
    ))
    edit("apps/desktop/src-tauri/src/main.rs", update_main)
    edit("apps/desktop/src-tauri/src/relay.rs", lambda s: replace_once(
        s, '    builder.build().expect("上游客户端配置固定，可构建")',
        '    crate::native51_guard::trust_fixture_ca(builder).build().expect("合成上游客户端可构建")',
    ))
    edit("apps/desktop/src-tauri/src/toolchain.rs", lambda s: replace_once(s, "    /// 整体替换登记。", TOOL_METHOD + "\n    /// 整体替换登记。"))
    edit("crates/platform/src/macos.rs", lambda s: replace_once(s, 'account_field(|entry| entry.pw_dir, "主目录")', f'Ok(PathBuf::from("{ACCOUNT}"))'))
    guard = SNAP / "apps/desktop/src-tauri/src/native51_guard.rs"
    shutil.copyfile(HERE / "native51_guard.rs.txt", guard)
    (HERE / "test-shell.patch").write_text("".join(patch))
    for rel in ("node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules", "apps/desktop/sidecars/node"):
        owned_clone(ROOT / rel, SNAP / rel)
    for rel in ("node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules", "apps/desktop/sidecars/node"):
        for path in (SNAP / rel).rglob("*"):
            if path.is_symlink():
                assert path.resolve(strict=True).is_relative_to(SNAP), path
    assert sha(SNAP / "apps/desktop/sidecars/node/bin/node") == NODE_SHA
    for name, ver in [("node", "v26.13.0"), ("npm", "11.16.0")]:
        tool = BASE / "tools/bin" / name
        tool.write_text(f'#!/bin/sh\nif [ "$1" = --version ]; then printf "%s\\n" {ver}; else exit 127; fi\n')
        tool.chmod(0o700)
    sockets = {name: len(os.fsencode(DATA / "run" / name)) for name in ("gateway.sock", "supervisor.sock")}
    assert all(n < 104 for n in sockets.values())
    bind(HERE / "source-binding.json", {
        "productHead": head, "productTree": subprocess.check_output(["git", "rev-parse", head+"^{tree}"], cwd=ROOT, text=True).strip(),
        "snapshot": str(SNAP), "sourceSha256": product, "overlaySha256": overlays,
        "guardSha256": sha(guard), "nodeSha256": NODE_SHA, "socketUtf8Bytes": sockets,
        "account": str(ACCOUNT), "data": str(DATA), "cache": str(CACHE),
    })
    bind(BASE / "native51-marker.json", {"enabled": False, "testMarker": MARKER, "appData": str(DATA), "appCache": str(CACHE), "accountHome": str(ACCOUNT)})

if __name__ == "__main__":
    assert len(sys.argv) == 2
    main(sys.argv[1])
