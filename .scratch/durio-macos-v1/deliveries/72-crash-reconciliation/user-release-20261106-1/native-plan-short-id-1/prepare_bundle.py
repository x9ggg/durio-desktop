#!/usr/bin/env python3
"""Preserve the failed v2 shell, then prepare the short-ID v3 shell."""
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
ID = "app.durio.t72a1106"
OVERLAY = ROOT / "target/native72a-source-short-id-1"
OUT = D / "checks/native-bundle-short-id-prepared-1"
assert not OUT.exists() and BASE.resolve() == BASE and SHORT.is_symlink() and SHORT.resolve() == BASE
OUT.mkdir()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
old = json.loads((D / "checks/native-bundle-account-prepared-1/binding.json").read_text())
marker_path = BASE / "native72a-marker.json"
disabled = (D / "checks/native72a-account-observation-1/marker-after-sunlen-disable.json").read_bytes()
assert marker_path.read_bytes() == disabled and json.loads(disabled)["enabled"] is False
for name, digest in old["fileSha256"].items():
    if name != str(marker_path):
        assert sha(Path(name)) == digest, name
build = json.loads((D / "checks/native-build-short-id-1/metadata.json").read_text())
for name, item in build["artifacts"].items():
    assert sha(ROOT / name) == item["sha256"], name
for name, digest in json.loads((D / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())["inputs"].items():
    assert sha(ROOT / name) == digest, name
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4")
env.pop("RUSTC_WORKSPACE_WRAPPER", None)
argv = ["cargo", "build", "--offline", "-p", "durio-supervisor", "--message-format=json"]
compiled = subprocess.run(argv, cwd=OVERLAY, env=env, capture_output=True)
(OUT / "supervisor-compile.jsonl").write_bytes(compiled.stdout)
(OUT / "supervisor-compile.stderr.txt").write_bytes(compiled.stderr)
assert compiled.returncode == 0, compiled.stderr.decode()
artifacts = [json.loads(line) for line in compiled.stdout.splitlines()]
supervisors = [a["executable"] for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("target", {}).get("kind") == ["bin"] and a.get("target", {}).get("name") == "durio-supervisor"]
assert len(supervisors) == 1, supervisors
account = BASE / "account-home"
for path in [account, account / "Library", account / "Library/Keychains"]:
    assert path.is_dir() and not path.is_symlink() and path.stat().st_uid == os.getuid()
assert not list((account / "Library/Keychains").iterdir())
data = BASE / "home/Library/Application Support" / ID
cache = BASE / "home/Library/Caches" / ID
for path in [data, cache]:
    assert not path.exists() and not path.is_symlink()
    path.mkdir(parents=True)
bundle = BASE / "Durio72A.app"
old_bundle = BASE / "Durio72A-before-short-id.app"
assert not old_bundle.exists()
bundle.rename(old_bundle)
launcher = BASE / "fail_closed_launcher.py"
old_launcher = BASE / "fail_closed_launcher.before-short-id.py"
assert not old_launcher.exists()
launcher.rename(old_launcher)
old_marker = BASE / "native72a-marker.v2-disabled.json"
assert not old_marker.exists()
marker_path.rename(old_marker)
shutil.copytree(Path(build["bundle"]), bundle)
macos = bundle / "Contents/MacOS"
app = macos / "durio-desktop"
(macos / "durio-desktop-native72a").rename(app)
supervisor = macos / "durio-supervisor"
shutil.copy2(supervisors[0], supervisor)
shutil.copy2(HERE / "fail_closed_launcher.py", launcher)
entry = macos / "launcher72a"
entry.write_text('#!/bin/sh\nexec /usr/bin/python3 "/private/tmp/durio-t72-user-release-20261106-1/fail_closed_launcher.py"\n')
entry.chmod(0o755)
plist_path = bundle / "Contents/Info.plist"
plist = plistlib.loads(plist_path.read_bytes())
assert plist["CFBundleIdentifier"] == ID
plist["CFBundleExecutable"] = "launcher72a"
plist_path.write_bytes(plistlib.dumps(plist))
marker = {"testMarker": "durio-t72a-native-20261106-1-v3-short-id", "enabled": True, "accountHome": str(account), "appData": str(data), "appCache": str(cache), "appSha256": sha(app), "supervisorSha256": sha(supervisor)}
marker_path.write_text(json.dumps(marker, indent=2) + "\n")
metadata = {"base": str(BASE), "short": str(SHORT), "bundle": str(bundle), "identifier": ID, "accountHome": str(account), "marker": marker, "fileSha256": {str(p): sha(p) for p in [app, supervisor, launcher, entry, plist_path, marker_path]}, "overlay": str(OVERLAY), "guardSha256": build["guardSha256"], "supervisorCompileArgv": argv, "overlayBinding": str(HERE / "source-binding.json"), "preservedV2Bundle": str(old_bundle), "preservedV2Launcher": str(old_launcher), "preservedV2DisabledMarker": str(old_marker), "preservedV2DisabledMarkerSha256": sha(old_marker), "scope": "prepared only; fresh data/cache, no seed/launch/GUI, credentials, model, signature, TCC or default data"}
(OUT / "binding.json").write_text(json.dumps(metadata, indent=2) + "\n")
print(json.dumps({"appSha256": marker["appSha256"], "supervisorSha256": marker["supervisorSha256"], "binding": str(OUT / "binding.json")}))
