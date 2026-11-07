#!/usr/bin/env python3
"""Refresh only this worktree's offline Node inputs; verify the existing runtime catalog."""
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "Cargo.toml").is_file() and (p / "AGENTS.md").is_file())
OUT = HERE.parent / "checks/private-inputs-1"
RUNTIME_74 = Path("/Users/nineofour/.codex/worktrees/durio-p1-74-tier-a/Durio-desktop/apps/desktop/sidecars")
NODE = ROOT / "apps/desktop/sidecars/node/bin/node"
RUNTIME = ROOT / "apps/desktop/sidecars"
DEPS = ["node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules", "packages/protocol/node_modules"]
LOCK = ROOT / "scripts/tier-a/runtime-lock.json"


def sha(p):
    with p.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2, sort_keys=True)
        f.write("\n")


def contents():
    files, links = {}, {}
    for root in DEPS:
        path = ROOT / root
        if not path.exists():
            continue
        assert path.is_dir() and not path.is_symlink() and path.resolve() == path, root
        for parent, dirs, names in os.walk(path, followlinks=False):
            for name in dirs + names:
                p = Path(parent) / name
                rel = str(p.relative_to(ROOT))
                info = p.lstat()
                if p.is_symlink():
                    assert p.resolve().is_relative_to(ROOT), rel
                    links[rel] = os.readlink(p)
                elif stat.S_ISREG(info.st_mode):
                    files[rel] = {"sha256": sha(p), "mode": stat.S_IMODE(info.st_mode)}
    return {"files": files, "links": links, "lockSha256": sha(ROOT / "pnpm-lock.yaml")}


assert ROOT.name == "Durio-desktop" and ROOT.parent.name == "durio-p1-73-window-quit"
assert NODE.is_file() and sha(NODE) == "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
OUT.mkdir()
before = contents()
write(OUT / "before.json", before)
backup = ROOT / "target/native73-node-before-refresh-1"
backup.mkdir()
for rel in DEPS:
    source = ROOT / rel
    if source.is_dir():
        dest = backup / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["/bin/cp", "-cRp", str(source), str(dest)], check=True)
for rel, info in before["files"].items():
    p = backup / rel
    assert not p.is_symlink() and sha(p) == info["sha256"] and stat.S_IMODE(p.stat().st_mode) == info["mode"], rel
for rel, target in before["links"].items():
    assert os.readlink(backup / rel) == target, rel
write(OUT / "backup.json", {"path": str(backup), "files": len(before["files"]), "links": len(before["links"]), "bytesVerified": True})
env = dict(os.environ, PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN="error", CI="true")
env["PATH"] = str(NODE.parent) + ":" + env["PATH"]
argv = ["pnpm", "install", "--offline", "--frozen-lockfile", "--ignore-scripts"]
with (OUT / "install.stdout.txt").open("xb") as out, (OUT / "install.stderr.txt").open("xb") as err:
    result = subprocess.run(argv, cwd=ROOT, env=env, stdout=out, stderr=err)
after = contents()
write(OUT / "after.json", after)
write(OUT / "install.json", {"argv": argv, "status": result.returncode, "fixedNodeSha256": sha(NODE), "lockStable": before["lockSha256"] == after["lockSha256"], "fileChanges": sorted(k for k in before["files"].keys() | after["files"].keys() if before["files"].get(k) != after["files"].get(k)), "linkChanges": sorted(k for k in before["links"].keys() | after["links"].keys() if before["links"].get(k) != after["links"].get(k))})
assert before["lockSha256"] == after["lockSha256"]
if result.returncode:
    sys.exit(result.returncode)

catalog = json.loads(LOCK.read_text())
assets = {}
for source in catalog["archives"]:
    for item in source["files"]:
        assets[f'{source["id"]}/{item["path"]}'] = (item["sha256"], item["executable"])
for item in catalog["documents"]:
    assets[f'{item["id"]}/{item["path"]}'] = (item["sha256"], False)
verified = {}
for rel, (expected, executable) in assets.items():
    dst = RUNTIME / rel
    if not dst.exists():
        src = RUNTIME_74 / rel
        assert not src.is_symlink() and src.resolve().is_relative_to(RUNTIME_74) and sha(src) == expected, src
        dst.parent.mkdir(parents=True, exist_ok=True)
        assert dst.parent.resolve().is_relative_to(RUNTIME), dst
        subprocess.run(["/bin/cp", "-cp", str(src), str(dst)], check=True)
    assert not dst.is_symlink() and dst.resolve().is_relative_to(RUNTIME) and sha(dst) == expected, dst
    assert os.access(dst, os.X_OK) == executable, dst
    verified[rel] = {"sha256": expected, "executable": executable}
write(OUT / "runtime.json", {"runtimeLockSha256": sha(LOCK), "catalogSource": str(RUNTIME_74), "files": verified, "assetsExecuted": []})
print(json.dumps({"verifiedRuntimeFiles": len(verified), "dependencyFiles": len(after["files"]), "links": len(after["links"]), "receipt": str(OUT)}))
