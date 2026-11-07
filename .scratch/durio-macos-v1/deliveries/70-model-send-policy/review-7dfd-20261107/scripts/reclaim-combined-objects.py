#!/usr/bin/env python3
"""Release only verified debug codegen objects from this successful combined test link."""
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys

delivery = Path(__file__).resolve().parent.parent
raw = delivery / "raw"
if len(sys.argv) == 2:
    run = Path(sys.argv[1]).resolve()
    assert run.parent == raw / "mutator-rust-credential-runs"
    out = raw / "reclaim-credential-mutant-objects"
    worker = Path((run / "workspace.txt").read_text().strip())
    assert worker.is_relative_to(Path("target/mutation-workers").resolve())
    test_output = (run / "output.txt").read_text()
    assert "test result: FAILED." in test_output and "used an old credential after the settings save completed" in test_output
    expected_binary_sha256, binary_path = (run / "binary.sha256").read_text().strip().split(maxsplit=1)
    start = (run / "available-kib.txt").stat().st_mtime_ns
    environment_file = raw / "mutator-rust-credential-env.txt"
else:
    out = raw / "reclaim-combined-objects"
    coverage = json.loads((raw / "coverage-export.json").read_text())
    run = json.loads((raw / "green-combined/receipt.json").read_text())
    assert run["verdict"] == "PASS"
    expected_binary_sha256 = coverage["binarySha256"]
    binary_path = coverage["binary"]
    start = int(datetime.fromisoformat(run["startedAt"]).timestamp() * 1_000_000_000)
    environment_file = raw / "combined-green-env.txt"

out.mkdir()
environment = dict(line.split("=", 1) for line in environment_file.read_text().splitlines())
target = Path(environment["CARGO_TARGET_DIR"]).resolve()
temp = Path(environment["TMPDIR"]).resolve()
profiles = Path(environment["LLVM_PROFILES"]).resolve()
binary = Path(binary_path).resolve()
deps = target / "debug/deps"
assert binary.parent == deps
assert re.fullmatch(r"durio_desktop-[0-9a-f]{16}", binary.name)
stop = binary.stat().st_mtime_ns

def sha(file):
    with file.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def metadata(info):
    return [info.st_dev, info.st_ino, info.st_nlink, info.st_uid, info.st_mode,
            info.st_size, info.st_blocks, info.st_ctime_ns, info.st_mtime_ns]

def guard():
    handles = {}
    for path in (target, temp, profiles):
        checked = subprocess.run(["/usr/sbin/lsof", "-nP", "+D", str(path)], capture_output=True, text=True)
        handles[str(path)] = {"exit": checked.returncode, "stdout": checked.stdout, "stderr": checked.stderr}
    processes = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in processes.splitlines() if
              (name := Path(line.strip().split(None, 1)[-1]).name) in
              {"cargo", "rustc", "clippy-driver", "durio-supervisor", "Durio"} or
              name.startswith(("durio-desktop", "durio_desktop"))]
    free = os.statvfs(target)
    result = {"handles": handles, "active": active, "freeBytes": free.f_bavail * free.f_frsize}
    assert not active and all(entry == {"exit": 1, "stdout": "", "stderr": ""} for entry in handles.values()), result
    return result

objects = {}
pattern = re.compile(re.escape(binary.name) + r"\.durio_desktop\.[0-9a-f]+-cgu\.[0-9]+\.rcgu\.o")
for path in deps.glob(binary.name + "*.rcgu.o"):
    info = path.lstat()
    assert pattern.fullmatch(path.name) and stat.S_ISREG(info.st_mode)
    assert info.st_nlink == 1 and info.st_uid == os.getuid()
    assert start <= info.st_mtime_ns <= stop and path.resolve() == path
    with path.open("rb") as stream:
        assert stream.read(4) in {bytes.fromhex("cffaedfe"), bytes.fromhex("feedfacf")}
    objects[path] = {"metadata": metadata(info), "sha256": sha(path)}
assert len(objects) == 16, len(objects)

def outside():
    digest = hashlib.sha256()
    count = 0
    for path in sorted(target.rglob("*")):
        if path in objects:
            continue
        info = path.lstat()
        identity = [info.st_dev, info.st_ino, info.st_mode] if path == deps else metadata(info)
        digest.update(json.dumps([str(path.relative_to(target)), identity], separators=(",", ":")).encode() + b"\n")
        count += 1
    return {"entries": count, "metadataSha256": digest.hexdigest()}

protected_paths = {binary, target / "debug/durio-supervisor",
                   Path("apps/desktop/sidecars/node/bin/node").resolve()}
protected_paths.update(file for file in raw.rglob("*") if file.is_file() and out not in file.parents)
for line in (raw / "combined-platform-link.jsonl").read_text().splitlines():
    record = json.loads(line)
    if linked := record.get("platformExtern"):
        artifact = Path(linked)
        assert sha(artifact) == record["platformExternSha256"]
        protected_paths.add(artifact)
def protected():
    return {str(file): sha(file) for file in sorted(protected_paths)}

def write(name, data):
    (out / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")

before_guard = guard()
before_outside = outside()
before_protected = protected()
assert before_protected[str(binary)] == expected_binary_sha256
assert before_protected[str(target / "debug/durio-supervisor")] == (raw / "combined-supervisor-sha256.txt").read_text().split()[0]
write("before.json", {
    "guard": before_guard, "executedBinary": str(binary),
    "objects": {str(path): record for path, record in sorted(objects.items())},
    "outside": before_outside, "protectedSha256": before_protected,
})
guard()
for path, recorded in objects.items():
    assert metadata(path.lstat()) == recorded["metadata"] and sha(path) == recorded["sha256"]
for path in objects:
    path.unlink()
after_guard = guard()
after_outside = outside()
after_protected = protected()
assert after_outside == before_outside and after_protected == before_protected
assert all(not path.exists() for path in objects)
write("after.json", {
    "guard": after_guard, "outside": after_outside, "protectedSha256": after_protected,
    "removed": list(map(str, sorted(objects))),
})
print(json.dumps({
    "removed": len(objects), "protected": len(after_protected), "outside": after_outside["entries"],
    "freeBefore": before_guard["freeBytes"], "freeAfter": after_guard["freeBytes"],
}))
