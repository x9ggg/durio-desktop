"""Reclaim only Q1's successfully linked, unshared debug objects in an idle coordinated target."""
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess

HERE = Path(__file__).resolve().parent
Q1 = HERE.parent / "native"
OUT = HERE / "reclaim-q1"
OUT.mkdir()


def load(path):
    return json.loads(path.read_text())


def write(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


post = load(Q1 / "build-1/post-build.json")
bundle_plan = load(Q1 / "build-1/bundle.plan.json")
binding = load(Q1 / "built-binding.json")
source = load(Q1 / "source-binding.json")
target = Path(bundle_plan["target"])
deps = target / "debug/deps"
root = Path("/private/tmp/d51q1")
assert Path(binding["bundle"]).parent == root
stems = {
    "host-guard": Path(post["guardTestBinary"]),
    "bundle": deps / "durio_desktop_native51-df1daee31a5c1de8",
}
assert all(bin.parent == deps for bin in stems.values())
assert sha(stems["host-guard"]) == post["guardTestBinarySha256"]
assert sha(stems["bundle"]) == binding["appSha256"]


def guard():
    lsof = subprocess.run(["/usr/sbin/lsof", "-nP", "-Fpcfn"], capture_output=True, text=True, check=True)
    assert not lsof.stderr
    handles = [line for line in lsof.stdout.splitlines() if any(line.startswith("n"+p) for p in [str(target), str(root), bundle_plan["tmpdir"]])]
    proc = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in proc.splitlines() if
              (name := Path(line.strip().split(None, 1)[-1]).name) in {"cargo","rustc","clippy-driver","durio-supervisor"} or
              name.startswith("durio-desktop")]
    free = os.statvfs(target)
    result = {"targetAndQ1Handles": handles, "compilerAndAppProcesses": active, "freeBytes": free.f_bavail * free.f_frsize}
    assert not handles and not active, result
    return result


def metadata(info):
    return [info.st_dev, info.st_ino, info.st_nlink, info.st_uid, info.st_mode, info.st_size, info.st_blocks,
            info.st_ctime_ns, info.st_mtime_ns]


def outside(excluded):
    digest = hashlib.sha256()
    count = 0
    for path in sorted(target.rglob("*")):
        if path in excluded:
            continue
        info = path.lstat()
        # Removing owned objects changes the parent directory metadata only.
        identity = metadata(info) if path != deps else [info.st_dev, info.st_ino, info.st_mode]
        digest.update(json.dumps([str(path.relative_to(target)), identity], separators=(",", ":")).encode() + b"\n")
        count += 1
    return {"entries": count, "metadataSha256": digest.hexdigest()}


def protected():
    files = {}
    for name, expected in binding["bundleFiles"].items():
        actual = Path(binding["bundle"]) / name
        files[str(actual)] = sha(actual)
        assert files[str(actual)] == expected
    for name, original in source["sourceSha256"].items():
        actual = Path(source["snapshot"]) / name
        files[str(actual)] = sha(actual)
        assert files[str(actual)] == source["overlaySha256"].get(name, original)
    for name, expected in binding["frontendAssets"].items():
        actual = Path(source["snapshot"]) / name
        files[str(actual)] = sha(actual)
        assert files[str(actual)] == expected
    for file in [*stems.values(), target / "debug/durio-desktop-native51",
                 target / "debug/durio-supervisor", root / "source/apps/desktop/sidecars/node/bin/node",
                 root / "native51-marker.json"]:
        files[str(file)] = sha(file)
    return files


before_guard = guard()
objects = {}
for label, binary in stems.items():
    started = (Q1 / "build-1" / (label + ".plan.json")).stat().st_mtime_ns
    stopped = binary.stat().st_mtime_ns
    pattern = re.compile(re.escape(binary.name) + r"\.durio_desktop_native51\.[0-9a-f]+-cgu\.[0-9]+\.rcgu\.o")
    for path in deps.glob(binary.name + "*.rcgu.o"):
        info = path.lstat()
        assert pattern.fullmatch(path.name) and stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_uid == os.getuid()
        assert started <= info.st_mtime_ns <= stopped and path.resolve() == path
        with path.open("rb") as file:
            assert file.read(4) in {bytes.fromhex("cffaedfe"), bytes.fromhex("feedfacf")}
        objects[path] = {"kind": label, "metadata": metadata(info), "sha256": sha(path)}
    assert sum(o["kind"] == label for o in objects.values()) == 16
protected_before = protected()
outside_before = outside(objects)
write("before.json", {"guard":before_guard, "objects":{str(p):v for p,v in objects.items()},
                     "outside":outside_before, "protectedSha256":protected_before})
guard()
for path, recorded in objects.items():
    assert metadata(path.lstat()) == recorded["metadata"]
    path.unlink()
outside_after = outside(objects)
protected_after = protected()
after_guard = guard()
write("after.json", {"guard":after_guard, "outside":outside_after, "protectedSha256":protected_after,
                     "removedOnly": [str(path) for path in objects if not path.exists()]})
assert outside_after == outside_before and protected_after == protected_before
assert all(not p.exists() for p in objects)
print(json.dumps({"count":len(objects),"outside":outside_after["entries"],"protected":len(protected_after),
                  "freeBefore":before_guard["freeBytes"],"freeAfter":after_guard["freeBytes"]}))
