#!/usr/bin/env python3
"""Protect and verify the one authorized final metadata-only fast-forward."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
OUT = ROOT / "target/72-user-release-final-sync-1"
TARGET = "a54f5b3a4ae518d273c2644070e9279c3777631e"
git = lambda *args: subprocess.check_output(["git", *args], cwd=ROOT)
sha = lambda data: hashlib.sha256(data).hexdigest()
def names(*args):
    return git(*args, "-z").decode().strip("\0").split("\0") if git(*args, "-z") else []
def literals(data):
    body = data.decode().split("const MIGRATIONS: &[&str] = &[", 1)[1].split("pub struct CoreStore", 1)[0]
    return re.findall(r'"(?:[^"\\]|\\.)*"', body, re.S)
def migrations():
    current = literals((ROOT / "apps/desktop/src-tauri/src/store.rs").read_bytes())
    incoming = literals(git("show", TARGET + ":apps/desktop/src-tauri/src/store.rs"))
    golden = json.loads((D / "sync-prep-1/post-sync-verification.json").read_text())
    assert len(current) == 36 and len(incoming) == 35
    assert current[:35] == incoming
    assert sha(current[35].encode()) == golden["migrationRawLiteralHashes"][35]
    return {"first35RawLiteralsEachEqualIncoming": True, "M36RawLiteralEqualsOriginal": True, "rawLiteralSha256": [sha(s.encode()) for s in current], "sqlSha256": [sha(json.loads(s.replace("\n", "\\n")).encode()) for s in current]}
assert git("branch", "--show-current").decode().strip() == "codex/p1-72-user-release-integrated"
assert git("rev-parse", "refs/heads/codex/p1-72-user-release").decode().strip() == "fcf0edca41ed2eb68110fc48cdb3251eed3a45ac"
assert git("ls-files", "-u") == b""
assert names("diff", "--cached", "--name-only") == ["apps/desktop/src-tauri/src/store.rs"]
if sys.argv[1] == "prepare":
    assert git("rev-parse", "HEAD").decode().strip() == "ee47848f95a3a4e659c269df0ac9d7031f0c43de"
    assert not OUT.exists()
    OUT.mkdir()
    incoming = names("diff", "--name-only", "HEAD", TARGET)
    assert all(n.startswith(".scratch/") for n in incoming), incoming
    tracked = names("diff", "HEAD", "--name-only")
    untracked = names("ls-files", "--others", "--exclude-standard")
    for path in tracked + untracked:
        assert not any(path == other or path.startswith(other + "/") or other.startswith(path + "/") for other in incoming), path
    paths = set(tracked + untracked) | {str(p.relative_to(ROOT)) for p in D.rglob("*") if p.is_file()}
    for pattern in ["target/72-user-release-*/**/durio_desktop-*", "target/native72a-short-id-harness-1/*"]:
        paths.update(str(p.relative_to(ROOT)) for p in ROOT.glob(pattern) if p.is_file())
    expected = {n: {"bytes": (ROOT/n).stat().st_size, "sha256": sha((ROOT/n).read_bytes())} for n in sorted(paths)}
    subprocess.run(["cp", "-cR", str(D), str(OUT / "delivery")], check=True)
    for name in tracked + untracked:
        if name.startswith(str(D.relative_to(ROOT)) + "/"):
            continue
        p = OUT / "files" / name
        p.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, p)
    (OUT / "tracked.patch").write_bytes(git("diff", "--binary", "HEAD"))
    (OUT / "staged.patch").write_bytes(git("diff", "--cached", "--binary", "HEAD"))
    index = git("show", ":apps/desktop/src-tauri/src/store.rs")
    (OUT / "index-store.rs.snapshot").write_bytes(index)
    record = {"from": git("rev-parse", "HEAD").decode().strip(), "to": TARGET, "incoming": incoming, "tracked": tracked, "untracked": untracked, "protectedFiles": expected, "indexStoreSha256": sha(index), "migrations": migrations()}
    (OUT / "manifest.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps({"protectedFiles": len(expected), "incomingOnlyMetadata": len(incoming), "tracked": len(tracked), "index": "store only", "sourceCopiedAndAllDeliveryCloned": True}))
elif sys.argv[1] == "verify":
    assert git("rev-parse", "HEAD").decode().strip() == TARGET
    record = json.loads((OUT / "manifest.json").read_text())
    for name, expected in record["protectedFiles"].items():
        p = ROOT / name
        assert p.stat().st_size == expected["bytes"] and sha(p.read_bytes()) == expected["sha256"], name
    assert sha(git("show", ":apps/desktop/src-tauri/src/store.rs")) == record["indexStoreSha256"]
    report = {"head": TARGET, "protectedFilesByteExact": len(record["protectedFiles"]), "indexStoreUnchanged": True, "originalBranchUnchanged": True, "unmerged": [], "migrations": migrations()}
    (OUT / "verified.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({k:v for k,v in report.items() if k != "migrations"}))
else:
    raise AssertionError("prepare or verify only")
