"""Root-coordinated maintenance for exactly two linked coverage objects sets."""
from datetime import datetime
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import time

from prepare import BASE, HERE, ROOT, SHARED, sha

OUT = HERE / "reclaim-coverage-link-objects"
DEPS = SHARED / "debug/deps"
LATE = HERE.parent / "late-write-boundary-1"
REBOUND = LATE / "rebound"
RAW64 = (
    ROOT.parent.parent / "durio-p1-review-fix64/Durio-desktop"
    / ".scratch/durio-macos-v1/deliveries/64-interactive-terminal/review-7dfd-20261107/raw"
)


def load(path):
    return json.loads(path.read_text())


def write(name, result):
    path = OUT / name
    with path.open("x") as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2, sort_keys=True)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())
    assert load(path) == result, path
    return sha(path)


def metadata(path):
    s = path.lstat()
    return {
        "device": s.st_dev, "inode": s.st_ino, "mode": s.st_mode, "uid": s.st_uid,
        "gid": s.st_gid, "nlink": s.st_nlink, "bytes": s.st_size, "blocks": s.st_blocks,
        "ctimeNs": s.st_ctime_ns, "mtimeNs": s.st_mtime_ns,
    }


def guard(paths, *, require_idle=True):
    lsof = subprocess.run(["/usr/sbin/lsof", "-nP", "-Fpcfn"], capture_output=True, text=True)
    handles = [line for line in lsof.stdout.splitlines()
               if any(line.startswith("n" + path) for path in paths)]
    ps = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in ps.splitlines()
              if (name := Path(line.strip().split(None, 1)[-1]).name)
              in {"cargo", "rustc", "clippy-driver", "durio-supervisor"} or name.startswith("durio-desktop")]
    fs = os.statvfs(SHARED)
    result = {"scope": paths, "targetHandles": handles, "compilerProcesses": active,
              "lsofStderr": lsof.stderr, "lsofExit": lsof.returncode, "freeBytes": fs.f_bavail * fs.f_frsize,
              "idle": not handles and not active and not lsof.stderr and lsof.returncode == 0}
    assert not require_idle or result["idle"], result
    return result


def outside(excluded):
    digest, count = hashlib.sha256(), 0
    for path in sorted(SHARED.rglob("*")):
        if str(path) in excluded:
            continue
        info = metadata(path)
        if path == DEPS:
            # APFS reports directory entry count as nlink and size as 32 * nlink.
            # The removed entries and the complete parent metadata are recorded separately.
            info = {key: info[key] for key in ("device", "inode", "mode", "uid", "gid")}
        digest.update(json.dumps([str(path.relative_to(SHARED)), info], sort_keys=True).encode() + b"\n")
        count += 1
    return {"count": count, "sha256": digest.hexdigest()}


def ns(value):
    return int(datetime.fromisoformat(value).timestamp() * 10**9)


def receipt(folder):
    result = load(folder / "receipt.json")
    assert result["verdict"] == "PASS" and result["process"]["exitCode"] == 0
    for name, expected in result["artifacts"].items():
        assert sha(folder / name) == expected
    return result


def selection(label, binary, revision, receipt_info, expected_bytes):
    selected = {}
    start, end = (ns(receipt_info[key]) for key in ("startedAt", "finishedAt"))
    linked = binary.stat().st_mtime_ns
    assert start <= linked <= end and binary.resolve() == binary
    symbols = subprocess.check_output(["/usr/bin/nm", "-ap", str(binary)], text=True)
    linked_objects = {line.split("   OSO ", 1)[1] for line in symbols.splitlines() if "   OSO " in line}
    for cgu in range(16):
        path = DEPS / f"{binary.name}.durio_desktop.{revision}-cgu.{cgu:02d}.rcgu.o"
        info = metadata(path)
        assert path.resolve() == path and stat.S_ISREG(info["mode"])
        assert info["uid"] == os.getuid() and info["nlink"] == 1
        assert start <= info["ctimeNs"] <= linked and start <= info["mtimeNs"] <= linked
        assert str(path) in linked_objects, path
        with path.open("rb") as stream:
            header = stream.read(16)
        assert header[:4] == bytes.fromhex("cffaedfe")  # Mach-O 64-bit, little-endian
        assert int.from_bytes(header[4:8], "little") == 0x0100000C  # arm64
        assert int.from_bytes(header[12:16], "little") == 1  # MH_OBJECT
        selected[str(path)] = {"group": label, "link": str(binary), "sha256": sha(path), "stat": info}
    assert sum(item["stat"]["blocks"] * 512 for item in selected.values()) == expected_bytes
    return selected


