"""Reclaim exactly the root-authorized Q2 and old 64 owner-mutant link objects."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import runpy
import stat
import subprocess
import time

from prepare import BASE, DATA, HERE, ROOT, SHARED, SNAP, sha

OUT = HERE / "reclaim-q2-and-owner-link-objects-2"
DEPS = SHARED / "debug/deps"
PREVIOUS = runpy.run_path(str(HERE / "reclaim-coverage-link-objects.py"))
attest, guard, load, metadata, outside = (PREVIOUS[name] for name in ("attest", "guard", "load", "metadata", "outside"))
RAW64 = PREVIOUS["RAW64"]
MUTANT = RAW64 / "mutator-owner-runs/run.DfZrpF"
BUILD = HERE / "build-bundle-2"


def save(name, report):
    path = OUT / name
    with path.open("x") as stream:
        json.dump(report, stream, indent=2, sort_keys=True, ensure_ascii=False)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())
    assert load(path) == report, path
    return sha(path)


def linked_objects(label, executable, pattern, start_ns, linked_ns, allocated):
    assert executable.resolve(strict=True) == executable
    assert executable.stat().st_mtime_ns == linked_ns
    symbols = subprocess.check_output(["/usr/bin/nm", "-ap", str(executable)], text=True)
    oso = {line.split("   OSO ", 1)[1] for line in symbols.splitlines() if "   OSO " in line}
    selected = {}
    for index in range(16):
        path = DEPS / f"{pattern}.{index:02d}.rcgu.o"
        info = metadata(path)
        assert path.resolve(strict=True) == path and stat.S_ISREG(info["mode"])
        assert info["uid"] == os.getuid() and info["nlink"] == 1
        assert start_ns <= info["mtimeNs"] <= linked_ns and start_ns <= info["ctimeNs"] <= linked_ns
        assert str(path) in oso, path
        with path.open("rb") as stream:
            header = stream.read(16)
        assert header[:4] == bytes.fromhex("cffaedfe")
        assert int.from_bytes(header[4:8], "little") == 0x0100000C  # arm64
        assert int.from_bytes(header[12:16], "little") == 1  # MH_OBJECT
        selected[str(path)] = {"group": label, "executable": str(executable), "sha256": sha(path), "stat": info}
    assert sum(row["stat"]["blocks"] * 512 for row in selected.values()) == allocated
    return selected


def compile_directory(path, expected):
    # Only the first compile unit is needed. Closing stdout ends the debug dump.
    with subprocess.Popen(["/usr/bin/dwarfdump", "--debug-info", path], stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, text=True) as process:
        line = next((line for line in itertools.islice(process.stdout, 24) if "DW_AT_comp_dir" in line), "")
        process.stdout.close()
        process.wait(timeout=5)
    assert f'("{expected}")' in line, line
    return line.strip()


def package_shas(runtime):
    result = {}
    for package in runtime["packages"].values():
        root = Path(package["location"])
        assert root.resolve(strict=True) == root and root.is_relative_to(SNAP)
        digest, count = hashlib.sha256(), 0
        for path in sorted(root.rglob("*")):
            if not path.is_file():
                continue
            assert path.resolve(strict=True).is_relative_to(root)
            item = sha(path)
            digest.update(str(path.relative_to(root)).encode() + b"\0" + item.encode() + b"\n")
            result[str(path)] = item
            count += 1
        assert digest.hexdigest() == package["treeSha256"] and count == package["fileCount"]
    return result


def main():
    plan = load(BUILD / "bundle.plan.json")
    build = load(BUILD / "bundle.result.json")
    bound = load(HERE / "built-binding.json")
    release = load(HERE / "release-after-gui.json")
    marker = BASE / "native51-marker.json"
    assert load(marker)["enabled"] is False and "modelTlsPort" not in load(marker)
    assert release["builtBindingSha256"] == sha(HERE / "built-binding.json")
    assert not release["targetHandles"] and not release["ownedProcessesRemaining"]
    assert Path(plan["cwd"]) == SNAP / "apps/desktop" and plan["target"] == str(SHARED)
    assert build["exit"] == 0 and build["stderrSha256"] == sha(BUILD / "bundle.stderr.txt")
    q2 = SHARED / "debug/durio-desktop-native51q2"
    bundle = Path(bound["bundle"])
    assert bundle == BASE / "Durio51ReviewQ2.app"
    assert f"Built application at: {q2}" in (BUILD / "bundle.stderr.txt").read_text()
    assert sha(q2) == bound["appSha256"] == "4a334ba21b5d8040a5703f28c199298be4db4c932ce5a592e8c66a34c9ba9075"

    exe64 = DEPS / "durio_desktop-3dc79e5bfb07947a"
    worker64 = (MUTANT / "workspace.txt").read_text().strip()
    want64 = str(ROOT.parent.parent / "durio-p1-review-fix64/Durio-desktop/target/mutation-workers"
                 / "run-3058c7d7-8599-4fa4-83fa-1c65074d332c/worker-0")
    assert worker64 == want64
    raw64 = (MUTANT / "outputs.txt").read_text()
    assert (MUTANT / "exit.txt").read_text().strip() == "101"
    assert f"({worker64}/apps/desktop/src-tauri)" in raw64 and f"Running unittests src/main.rs ({exe64})" in raw64
    assert "test result: FAILED. 0 passed; 1 failed" in raw64
    binaries64 = dict(line.split("  ", 1)[::-1] for line in (MUTANT / "binaries.sha256").read_text().splitlines())
    assert sha(exe64) == binaries64[str(exe64)] == "e1890fc6603b8b04d46ecab7dce5a41edb9241b3241b4f2de8670b87a0bbcc60"
    raw64_end = (MUTANT / "outputs.txt").stat().st_mtime_ns
    linked64 = 1794042943414292050
    assert linked64 <= raw64_end

    prior = load(HERE / "reclaim-coverage-link-objects/after.json")
    scopes = list(dict.fromkeys(release["resourceScope"] + prior["guard"]["scope"]
                               + [worker64, "/private/tmp/dr64mut.NaGM7g"]))
    guard_before = guard(scopes)
    q2_linked = q2.stat().st_mtime_ns
    assert (BUILD / "bundle.plan.json").stat().st_mtime_ns <= q2_linked <= (BUILD / "bundle.result.json").stat().st_mtime_ns
    q2_objects = linked_objects("q2-bundle-2", q2,
                                "durio_desktop_native51q2-5fe4411c71a4a153.durio_desktop_native51q2.ebb0e7dd9ed6a58d-cgu",
                                (BUILD / "bundle.plan.json").stat().st_mtime_ns, q2_linked, 148848640)
    mut_objects = linked_objects("64-owner-mutant", exe64,
                                 "durio_desktop-3dc79e5bfb07947a.durio_desktop.38198b5a987008da-cgu",
                                 1794042932000000000, linked64, 198664192)
    dwarf = {"q2": compile_directory(next(iter(q2_objects)), SNAP),
             "64": compile_directory(next(iter(mut_objects)), worker64)}
    files = q2_objects | mut_objects
    assert len(files) == 32

    expected = prior["protected"].copy()
    # Build and native runs updated the fixture marker since the earlier maintenance.
    expected[str(marker)] = sha(marker)
    expected.update({str(bundle / name): digest for name, digest in bound["bundleFiles"].items()})
    expected.update({str(q2): bound["appSha256"], str(exe64): binaries64[str(exe64)],
                     bound["supervisorSource"]["path"]: bound["supervisorSha256"]})
    for round_name, evidence in release["rounds"].items():
        expected.update({str(HERE / f"observed-{round_name}" / name): digest for name, digest in evidence["raw"].items()})
    expected.update({str(HERE / "synthetic-model-2" / name): digest for name, digest in release["syntheticFinalRaw"].items()})
    expected.update(package_shas(load(HERE / "runtime-binding.json")))
    committed = subprocess.check_output(["git", "ls-files", "-z", "--", str(HERE.relative_to(ROOT))], cwd=ROOT)
    archive = {ROOT / os.fsdecode(name) for name in committed.split(b"\0") if name}
    paths = {Path(p) for p in expected} | archive | set(MUTANT.iterdir())
    paths.update(path for path in (DATA / "core.db", DATA / "core.db-wal", DATA / "core.db-shm",
                                   DATA / "exit.marker", BASE / "workspace/draft.txt",
                                   BASE / "workspace/durio-marker.txt") if path.is_file())
    protected_before = attest(paths, expected)
    outside_before, parent_before = outside(files), metadata(DEPS)
    assert parent_before["bytes"] == 32 * parent_before["nlink"]
    OUT.mkdir()
    before_sha = save("before.json", {"guard": guard_before, "outside": outside_before, "parentDeps": parent_before,
                                      "protected": protected_before, "objects": files, "dwarfCompileDirs": dwarf,
                                      "allocatedBytes": 347512832, "q2LinkedNs": q2_linked, "mutantLinkedNs": linked64,
                                      "bundleResult": str(BUILD / "bundle.result.json"), "mutantOutput": str(MUTANT / "outputs.txt")})
    guard(scopes)
    for path, row in load(OUT / "before.json")["objects"].items():
        assert metadata(Path(path)) == row["stat"] and sha(Path(path)) == row["sha256"], path
    assert outside(files) == outside_before and metadata(DEPS) == parent_before
    assert sha(OUT / "before.json") == before_sha
    guard(scopes)

    began = time.time_ns()
    try:
        for path in files:
            Path(path).unlink()
    finally:
        ended = time.time_ns()
        parent_after, outside_after = metadata(DEPS), outside(files)
        protected_after = {str(path): sha(path) if path.is_file() else None for path in sorted(paths)}
        guard_after = guard(scopes, require_idle=False)
        removed = [path for path in files if not Path(path).exists()]
        want_parent = parent_before | {"nlink": parent_before["nlink"] - 32, "bytes": parent_before["bytes"] - 1024}
        parent_ok = all(parent_after[key] == want_parent[key] for key in want_parent if key not in {"mtimeNs", "ctimeNs"})
        parent_ok = parent_ok and all(began <= parent_after[key] <= ended for key in ("mtimeNs", "ctimeNs"))
        save("after.json", {"beforeSha256": before_sha, "outside": outside_after, "parentDeps": parent_after,
                            "protected": protected_after, "guard": guard_after, "removedOnly": removed,
                            "unlinkStartNs": began, "unlinkEndNs": ended, "expectedParentChange": parent_ok,
                            "expectedParentNlink": want_parent["nlink"], "expectedParentBytes": want_parent["bytes"]})
    assert len(removed) == 32 and parent_ok and guard_after["idle"]
    assert outside_after == outside_before and protected_after == protected_before
    print(json.dumps({"removed": len(removed), "outside": outside_after["count"], "protected": len(protected_after),
                      "beforeSha256": before_sha, "freeBefore": guard_before["freeBytes"],
                      "freeAfter": guard_after["freeBytes"]}))


if __name__ == "__main__":
    main()
