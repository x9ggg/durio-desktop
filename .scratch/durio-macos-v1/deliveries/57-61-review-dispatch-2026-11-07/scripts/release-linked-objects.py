"""During our lease, release only our confirmed, unreferenced link temporaries."""

import hashlib
import json
import os
from pathlib import Path
import stat
import struct
import subprocess
import sys


target, delivery, binding_file, audit, output = map(Path, sys.argv[1:])
target = target.resolve(strict=True)
delivery = delivery.resolve(strict=True)
objects_dir = target / "debug/deps"
raw = delivery / "raw"
assert audit.resolve(strict=True).parent == raw
assert binding_file.resolve(strict=True).parent == raw
assert output.resolve().parent == raw
root = delivery.parents[3]


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def free():
    info = os.statvfs(target)
    return info.f_bavail * info.f_frsize


def save(path, data):
    with path.open("x") as file:
        json.dump(data, file, indent=2)
        file.write("\n")
        file.flush()
        os.fsync(file.fileno())
    assert json.loads(path.read_text()) == data, path


def candidate(path, key):
    assert path.parent == objects_dir and path.name.endswith(".rcgu.o"), path
    info = path.lstat()
    assert stat.S_ISREG(info.st_mode) and info.st_uid == os.getuid() and info.st_nlink == 1, path
    assert [info.st_dev, info.st_ino, info.st_mtime_ns, info.st_size, info.st_blocks] == key, path
    with path.open("rb") as file:
        magic, cpu, _, file_type = struct.unpack("<4I", file.read(16))
    assert (magic, cpu, file_type) == (0xFEEDFACF, 0x0100000C, 1), path


bindings = json.loads(binding_file.read_text())
executables = {
    path: bindings[role]["sha256"]
    for role in ("desktop", "supervisor")
    for path in bindings[role]["compilerOutputs"]
}
assert len(executables) >= 2
candidates = {}
for line in audit.read_text().splitlines():
    row = json.loads(line)
    if row["exitCode"] != 0:
        continue
    matching = {name for name, sha in row.get("binaries", {}).items() if executables.get(name) == sha}
    if not matching:
        continue
    assert Path(row["source"]).is_relative_to(root)
    for name in matching:
        assert digest(Path(name)) == executables[name]
    for name, key in row.get("newLinkedTemporaries", {}).items():
        path = Path(name)
        assert any(path.name.startswith(Path(binary).name + ".") for binary in matching), path
        candidate(path, key)
        candidates[name] = key
assert candidates
handles = subprocess.run(["lsof", "-t", "-nP", *sorted(candidates)], capture_output=True)
assert handles.returncode == 1 and not handles.stdout and not handles.stderr, handles.returncode


def metadata():
    count = 0
    check = hashlib.sha256()
    for directory, dirs, names in os.walk(target):
        dirs.sort()
        for name in sorted(names + dirs):
            path = Path(directory) / name
            if str(path) in candidates or path == objects_dir:
                continue
            info = path.lstat()
            record = [
                str(path), info.st_dev, info.st_ino, info.st_mode, info.st_uid,
                info.st_nlink, info.st_size, info.st_mtime_ns, info.st_ctime_ns,
            ]
            check.update(json.dumps(record, separators=(",", ":")).encode() + b"\n")
            count += 1
    return {"count": count, "sha256": check.hexdigest()}


protected = {Path(name) for name in executables}
protected.update(Path(bindings[role]["path"]) for role in ("desktop", "supervisor"))
protected.update(Path(bindings[role]["externPlatform"]["path"]) for role in ("desktop", "supervisor"))
protected.update(p for p in raw.rglob("*") if p.is_file())
protected.update(p for p in (root / "target/coverage").rglob("*") if p.is_file())
assert not set(candidates).intersection(str(p) for p in protected)


def checks():
    return {str(path): digest(path) for path in sorted(protected)}


def parent():
    info = objects_dir.lstat()
    return {
        "path": str(objects_dir), "device": info.st_dev, "inode": info.st_ino,
        "mode": info.st_mode, "nlink": info.st_nlink, "mtimeNs": info.st_mtime_ns,
    }


before = {
    "metadata": metadata(), "parent": parent(), "sha256": checks(),
    "candidates": candidates, "freeBytes": free(),
}
save(output.with_suffix(".before.json"), before)
for name, key in candidates.items():
    path = Path(name)
    candidate(path, key)
    path.unlink()
after = {
    "metadata": metadata(), "parent": parent(), "sha256": checks(), "freeBytes": free(),
    "removed": sorted(name for name in candidates if not os.path.lexists(name)),
    "knownAllocatedBytesReleased": sum(row[-1] * 512 for row in candidates.values()),
}
save(output.with_suffix(".after.json"), after)
assert after["metadata"] == before["metadata"]
assert after["sha256"] == before["sha256"]
assert after["removed"] == sorted(candidates)
assert after["parent"]["nlink"] == before["parent"]["nlink"] - len(candidates)
assert all(after["parent"][key] == before["parent"][key] for key in ("path", "device", "inode", "mode"))
