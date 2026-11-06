"""回读phase12原始证据；只写新增归档，不改产品或旧冻结材料。"""
import ast
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
PIN = "1122a57c2a84b2b304b2d9baa2090496240826bb"
CHECKS = O / "checks"
SUMMARY = O / "summary/resume-12"
SUMMARY.mkdir(parents=True, exist_ok=True)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


prior = []
for phase in range(1, 12):
    manifest = CHECKS / f"frozen-files-resume{phase}.json"
    data = json.loads(manifest.read_text())
    for item in data["files"]:
        content = (O / item["path"]).read_bytes()
        assert len(content) == item["size"] and sha(content) == item["sha256"], item["path"]
    prior.append({"phase": phase, "manifest_sha256": sha(manifest.read_bytes()), "files": len(data["files"]), "verified": True})
assert sum(item["files"] for item in prior) == 2344
dump(CHECKS / "freeze-prior-readback-resume12.json", prior)

source_paths = ["Cargo.toml", "Cargo.lock", "crates/platform/Cargo.toml"]
source_paths += sorted(str(path) for path in Path("crates/platform/src").glob("*.rs"))
sources = []
for name in source_paths:
    content = (W / name).read_bytes()
    committed = subprocess.check_output(["git", "show", f"{PIN}:{name}"], cwd=W)
    assert content == committed, name
    target = CHECKS / "readonly-source-1122" / name
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.exists():
        assert target.read_bytes() == content
    else:
        target.write_bytes(content)
    sources.append({"path": name, "size": len(content), "sha256": sha(content), "equals_product_pin": True})
dump(CHECKS / "readonly-source-1122/manifest.json", {"product_pin": PIN, "files": sources})

raw = []
for directory in sorted((CHECKS / "platform-readonly-runs").iterdir()):
    events = [json.loads(line) for line in (directory / "steps.jsonl").read_text().splitlines()]
    starts = [item for item in events if item["event"] == "start"]
    ends = [item for item in events if item["event"] == "end"]
    assert len(starts) == len(ends)
    for start, end in zip(starts, ends):
        assert start["step"] == end["step"]
        for stream in ["stdout", "stderr"]:
            assert sha((directory / f"{end['step']}.{stream}").read_bytes()) == end[f"{stream}_sha256"]
    terms = [item for item in events if item["event"] == "TERM"]
    assert all(item["identity"]["pid"] > 0 for item in terms)
    assert not any(item["event"] == "BLOCKED" for item in events)
    item = {"raw": str(directory.relative_to(O)), "steps": ends, "terms": terms, "verified": True}
    if (directory / "meta.json").exists():
        meta = json.loads((directory / "meta.json").read_text())
        assert meta["source_before_sha256"] == sha((W / "crates/platform/src/macos.rs").read_bytes())
        assert meta["fixture_sha256"] == sha((directory / "fixture.rs").read_bytes())
        assert meta["core_limit"][0] == 0 and not terms
        assert not any(end["timed_out"] for end in ends)
        assert meta["platform_rlib_sha256"] == "9f645518b7e0a25715deccb142874bfcb1df21ba0da568655426c2ea02779075"
        assert meta["platform_fresh"] is False
        item["meta"] = meta
    else:
        assert [start["step"] for start in starts] == ["floor-completion", "owned-timeout"]
        assert len(terms) == 1 and ends[1]["rc"] == -15 and ends[1]["timed_out"]
        item["scope"] = "owned Python supervisor smoke only; no product/native test"
    raw.append(item)
assert len(raw) == 6 and sum(len(item["terms"]) for item in raw) == 1
dump(CHECKS / "freeze-raw-readonly-resume12.json", raw)

receipts = []
for name in ["readonly-probe-baseline-0", "readonly-probe-baseline-1", "readonly-probe-diagnosis-0", "readonly-probe-diagnosis-1", "readonly-probe-child-baseline-0"]:
    directory = CHECKS / name
    receipt = json.loads((directory / "receipt.json").read_text())
    assert receipt["inputs"] == receipt["inputsAfter"] and receipt["snapshotError"] is None
    assert not receipt["process"]["timedOut"] and receipt["process"]["signal"] is None
    for filename, expected in receipt["artifacts"].items():
        assert sha((directory / filename).read_bytes()) == expected
    metadata = next(json.loads(line)["readonly_probe"] for line in (directory / "stdout.txt").read_text().splitlines() if line.startswith('{"readonly_probe":'))
    raw_directory = Path(metadata["raw"])
    for filename, source in [("fixture.rs", "fixtures/platform_readonly.rs"), ("runner.py", "scripts/platform-readonly-probe.py")]:
        assert sha((raw_directory / filename).read_bytes()) == receipt["inputs"][str((O / source).relative_to(W))]
    expected = "PASS" if "child-baseline" in name else "TEST_FAILED"
    assert receipt["verdict"] == expected
    receipts.append({"name": name, "verdict": receipt["verdict"], "process": receipt["process"], "tests": receipt["tests"],
                     "phase": receipt["plan"]["phase"], "startedAt": receipt["startedAt"], "finishedAt": receipt["finishedAt"],
                     "raw": str(raw_directory.relative_to(O)), "artifacts_verified": True, "inputs_unchanged": True})
dump(CHECKS / "freeze-receipts-readonly-resume12.json", receipts)

stdout = (CHECKS / "readonly-probe-diagnosis-1/stdout.txt").read_text()
prefix = ast.literal_eval(next(line.split("proc_all_prefix=", 1)[1] for line in stdout.splitlines() if "proc_all_prefix=" in line))
assert len(prefix) == 1118 and prefix.index(0) == 1110 and -7 not in prefix
dump(SUMMARY / "readonly-final.json", {
    "product_candidate": PIN, "execution_head": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
    "mutants_started": 0, "blocked_enumeration_sites": 9,
    "outcome": "unmutated own-session API RED; separate finite child session PASS; no product implementation changed",
    "receipts": receipts, "raw_run_count": len(raw), "native_signals_sent": 0, "smoke_python_TERM": 1,
    "proc_all": {"entries": len(prefix), "filled_bytes": len(prefix) * 4, "zero_positions": [i for i, pid in enumerate(prefix) if pid == 0], "unwritten_sentinel_in_prefix": False},
    "source_manifest": "checks/readonly-source-1122/manifest.json", "prior_files_verified": 2344,
    "future_binding": "own-session scope cannot start mutants until its baseline passes on a separately pinned repair candidate; child PASS does not replace own-session RED",
})
shutil.copyfile("/private/tmp/durio-p1-sweep-freeze-resume11-commit.txt", CHECKS / "commit-freeze-resume11.txt")
print(json.dumps({"phase12_raw_runs": len(raw), "receipts": len(receipts), "prior_files": 2344, "proc_all_entries": len(prefix), "native_signals": 0, "smoke_python_TERM": 1, "verified": True}))
