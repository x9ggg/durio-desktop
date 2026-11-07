#!/usr/bin/env python3
"""Prepare the reviewed fixed native73 bytes and disabled entry. No app process is started."""
import hashlib
import json
from pathlib import Path
import plistlib
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
BASE = Path("/private/tmp/d73q1")
ID = "app.durio.t73q1"
assert not BASE.exists() and not BASE.is_symlink(), "never overwrite a prior native experiment"
fixed = json.loads((HERE / "fixed-build-binding.json").read_text())
folder = HERE / "fixed-build"
for name, digest in fixed["files"].items():
    assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == digest, name
BASE.mkdir(mode=0o700)
bundle = BASE / "Durio73.app"
subprocess.run(["/bin/cp", "-cR", fixed["bundle"], str(bundle)], check=True)
macos = bundle / "Contents/MacOS"
subprocess.run(["/bin/cp", "-c", fixed["supervisor"], str(macos / "durio-supervisor")], check=True)
launcher = BASE / "fail_closed_launcher.py"
shutil.copy2(HERE / "fail_closed_launcher.py", launcher)
entry = macos / "launcher73"
entry.write_text('#!/bin/sh\nexec /usr/bin/python3 "/private/tmp/d73q1/fail_closed_launcher.py"\n')
entry.chmod(0o755)
plist = bundle / "Contents/Info.plist"
info = plistlib.loads(plist.read_bytes())
assert info["CFBundleIdentifier"] == ID
info["CFBundleExecutable"] = "launcher73"
plist.write_bytes(plistlib.dumps(info))
data = BASE / f"home/Library/Application Support/{ID}"
cache = BASE / f"home/Library/Caches/{ID}"
account = BASE / "account-home"
workspace = BASE / "workspace"
for path in [data, cache, account / "Library/Keychains", workspace]:
    path.mkdir(mode=0o700, parents=True)
(workspace / "exit-red.txt").write_text("on-disk baseline\n")
marker = json.loads((HERE / "marker.template.json").read_text())
marker.update(appSha256=fixed["appSha256"], supervisorSha256=fixed["supervisorSha256"])
assert marker["enabled"] is False
marker_path = BASE / "native73-marker.json"
marker_path.write_text(json.dumps(marker, indent=2) + "\n")
marker_path.chmod(0o600)
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
binding = {"base": str(BASE), "bundle": str(bundle), "identifier": ID, "workspace": str(workspace),
           "marker": marker, "fixedBuildManifestSha256": sha(HERE / "fixed-build-binding.json"),
           "files": {str(p.relative_to(BASE)): sha(p) for p in bundle.rglob("*") if p.is_file()},
           "launcherSha256": sha(launcher), "markerSha256": sha(marker_path), "launched": False,
           "scope": "disabled entry prepared; no signing, app exec, model, credential or TCC operation"}
(HERE / "prepared-bundle-binding.json").write_text(json.dumps(binding, indent=2) + "\n")
print(json.dumps({"bundle": str(bundle), "identifier": ID, "enabled": False,
                  "appSha256": marker["appSha256"], "supervisorSha256": marker["supervisorSha256"]}))
