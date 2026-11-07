"""Reclaim only the ordinary hook's own 16 disposable desktop link objects."""
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess

HERE = Path(__file__).resolve().parent
HOOK = HERE / "normal-hook-3"
OUT = HERE / "reclaim-hook-3"
OUT.mkdir()


def sha(path):
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


hook = json.loads((HOOK / "binding.json").read_text())
env = dict(line.split("=", 1) for line in (HOOK / "environment.txt").read_text().splitlines())
target = Path(env["CARGO_TARGET_DIR"])
deps = target / "debug/deps"
exe = Path(hook["desktopBinary"])
assert exe.parent == deps and exe.name == "durio_desktop-b959a74dbc7cfee6"
assert (HOOK / "exit.txt").read_text().strip() == "0"
assert sha(exe) == hook["artifactSha256"][str(exe)]


def guard():
    lsof = subprocess.run(["/usr/sbin/lsof", "-nP", "-Fpcfn"], capture_output=True, text=True, check=True)
    assert not lsof.stderr
    paths = [str(target), env["TMPDIR"], "/private/tmp/d51q1"]
    handles = [line for line in lsof.stdout.splitlines() if any(line.startswith("n" + p) for p in paths)]
    ps = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in ps.splitlines()
              if (name := Path(line.strip().split(None, 1)[-1]).name) in {"cargo","rustc","clippy-driver","durio-supervisor"}
              or name.startswith("durio-desktop")]
    fs = os.statvfs(target)
    report = {"paths": paths, "handles": handles, "processes": active, "freeBytes": fs.f_bavail * fs.f_frsize}
    assert not handles and not active, report
    return report


def metadata(path):
    st = path.lstat()
    return [st.st_dev, st.st_ino, st.st_nlink, st.st_uid, st.st_mode, st.st_size, st.st_blocks, st.st_ctime_ns, st.st_mtime_ns]


def outside(excluded):
    digest, count = hashlib.sha256(), 0
    for path in sorted(target.rglob("*")):
        if path in excluded:
            continue
        data = metadata(path)
        if path == deps:
            data = data[:5]  # Parent directory's size/timestamps change as expected.
        digest.update(json.dumps([str(path.relative_to(target)), data], separators=(",", ":")).encode() + b"\n")
        count += 1
    return {"entries": count, "sha256": digest.hexdigest()}


q1 = HERE.parent / "native"
q1_bundle = json.loads((q1 / "built-binding.json").read_text())
q1_guard = json.loads((q1 / "build-1/post-build.json").read_text())
protected = hook["artifactSha256"] | {
    str(Path(q1_bundle["bundle"])/name): digest for name,digest in q1_bundle["bundleFiles"].items()
} | {q1_guard["guardTestBinary"]:q1_guard["guardTestBinarySha256"]}
assert all(sha(path) == digest for path, digest in protected.items())
before_guard = guard()
start = (HOOK / "environment.txt").stat().st_mtime_ns
linked = exe.stat().st_mtime_ns
pattern = re.compile(re.escape(exe.name) + r"\.durio_desktop\.[0-9a-f]+-cgu\.[0-9]+\.rcgu\.o")
files = {}
for path in deps.glob(exe.name + "*.rcgu.o"):
    info = path.lstat()
    if not start <= info.st_mtime_ns <= linked:
        continue
    assert pattern.fullmatch(path.name) and stat.S_ISREG(info.st_mode)
    assert info.st_nlink == 1 and info.st_uid == os.getuid() and path.resolve() == path
    assert start <= info.st_ctime_ns <= linked
    with path.open("rb") as file:
        assert file.read(4) in {bytes.fromhex("cffaedfe"), bytes.fromhex("feedfacf")}
    files[path] = {"sha256":sha(path), "metadata":metadata(path)}
assert len(files) == 16, list(files)
outside_before = outside(files)
(OUT / "before.json").write_text(json.dumps({"guard":before_guard,"outside":outside_before,
    "protected":protected,"objects":{str(p):data for p,data in files.items()}},indent=2)+"\n")
guard()
for path,data in files.items():
    assert metadata(path)==data["metadata"]
    path.unlink()
outside_after = outside(files)
after_guard = guard()
assert all(not p.exists() for p in files) and outside_after == outside_before
assert all(sha(path) == digest for path, digest in protected.items())
(OUT / "after.json").write_text(json.dumps({"guard":after_guard,"outside":outside_after,
    "protected":protected,"removedOnly":[str(p) for p in files]},indent=2)+"\n")
print(json.dumps({"objects":len(files),"outside":outside_after["entries"],"protected":len(protected),
                  "freeBefore":before_guard["freeBytes"],"freeAfter":after_guard["freeBytes"]}))
