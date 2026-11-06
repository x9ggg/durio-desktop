#!/usr/bin/env python3
"""只读核对和备份：不改工作树、真实索引、refs；不重放或合并。"""
import datetime
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
DELIVERY = Path(__file__).resolve().parents[1]
OUT = DELIVERY / "sync-prep-1"
assert not OUT.exists()
def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)
def names(raw):
    return [p.decode() for p in raw.split(b"\0") if p]
head = git("rev-parse", "HEAD").decode().strip()
branch = git("branch", "--show-current").decode().strip()
assert branch == "codex/p1-72-user-release" and head == "fcf0edca41ed2eb68110fc48cdb3251eed3a45ac"
target = git("rev-parse", "85def").decode().strip()
tracked = names(git("diff", "--name-only", "-z", "HEAD"))
untracked = names(git("ls-files", "--others", "--exclude-standard", "-z"))
staged = names(git("diff", "--cached", "--name-only", "-z"))
assert not staged, "preserve a nonempty index separately before any synchronization"
latest = names(git("diff", "--name-only", "-z", head, target))
product = [p for p in untracked if p.startswith(("apps/", "crates/", "packages/"))]
assert all(p.startswith(str(DELIVERY.relative_to(ROOT)) + "/") or p in product for p in untracked)
files = sorted(set(tracked + product + [str(p.relative_to(ROOT)) for p in DELIVERY.rglob("*") if p.is_file()]))
manifest = {p: {"sha256": hashlib.sha256((ROOT / p).read_bytes()).hexdigest(), "bytes": (ROOT / p).stat().st_size} for p in files}
def migrations(text):
    body = text.split("const MIGRATIONS: &[&str] = &[", 1)[1].split("pub struct CoreStore", 1)[0]
    return [json.loads(s.replace("\n", "\\n")) for s in re.findall(r'"(?:[^"\\]|\\.)*"', body, re.S)]
ours = migrations((ROOT / "apps/desktop/src-tauri/src/store.rs").read_text())
theirs = migrations(git("show", target + ":apps/desktop/src-tauri/src/store.rs").decode())
assert len(ours) == len(theirs) == 35 and ours[:34] == theirs[:34]
with tempfile.TemporaryDirectory(prefix="durio72-sync-backup-") as temporary:
    temp = Path(temporary)
    patch = temp / "tracked.patch"
    patch.write_bytes(git("diff", "--binary", "HEAD"))
    archive = temp / "untracked-and-all-delivery.tar.gz"
    with tarfile.open(archive, "w:gz", dereference=False) as tar:
        for p in product:
            tar.add(ROOT / p, arcname=p)
        tar.add(DELIVERY, arcname=str(DELIVERY.relative_to(ROOT)))
    OUT.mkdir()
    shutil.copyfile(patch, OUT / patch.name)
    shutil.copyfile(archive, OUT / archive.name)
summary = {"at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "head": head, "branch": branch, "target": target, "staged": staged, "trackedChanged": tracked, "untrackedProduct": product, "overlap": sorted(set(tracked + product) & set(latest)), "sourceAndEvidenceFiles": manifest, "migration": {"prior34Unchanged": True, "ourCurrent35Sha256": hashlib.sha256(ours[-1].encode()).hexdigest(), "targetPrice35Sha256": hashlib.sha256(theirs[-1].encode()).hexdigest(), "required": "preserve target price M35 unchanged; append own user-release SQL as M36"}, "artifacts": {p.name: {"sha256": hashlib.sha256(p.read_bytes()).hexdigest(), "bytes": p.stat().st_size} for p in OUT.iterdir()}, "mutations": "none to source/index/refs; only this new backup directory"}
(OUT / "manifest.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({k: summary[k] for k in ["head", "target", "staged", "overlap", "migration"]}, ensure_ascii=False, indent=2))
