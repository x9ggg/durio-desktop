#!/usr/bin/env python3
"""Prepare only the fresh synthetic bundle/marker; never execute the app."""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = HERE.parent
BASE = Path("/private/tmp/durio-t72-user-release-20261106-1")
SHORT = Path("/private/tmp/t72a1")
ID = "app.durio.desktop.dev.native72a20261106"
OUT = D / "checks/native-bundle-account-prepared-1"
assert not OUT.exists() and BASE.is_dir() and not BASE.is_symlink() and SHORT.is_symlink() and SHORT.resolve() == BASE
OUT.mkdir()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
old_binding = json.loads((D / "checks/native-bundle-prepared-1/binding.json").read_text())
for name, digest in old_binding["fileSha256"].items():
    if name == str(BASE / "native72a-marker.json"):
        expected = json.loads((D / "checks/native-before-account-disabled-1/binding.json").read_text())["disabledSha256"]
        assert sha(Path(name)) == expected
    else:
        assert sha(Path(name)) == digest, name
assert json.loads((BASE / "native72a-marker.json").read_text())["enabled"] is False
build = json.loads((D / "checks/native-build-account-1/metadata.json").read_text())
for relative, recorded in build["artifacts"].items():
    assert sha(ROOT / relative) == recorded["sha256"], relative
for name, digest in json.loads((D / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())["inputs"].items():
    assert sha(ROOT / name) == digest, name
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4")
env.pop("RUSTC_WORKSPACE_WRAPPER", None)
argv = ["cargo", "build", "--offline", "-p", "durio-supervisor", "--message-format=json"]
compiled = subprocess.run(argv, cwd=ROOT / "target/native72a-source-account-1", env=env, capture_output=True)
(OUT / "supervisor-compile.jsonl").write_bytes(compiled.stdout)
(OUT / "supervisor-compile.stderr.txt").write_bytes(compiled.stderr)
assert compiled.returncode == 0, compiled.stderr.decode()
artifacts = [json.loads(line) for line in compiled.stdout.splitlines()]
supervisors = [a["executable"] for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("target", {}).get("kind") == ["bin"] and a.get("target", {}).get("name") == "durio-supervisor"]
assert len(supervisors) == 1, supervisors
assert BASE.resolve() == BASE
assert SHORT.resolve() == BASE
account = BASE / "account-home"
assert not account.exists() and not account.is_symlink()
(account / "Library/Keychains").mkdir(parents=True)
data = BASE / "home/Library/Application Support" / ID
cache = BASE / "home/Library/Caches" / ID
for path in [data, cache, BASE / "workspace"]:
    path.mkdir(parents=True, exist_ok=True)
bundle = BASE / "Durio72A.app"
old_bundle = BASE / "Durio72A-before-account.app"
assert not old_bundle.exists()
bundle.rename(old_bundle)
shutil.copytree(Path(build["bundle"]), bundle)
macos = bundle / "Contents/MacOS"
app = macos / "durio-desktop"
(macos / "durio-desktop-native72a").rename(app)
supervisor = macos / "durio-supervisor"
shutil.copy2(supervisors[0], supervisor)
launcher = BASE / "fail_closed_launcher.py"
launcher.rename(BASE / "fail_closed_launcher.before-account.py")
shutil.copy2(HERE / "fail_closed_launcher.py", launcher)
entry = macos / "launcher72a"
entry.write_text('#!/bin/sh\nexec /usr/bin/python3 "/private/tmp/durio-t72-user-release-20261106-1/fail_closed_launcher.py"\n')
entry.chmod(0o755)
plist_path = bundle / "Contents/Info.plist"
plist = plistlib.loads(plist_path.read_bytes())
assert plist["CFBundleIdentifier"] == ID
plist["CFBundleExecutable"] = "launcher72a"
plist_path.write_bytes(plistlib.dumps(plist))
marker = {"testMarker": "durio-t72a-native-20261106-1-v2-account", "enabled": True, "accountHome": str(account), "appData": str(data), "appCache": str(cache), "appSha256": sha(app), "supervisorSha256": sha(supervisor)}
marker_path = BASE / "native72a-marker.json"
marker_path.rename(BASE / "native72a-marker.v1-disabled.json")
marker_path.write_text(json.dumps(marker, indent=2) + "\n")
files = [app, supervisor, launcher, entry, plist_path, marker_path]
metadata = {"base": str(BASE), "short": str(SHORT), "bundle": str(bundle), "identifier": ID, "marker": marker, "fileSha256": {str(p): sha(p) for p in files}, "overlay": str(ROOT / "target/native72a-source-account-1"), "guardSha256": build["guardSha256"], "supervisorCompileArgv": argv, "sourceBinding": str(D / "checks/rust-coverage-receipt-integrated-1/receipt.json"), "overlayBinding": str(HERE / "source-binding.json"), "preservedOldBundle": str(old_bundle), "preservedOldMarker": str(BASE / "native72a-marker.v1-disabled.json"), "accountHome": str(account), "scope": "prepared only; no application launch, Host seed, model, credentials, signature, TCC or default data access"}
(OUT / "binding.json").write_text(json.dumps(metadata, indent=2) + "\n")
print(json.dumps(metadata))
