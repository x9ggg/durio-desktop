"""Only the root-authorized Q2 guard and rebound mutant's completed link objects."""
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess

HERE = Path(__file__).resolve().parent
Q1 = HERE.parent / "native"
LATE = HERE.parent / "late-write-boundary-1"
MUT = LATE / "rebound/mutation-mutant-1"
OUT = HERE / "reclaim-two-linked-caches"
OUT.mkdir()


def load(path):
    return json.loads(path.read_text())


def write(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def sha(path):
    with Path(path).open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


q2 = load(HERE / "guard-binding.json")
q1 = load(Q1 / "built-binding.json")
release = load(HERE / "release-before-bundle.json")
assert not release["bundleStarted"] and not release["markerEnabled"]
assert load(Path("/private/tmp/d51q2/native51-marker.json"))["enabled"] is False
assert sha(HERE / "guard-binding.json") == release["guardBindingSha256"]
assert sha(HERE / "runtime-binding.json") == release["runtimeBindingSha256"]
assert sha(HERE / "source-binding.json") == release["sourceBindingSha256"]
assert load(LATE / "rebound/mutation-result.json")["verdict"] == "KILLED"
test = load(HERE / "build-guard-1/host-guard.plan.json")
target = Path(test["target"])
deps = target / "debug/deps"
host = Path(q2["binary"])
mutant = load(MUT / "actual-binary.json")
mut = Path(mutant["path"])
assert host.parent == mut.parent == deps
assert host.name == "durio_desktop_native51q2-fe6f5cd4a7eff5e3" and mut.name == "durio_desktop-b959a74dbc7cfee6"


def guard():
    paths = [str(target), test["tmpdir"], "/private/tmp/d51q1", "/private/tmp/d51q2"]
    raw = subprocess.run(["/usr/sbin/lsof", "-nP", "-Fpcfn"], capture_output=True, text=True, check=True)
    assert not raw.stderr
    handles = [line for line in raw.stdout.splitlines() if any(line.startswith("n" + path) for path in paths)]
    ps = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    processes = [line for line in ps.splitlines()
                 if (name := Path(line.strip().split(None, 1)[-1]).name) in {"cargo","rustc","clippy-driver","durio-supervisor"}
                 or name.startswith("durio-desktop")]
    free = os.statvfs(target)
    result = {"paths":paths,"handles":handles,"processes":processes,"freeBytes":free.f_bavail*free.f_frsize}
    assert not handles and not processes, result
    return result


def metadata(info):
    return [info.st_dev,info.st_ino,info.st_nlink,info.st_uid,info.st_mode,info.st_size,info.st_blocks,
            info.st_ctime_ns,info.st_mtime_ns]


def outside(excluded):
    digest, count = hashlib.sha256(), 0
    for path in sorted(target.rglob("*")):
        if path in excluded:
            continue
        info = path.lstat()
        data = metadata(info)
        # On APFS direct file unlink also decreases the parent directory's nlink.
        if path == deps:
            data = [info.st_dev, info.st_ino, info.st_uid, info.st_mode]
        digest.update(json.dumps([str(path.relative_to(target)),data],separators=(",",":")).encode()+b"\n")
        count += 1
    return {"count":count,"sha256":digest.hexdigest()}


def protected():
    q1_guard=load(Q1 / "build-1/post-build.json")
    source=load(HERE / "source-binding.json")
    runtime=load(HERE / "runtime-binding.json")
    hook=load(LATE / "normal-hook-3/binding.json")
    worker=target / "debug/durio-supervisor"
    files={str(host):q2["binarySha256"],str(mut):mutant["sha256"],
           str(worker):hook["artifactSha256"][str(worker)],q1_guard["guardTestBinary"]:q1_guard["guardTestBinarySha256"]}
    files.update({str(Path(q1["bundle"])/name):digest for name,digest in q1["bundleFiles"].items()})
    for name,digest in source["sourceSha256"].items():
        files[str(Path(source["snapshot"])/name)] = source["overlaySha256"].get(name,digest)
    for name,digest in q2["frontendAssets"].items():
        files[str(Path(source["snapshot"])/name)] = digest
    files[runtime["node"]["file"]] = runtime["node"]["sha256"]
    for line in (LATE / "rebound/artifacts.sha256").read_text().splitlines():
        digest, path = line.split("  ",1)
        files[path] = digest
    for file,digest in files.items():
        assert sha(file) == digest, file
    return files


guard_before = guard()
files = {}
for label, binary, plan, stem, expected in [
    ("q2-guard",host,HERE/"build-guard-1/host-guard.plan.json","durio_desktop_native51q2",212209664),
    ("rebound-mutant",mut,MUT/"plan.json","durio_desktop",205987840),
]:
    start, end = plan.stat().st_mtime_ns,binary.stat().st_mtime_ns
    pattern=re.compile(re.escape(binary.name)+r"\."+stem+r"\.[0-9a-f]+-cgu\.[0-9]+\.rcgu\.o")
    selected=[]
    for path in deps.glob(binary.name+"*.rcgu.o"):
        info=path.lstat()
        if not start <= info.st_mtime_ns <= end:
            continue
        assert pattern.fullmatch(path.name) and path.resolve()==path and stat.S_ISREG(info.st_mode)
        assert start <= info.st_ctime_ns <= end and info.st_uid==os.getuid() and info.st_nlink==1
        with path.open("rb") as f:
            assert f.read(4) in {bytes.fromhex("cffaedfe"),bytes.fromhex("feedfacf")}
        files[path]={"label":label,"sha256":sha(path),"metadata":metadata(info)}
        selected.append(info.st_blocks*512)
    assert len(selected)==16 and sum(selected)==expected, selected
protected_before = protected()
outside_before = outside(files)
nlink_before = deps.stat().st_nlink
write("before.json",{"guard":guard_before,"protected":protected_before,"outside":outside_before,
    "parentNlink":nlink_before,"objects":{str(p):data for p,data in files.items()}})
guard()
for path,data in files.items():
    assert metadata(path.lstat())==data["metadata"]
    path.unlink()
outside_after = outside(files)
protected_after = protected()
guard_after = guard()
nlink_after = deps.stat().st_nlink
removed = [str(path) for path in files if not path.exists()]
write("after.json",{"guard":guard_after,"protected":protected_after,"outside":outside_after,
    "parentNlink":nlink_after,"expectedNlink":nlink_before-len(files),"removedOnly":removed})
assert outside_after==outside_before and protected_after==protected_before and len(removed)==32
assert nlink_before-nlink_after==len(files)
print(json.dumps({"removed":len(removed),"outside":outside_after["count"],"protected":len(protected_after),
                  "parentNlink":[nlink_before,nlink_after],"freeBefore":guard_before["freeBytes"],"freeAfter":guard_after["freeBytes"]}))
