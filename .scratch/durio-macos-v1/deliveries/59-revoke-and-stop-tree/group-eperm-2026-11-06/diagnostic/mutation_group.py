"""Only new guard sites plus the deadline clamp; all tests use fake process facts."""

import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[6]
DELIVERY = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/platform/src/group.rs"
CACHE = ROOT / "target/mutator-59-group-eperm"
os.environ["DURIO59_MUTATOR_TARGET"] = str(CACHE)


def checked(plan, name):
    path = DELIVERY / ("plans/" + name + ".json")
    with path.open("x") as stream:
        json.dump(plan, stream, ensure_ascii=False, indent=2)
        stream.write("\n")
    result = subprocess.run(
        ["node", "scripts/agent-checks/evidence.mjs", "run", str(path),
         str(DELIVERY / ("checks/" + name))],
        cwd=ROOT, capture_output=True, text=True,
    )
    (DELIVERY / ("checks/" + name + ".runner.txt")).write_text(
        result.stdout + result.stderr)
    receipt = json.loads((DELIVERY / ("checks/" + name + "/receipt.json")).read_text())
    print(name + ": " + receipt["verdict"], flush=True)
    return result, receipt


def main():
    assert not CACHE.exists(), "keep an existing cache and use a new run identity"
    assert not (ROOT / "target/mutator-backup").exists(), "do not let a legacy backup overwrite current work"
    CACHE.mkdir()
    clone = subprocess.run(
        ["/bin/cp", "-cR", str(ROOT / "target/debug"), str(CACHE / "debug")],
        capture_output=True, text=True,
    )
    (DELIVERY / "diagnostic/mutation-cache-clone.json").write_text(json.dumps({
        "recordedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "argv": ["/bin/cp", "-cR", str(ROOT / "target/debug"), str(CACHE / "debug")],
        "exitCode": clone.returncode, "stdout": clone.stdout, "stderr": clone.stderr,
        "target": str(CACHE),
    }, ensure_ascii=False, indent=2) + "\n")
    if clone.returncode:
        return clone.returncode
    baseline = json.loads((DELIVERY / "plans/green-bounded-observation.json").read_text())
    baseline["argv"] = [
        "bash", str((DELIVERY / "diagnostic/safe-group-tests.sh").relative_to(ROOT))]
    baseline["inputs"].append(str(
        (DELIVERY / "diagnostic/safe-group-tests.sh").relative_to(ROOT)))
    baseline["environment"] = (
        "macOS arm64; only six deterministic fake-process tests; "
        "CARGO_INCREMENTAL=0; absolute task-local cache " + str(CACHE))
    _, receipt = checked(baseline, "clamp-baseline-1")
    if receipt["verdict"] != "PASS":
        return 1
    original = SOURCE.read_bytes()
    old = (
        "async fn wait_to_poll(deadline: tokio::time::Instant) {\n"
        "    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());\n"
        "    tokio::time::sleep(KILL_POLL.min(remaining)).await;\n"
        "}"
    ).encode()
    replacement = (
        "async fn wait_to_poll(_deadline: tokio::time::Instant) {\n"
        "    tokio::time::sleep(KILL_POLL).await;\n"
        "}"
    ).encode()
    assert original.count(old) == 1
    mutated = original.replace(old, replacement)
    (DELIVERY / "diagnostic/manual-clamp-mutant.patch").write_text(
        "".join(difflib.unified_diff(
            original.decode().splitlines(True), mutated.decode().splitlines(True),
            fromfile="fixed-group.rs", tofile="deadline-clamp-deleted-group.rs")))
    mutant = dict(baseline, phase="mutant")
    try:
        SOURCE.write_bytes(mutated)
        _, mutant_receipt = checked(mutant, "clamp-mutant-1")
    finally:
        SOURCE.write_bytes(original)
        os.utime(SOURCE, None)
    restored = SOURCE.read_bytes() == original
    (DELIVERY / "diagnostic/manual-clamp-restoration.json").write_text(json.dumps({
        "restoredExactly": restored,
        "sourceSha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
    }, indent=2) + "\n")
    if not restored:
        return 1
    _, restored_receipt = checked(baseline, "clamp-restored-1")
    if restored_receipt["verdict"] != "PASS":
        return 1
    comparison = {
        "baseline": str(DELIVERY / "checks/clamp-baseline-1/receipt.json"),
        "mutant": str(DELIVERY / "checks/clamp-mutant-1/receipt.json"),
        "changedInputs": ["crates/platform/src/group.rs"],
        "failureContains": ["a denied observation must stop at the original kill deadline"],
    }
    comparison_path = DELIVERY / "diagnostic/manual-clamp-comparison.json"
    with comparison_path.open("x") as stream:
        json.dump(comparison, stream, indent=2)
        stream.write("\n")
    compare = subprocess.run(
        ["node", "scripts/agent-checks/evidence.mjs", "compare",
         str(comparison_path), str(DELIVERY / "checks/manual-clamp-report.json")],
        cwd=ROOT, capture_output=True, text=True,
    )
    (DELIVERY / "checks/manual-clamp-compare.txt").write_text(
        compare.stdout + compare.stderr)
    if compare.returncode or mutant_receipt["verdict"] != "TEST_FAILED":
        return 1
    tool = json.loads((DELIVERY / "plans/mutator-new-guard.json").read_text())
    tool["environment"] += "; task cache " + str(CACHE)
    process, receipt = checked(tool, "mutator-new-guard-1")
    return process.returncode if receipt["verdict"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
