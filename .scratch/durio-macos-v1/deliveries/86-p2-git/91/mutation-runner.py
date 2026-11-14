"""Run mutator candidates in its private overlay, with real files for evidence.

No candidate bytes are installed in the ticket worktree. Source symlinks inside
the private worker are materialized before snapshotting. Rust workers clone this
tree's debug artifacts, never share a target, and force a fresh host compilation.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

WORK = Path("/Users/nineofour/Durio-desktop/.claude/worktrees/91-batch-capture-head-and-restore-precheck")
ART = Path("/Users/nineofour/Durio-artifacts/p2-git-86/91")
root = Path.cwd()
node = WORK / "apps/desktop/sidecars/node/bin/node"
source = sys.argv[1]
candidate = (root / source).read_bytes()
original = (WORK / source).read_bytes()
kind = "ts" if source.endswith(".ts") else "rust"
plan = json.loads((ART / f"mutation-{kind}-plan.json").read_text())
baseline = root == WORK
if not baseline and not root.is_relative_to(WORK / "target/mutation-workers"):
    raise RuntimeError(f"refusing an unmanaged candidate directory: {root}")


def materialize(path, recursive=True):
    if path.is_symlink():
        linked = path.resolve()
        temporary = path.with_name(path.name + f".materialized-{os.getpid()}")
        if linked.is_dir():
            subprocess.run(["cp", "-cR", str(linked), str(temporary)], check=True)
        else:
            shutil.copy2(linked, temporary)
        path.unlink()
        temporary.rename(path)
    if recursive and path.is_dir():
        for child in path.iterdir():
            materialize(child)


if not baseline:
    for relative in plan["inputs"]:
        path = root / relative
        for ancestor in reversed(path.parents):
            if ancestor == root or root not in ancestor.parents:
                continue
            if ancestor.is_symlink():
                materialize(ancestor, recursive=False)
        materialize(path)
    (root / source).write_bytes(candidate)
if kind == "rust":
    if shutil.disk_usage(root).free < 4 * 1024 ** 3:
        raise RuntimeError("DISK_BELOW_4_GIB: stop building and report to the coordinator")
    debug = root / "target/debug"
    if not baseline and not debug.exists():
        debug.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["cp", "-cR", str(WORK / "target/debug"), str(debug)], check=True)
    # A real recompile gives the baseline the same work as a changed candidate.
    (root / "apps/desktop/src-tauri/src/main.rs").touch()

plan["phase"] = "green" if baseline else "mutant"
out = ART / f"mutation-{kind}-runs" / f"{time.time_ns()}-{os.getpid()}"
out.parent.mkdir(parents=True, exist_ok=True)
plan_path = out.parent / (out.name + "-plan.json")
plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
(out.parent / (out.name + "-candidate.txt")).write_bytes(candidate)
pointer = ART / f"mutation-{kind}-baseline.json"
result = subprocess.run(
    [str(node), str((root / "scripts/agent-checks/evidence.mjs").resolve()), "run", str(plan_path), str(out)],
    cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
)
if not (out / "receipt.json").exists():
    failure = result.stdout + result.stderr
    (out.parent / (out.name + "-wrapper-failure.txt")).write_bytes(failure)
    print(failure.decode(), file=sys.stderr)
    raise RuntimeError("evidence runner did not produce a receipt; this is not a killed mutant")
(out / "wrapper.json").write_text(json.dumps({
    "candidateRoot": str(root), "source": source,
    "candidateSha256": hashlib.sha256(candidate).hexdigest(),
    "originalSha256": hashlib.sha256(original).hexdigest(),
    "wrapperExit": result.returncode,
}, indent=2) + "\n")
shutil.copy2(__file__, out / "runner.py")
receipt = json.loads((out / "receipt.json").read_text())
stdout = (out / "stdout.txt").read_text()
print(stdout)
print((out / "stderr.txt").read_text(), file=sys.stderr)
if baseline and receipt["verdict"] == "PASS":
    pointer.write_text(json.dumps({"receipt": str(out / "receipt.json")}) + "\n")
elif not baseline and receipt["verdict"] == "TEST_FAILED":
    if kind == "ts":
        match = re.search(r"\n  error: \|-\n    ([^\n]+)", stdout)
        if not match:
            match = re.search(r"\n  error: (?!\|-)([^\n]+)", stdout)
    else:
        match = re.search(r"panicked at [^\n]+\n([^\n]+)", stdout)
    if match and "cancelledByParent" not in stdout:
        comparison = {
            "baseline": json.loads(pointer.read_text())["receipt"],
            "mutant": str(out / "receipt.json"),
            "changedInputs": [source],
            "failureContains": [match.group(1)],
        }
        config = out / "comparison.json"
        config.write_text(json.dumps(comparison, ensure_ascii=False, indent=2) + "\n")
        subprocess.run([str(node), str((root / "scripts/agent-checks/evidence.mjs").resolve()), "compare", str(config), str(out / "comparison-result.json")], cwd=root, check=False)
sys.exit(0 if receipt["verdict"] == "PASS" else 1)
