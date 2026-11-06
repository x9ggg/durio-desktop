#!/usr/bin/env python3
"""Verify the original protected bytes and the exact append-only migration merge."""
import datetime
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
DELIVERY = Path(__file__).resolve().parents[1]
BACKUP = DELIVERY / "sync-prep-1"
OUT = BACKUP / "post-sync-verification.json"
assert not OUT.exists(), "Never replace a previous audit"
manifest = json.loads((BACKUP / "manifest.json").read_text())


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def check_bytes(raw, expected):
    assert len(raw) == expected["bytes"]
    assert sha(raw) == expected["sha256"]


def literals(raw):
    body = raw.decode().split("const MIGRATIONS: &[&str] = &[", 1)[1].split("pub struct CoreStore", 1)[0]
    return re.findall(r'"(?:[^"\\]|\\.)*"', body, re.S)


def sql_hash(literal):
    return sha(json.loads(literal.replace("\n", "\\n")).encode())


assert git("rev-parse", "HEAD").decode().strip() == manifest["target"]
assert git("branch", "--show-current").decode().strip() == "codex/p1-72-user-release-integrated"
assert git("rev-parse", "refs/heads/" + manifest["branch"]).decode().strip() == manifest["head"]
assert git("ls-files", "-u") == b""
assert git("diff", "--cached", "--name-only").decode().splitlines() == ["apps/desktop/src-tauri/src/store.rs"]
for name, expected in manifest["artifacts"].items():
    check_bytes((BACKUP / name).read_bytes(), expected)

verified = {}
with tempfile.TemporaryDirectory(prefix="durio72-verify-original-") as directory:
    original = Path(directory)
    for name in manifest["trackedChanged"]:
        path = original / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(git("show", manifest["head"] + ":" + name))
    patch = subprocess.run(
        ["/usr/bin/patch", "--batch", "-p1", "-d", str(original), "-i", str(BACKUP / "tracked.patch")],
        cwd=ROOT, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True,
    )
    for name in manifest["trackedChanged"]:
        raw = (original / name).read_bytes()
        check_bytes(raw, manifest["sourceAndEvidenceFiles"][name])
        verified[name] = {"source": "base commit plus protected tracked.patch", "sha256": sha(raw)}

with tarfile.open(BACKUP / "untracked-and-all-delivery.tar.gz", "r:gz") as archive:
    names = [member.name for member in archive.getmembers()]
    assert len(names) == len(set(names)), "Ambiguous duplicate archive paths"
    for name, expected in manifest["sourceAndEvidenceFiles"].items():
        if name in verified:
            continue
        member = archive.getmember(name)
        assert member.isfile(), name
        raw = archive.extractfile(member).read()
        check_bytes(raw, expected)
        verified[name] = {"source": "protected archive member", "sha256": sha(raw)}

assert len(verified) == len(manifest["sourceAndEvidenceFiles"]) == 234
delivery_prefix = str(DELIVERY.relative_to(ROOT)) + "/"
evidence = [name for name in verified if name.startswith(delivery_prefix)]
for name in evidence:
    check_bytes((ROOT / name).read_bytes(), manifest["sourceAndEvidenceFiles"][name])

store_name = "apps/desktop/src-tauri/src/store.rs"
stage3 = (BACKUP / "store-stage-3.rs.snapshot").read_bytes()
check_bytes(stage3, manifest["sourceAndEvidenceFiles"][store_name])
incoming = git("show", manifest["target"] + ":" + store_name)
stage2 = (BACKUP / "store-stage-2.rs.snapshot").read_bytes()
assert incoming == stage2
current = (ROOT / store_name).read_bytes()
assert git("show", ":" + store_name) == current
ours, theirs, merged = map(literals, (stage3, incoming, current))
assert (len(ours), len(theirs), len(merged)) == (35, 35, 36)
assert ours[:34] == theirs[:34] == merged[:34]
assert merged[:35] == theirs
assert merged[35] == ours[34]
assert sql_hash(merged[34]) == manifest["migration"]["targetPrice35Sha256"]
assert sql_hash(merged[35]) == manifest["migration"]["ourCurrent35Sha256"]

changed = [name for name, expected in manifest["sourceAndEvidenceFiles"].items()
           if sha((ROOT / name).read_bytes()) != expected["sha256"]]
allowed = set(manifest["overlap"]) | {"apps/desktop/src-tauri/src/store/process_release/tests.rs"}
assert set(changed) <= allowed, sorted(set(changed) - allowed)
report = {
    "at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "head": manifest["target"], "branch": "codex/p1-72-user-release-integrated",
    "originalBranchUnchanged": manifest["head"], "unmergedPaths": [],
    "allOriginalFilesVerified": len(verified), "originalEvidenceStillExactInWorkingTree": len(evidence),
    "trackedReconstructionPatchExit": patch.returncode,
    "expectedMergedSourceChanges": changed,
    "first35RawLiteralsEachEqualIncoming": True, "M36RawLiteralEqualsOriginal": True,
    "migrationSqlHashes": [sql_hash(literal) for literal in merged],
    "migrationRawLiteralHashes": [sha(literal.encode()) for literal in merged],
    "originalBytes": verified,
    "execution": "Static byte verification only. No Rust, database, product or native app execution.",
}
OUT.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({k: report[k] for k in ["allOriginalFilesVerified", "originalEvidenceStillExactInWorkingTree", "expectedMergedSourceChanges", "first35RawLiteralsEachEqualIncoming", "M36RawLiteralEqualsOriginal"]}, ensure_ascii=False, indent=2))