def attest(paths, expected):
    result = {str(path): sha(path) for path in sorted(paths)}
    assert all(result[path] == digest for path, digest in expected.items()), "protected digest mismatch"
    return result


def main():
    rebound = load(REBOUND / "coverage-artifact.json")
    build51 = receipt(REBOUND / "coverage-build-1")
    run51 = receipt(REBOUND / "coverage-run-1")
    run64 = receipt(RAW64 / "coverage")
    report64 = load(RAW64 / "coverage-export.json")
    assert sum(result == "passed" for result in run51["tests"].values()) == 59
    assert sum(result == "passed" for result in run64["tests"].values()) == 82
    exe51, exe64 = Path(rebound["binary"]), Path(report64["binary"])
    assert exe51 == DEPS / "durio_desktop-549367a5615023d4"
    assert exe64 == DEPS / "durio_desktop-82719261da4b7c6f"
    assert run51["plan"]["argv"][0] == str(exe51)
    assert str(exe64) in (RAW64 / "coverage/stderr.txt").read_text()
    assert rebound["cargoArtifact"]["executable"] == str(exe51) and not rebound["cargoArtifact"]["fresh"]
    assert rebound["sha256"] == "b73f2e356fa72b29e9664dfe87344fe28e51a3391dcaf724cd2cfad22fbdbcf6"
    assert report64["binarySha256"] == "7169a42cc58e3631a1ed70906bdce3cf7d5974ed8bdbf159fdea59777e348c50"
    assert sha(exe51) == rebound["sha256"] and sha(exe64) == report64["binarySha256"]

    q1 = HERE.parent / "native"
    q1_build = load(q1 / "built-binding.json")
    q1_guard = load(q1 / "build-1/post-build.json")
    q2_guard = load(HERE / "guard-binding.json")
    source = load(HERE / "source-binding.json")
    runtime = load(HERE / "runtime-binding.json")
    hook = load(LATE / "normal-hook-3/binding.json")
    worker = SHARED / "debug/durio-supervisor"
    old_worker = DEPS / "durio_supervisor-95be9194dfcfffcc"
    marker = BASE / "native51-marker.json"
    assert load(marker)["enabled"] is False
    guard_plan = load(HERE / "build-guard-1/host-guard.plan.json")
    profile64 = Path(report64["merge"][-1]).parent
    profile51 = Path("/private/tmp/d51rebound.lRE2ie")
    scope = [str(p) for p in (SHARED, BASE, Path("/private/tmp/d51q1"), profile51, profile64,
                                guard_plan["tmpdir"], "/private/tmp/d64cov.Pf8XiQ", *q1_guard["paths"])]
    scope = list(dict.fromkeys(scope))

    expected = {
        str(exe51): rebound["sha256"], str(exe64): report64["binarySha256"],
        q2_guard["binary"]: q2_guard["binarySha256"],
        q1_guard["guardTestBinary"]: q1_guard["guardTestBinarySha256"],
        runtime["node"]["file"]: runtime["node"]["sha256"],
        str(old_worker): hook["artifactSha256"][str(worker)],
        str(worker): "d6de3a3e325857a77fc8cd78ddbf4bf1d6a2de88a4ccd94c6fd567269a01b082",
        str(HERE / "source-binding.json"): q2_guard["sourceBindingSha256"],
        str(HERE / "runtime-binding.json"): q2_guard["runtimeBindingSha256"],
    }
    expected.update({str(Path(q1_build["bundle"]) / name): digest
                     for name, digest in q1_build["bundleFiles"].items()})
    expected.update({str(Path(source["snapshot"]) / name): source["overlaySha256"].get(name, digest)
                     for name, digest in source["sourceSha256"].items()})
    expected.update({str(Path(source["snapshot"]) / name): digest
                     for name, digest in q2_guard["frontendAssets"].items()})
    expected.update({str(Path(q2_guard["raw"]) / name): digest for name, digest in q2_guard["rawSha256"].items()})
    for line in (REBOUND / "artifacts.sha256").read_text().splitlines():
        digest, name = line.split("  ", 1)
        expected[str(ROOT / name)] = digest
    paths = {Path(p) for p in expected} | {marker, HERE / "guard-binding.json", LATE / "normal-hook-3/binding.json"}
    for directory in (REBOUND, RAW64 / "coverage", profile64, profile51):
        paths.update(path for path in directory.rglob("*") if path.is_file())
    paths.update(path for path in RAW64.glob("*coverage*") if path.is_file())
    for path in (Path(report64["merge"][-3]), Path(report64["merge"][-1])):
        assert path in paths and path.is_file(), path

    guard_before = guard(scope)
    files = selection("51-rebound", exe51, "424dfbd528bc53b2", build51, 208617472)
    files.update(selection("64-coverage", exe64, "726e3e1ab4517f69", run64, 205725696))
    assert len(files) == 32
    protected_before = attest(paths, expected)
    outside_before = outside(files)
    parent_before = metadata(DEPS)
    assert parent_before["bytes"] == 32 * parent_before["nlink"]
    OUT.mkdir()
    before = {"guard": guard_before, "outside": outside_before, "protected": protected_before,
              "parentDeps": parent_before, "objects": files,
              "allocatedBytes": sum(item["stat"]["blocks"] * 512 for item in files.values()),
              "receipts": {"51": str(REBOUND / "coverage-build-1/receipt.json"),
                           "64": str(RAW64 / "coverage/receipt.json")}}
    before_sha = write("before.json", before)
    guard(scope)
    for name, item in load(OUT / "before.json")["objects"].items():
        assert metadata(Path(name)) == item["stat"] and sha(Path(name)) == item["sha256"], name
    assert outside(files) == outside_before and metadata(DEPS) == parent_before
    assert sha(OUT / "before.json") == before_sha
    guard(scope)

    began = time.time_ns()
    try:
        for name in files:
            Path(name).unlink()
    finally:
        ended = time.time_ns()
        parent_after = metadata(DEPS)
        outside_after = outside(files)
        protected_after = {str(path): sha(path) if path.is_file() else None for path in sorted(paths)}
        guard_after = guard(scope, require_idle=False)
        removed = [name for name in files if not Path(name).exists()]
        expected_fields = parent_before | {"nlink": parent_before["nlink"] - len(files),
                                           "bytes": parent_before["bytes"] - 32 * len(files)}
        parent_match = all(parent_after[k] == expected_fields[k] for k in expected_fields
                           if k not in {"ctimeNs", "mtimeNs"})
        time_match = all(began <= parent_after[k] <= ended for k in ("ctimeNs", "mtimeNs"))
        write("after.json", {"beforeSha256": before_sha, "guard": guard_after, "removedOnly": removed,
                             "outside": outside_after, "protected": protected_after,
                             "parentDeps": parent_after, "expectedParentNlink": expected_fields["nlink"],
                             "expectedParentBytes": expected_fields["bytes"], "unlinkStartNs": began,
                             "unlinkEndNs": ended, "expectedParentChange": parent_match and time_match})
    assert len(removed) == 32 and parent_match and time_match and guard_after["idle"]
    assert outside_after == outside_before and protected_after == protected_before
    print(json.dumps({"removed": len(removed), "outside": outside_after["count"],
                      "protected": len(protected_after), "beforeSha256": before_sha,
                      "freeBefore": guard_before["freeBytes"], "freeAfter": guard_after["freeBytes"]}))


if __name__ == "__main__":
    main()
