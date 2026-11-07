"""Release only this invocation's single-link, already-linked Mach-O objects."""

import hashlib
import json
import os
from pathlib import Path
import stat
import struct
import subprocess
import sys

candidates_path, review, target = map(Path, sys.argv[1:])
candidates = json.loads(candidates_path.read_text())["candidates"]
assert candidates
paths = {row["path"] for row in candidates}
assert len(paths) == len(candidates)
uid = os.getuid()


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def stat_key(st):
    return (st.st_dev, st.st_ino, st.st_mode, st.st_uid, st.st_nlink, st.st_size, st.st_mtime_ns, st.st_ctime_ns)


def outside_scope():
    snapshots = {}
    for directory, _, names in os.walk(target):
        for name in names:
            path = str(Path(directory) / name)
            if path not in paths:
                snapshots[path] = stat_key(os.lstat(path))
    return snapshots


def protected():
    items = set()
    for name in ("final-rustc-bind.jsonl", "mutant-rustc-bind.jsonl", "hook-rustc-bind.jsonl"):
        log = review / "raw" / name
        if not log.is_file():
            continue
        for line in log.read_text().splitlines():
            record = json.loads(line)
            items.update(Path(p) for p in record.get("platformArtifacts", {}))
            items.update(Path(p) for p in record.get("binaries", {}))
    for name in ("rust-red-binaries.sha256", "coverage-supervisor.sha256"):
        for line in (review / "raw" / name).read_text().splitlines():
            items.add(Path(line.split(maxsplit=1)[1]))
    items.add(Path(json.loads((review / "raw/coverage-export.json").read_text())["binary"]))
    items.update(path for path in (review / "raw").rglob("*") if path.is_file())
    items.update(path for path in Path("target/coverage").rglob("*") if path.is_file())
    return {str(path): digest(path) for path in sorted(items) if path.is_file()}


def candidate(path, row):
    assert path.parent == target / "debug/deps" and path.name.endswith(".rcgu.o"), path
    st = path.lstat()
    assert stat.S_ISREG(st.st_mode) and st.st_uid == row["uid"] == uid and st.st_nlink == row["nlink"] == 1
    assert (st.st_dev, st.st_ino, st.st_birthtime, st.st_mtime_ns, st.st_blocks * 512) == (
        row["device"], row["inode"], row["birth"], row["mtimeNs"], row["physicalBytes"]
    )
    with path.open("rb") as file:
        magic, cpu, _, filetype = struct.unpack("<4I", file.read(16))
    assert (magic, cpu, filetype) == (0xFEEDFACF, 0x0100000C, 1), path


ps = subprocess.run(["ps", "-axo", "pid=,comm=,args="], capture_output=True, text=True, check=True)
for line in ps.stdout.splitlines():
    fields = line.strip().split(maxsplit=2)
    if len(fields) == 3 and int(fields[0]) not in {os.getpid(), os.getppid()}:
        assert str(target) not in fields[2] or fields[1].endswith(("/zsh", "/bash", "/ps")), fields[:2]
use = subprocess.run(["lsof", "-t", "-nP", *sorted(paths)], capture_output=True, text=True)
assert use.returncode == 1 and not use.stdout and not use.stderr, (use.returncode, use.stdout, use.stderr)
originals = outside_scope()
pinned = protected()
for row in candidates:
    path = Path(row["path"])
    assert str(path) not in pinned
    candidate(path, row)
before = os.statvfs(target)
for row in candidates:
    path = Path(row["path"])
    candidate(path, row)
    path.unlink()
after = os.statvfs(target)
assert originals == outside_scope()
assert pinned == protected()
print(json.dumps({
    "linkedTemporaryObjectsReleased": len(candidates),
    "knownAllocatedBytesReleased": sum(r["physicalBytes"] for r in candidates),
    "outsideMetadataVerified": len(originals),
    "protectedSha256Verified": len(pinned),
    "freeBefore": before.f_bavail * before.f_frsize,
    "freeAfter": after.f_bavail * after.f_frsize,
}, indent=2))
