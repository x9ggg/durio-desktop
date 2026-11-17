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

WORK = Path("/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging")
ART = Path("/Users/nineofour/Durio-artifacts/p2-git-86/93")
root = Path.cwd()
source = sys.argv[1]
candidate = (root / source).read_bytes()
original = (WORK / source).read_bytes()
kind = "ts" if source.endswith((".ts", ".tsx")) else ("supervisor" if source.startswith("crates/supervisor/") else "rust")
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
prior_harnesses = []
if kind != "ts":
    if shutil.disk_usage(root).free < 4 * 1024 ** 3:
        raise RuntimeError("DISK_BELOW_4_GIB: stop building and report to the coordinator")
    debug = root / "target/debug"
    if not baseline and not debug.exists():
        debug.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["cp", "-cR", str(WORK / "target/debug"), str(debug)], check=True)
    # A real recompile gives the baseline the same work as a changed candidate.
    (root / "apps/desktop/src-tauri/src/main.rs").touch()
    if kind == "supervisor":
        for harness in (debug / "deps").glob("supervisor-*"):
            if harness.is_file() and not harness.suffix:
                data = harness.read_bytes()
                prior_harnesses.append({"path": str(harness),
                    "sha256": hashlib.sha256(data).hexdigest(),
                    "originalProgramPathOccurrences": data.count(str(WORK / "target/debug/durio-supervisor").encode()),
                    "ownProgramPathOccurrences": data.count(str(root / "target/debug/durio-supervisor").encode())})
        # This test's env!(CARGO_BIN_EXE_...) is compiled into its consumer.
        # Reusing a cloned test executable would still launch the original tree.
        (root / "crates/supervisor/tests/supervisor.rs").touch()

plan["phase"] = "green" if baseline else "mutant"
out = ART / f"mutation-{kind}-runs" / f"{time.time_ns()}-{os.getpid()}"
out.parent.mkdir(parents=True, exist_ok=True)
plan_path = out.parent / (out.name + "-plan.json")
plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
(out.parent / (out.name + "-candidate.txt")).write_bytes(candidate)
pointer = ART / f"mutation-{kind}-baseline.json"
result = subprocess.run(
    ["pnpm", "check:evidence", "run", str(plan_path), str(out)],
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
if kind == "supervisor":
    stderr = (out / "stderr.txt").read_text()
    match = re.search(r"Running tests/supervisor\.rs \(([^)]+)\)", stderr)
    if not match:
        raise RuntimeError("supervisor consumer executable was not observed")
    harness = (root / match.group(1)).resolve()
    harness.relative_to(root / "target/debug/deps")
    data = harness.read_bytes()
    bound = data.count(str(root / "target/debug/durio-supervisor").encode())
    audit = {"priorHarnesses": prior_harnesses, "testedHarness": str(harness),
             "harnessSha256": hashlib.sha256(data).hexdigest(), "ownProgramPathOccurrences": bound,
             "program": str(root / "target/debug/durio-supervisor"),
             "programSha256": hashlib.sha256((root / "target/debug/durio-supervisor").read_bytes()).hexdigest()}
    (out / "supervisor-binary-binding.json").write_text(json.dumps(audit, indent=2) + "\n")
    if not bound:
        raise RuntimeError("supervisor test consumer is not bound to its private candidate binary")
if baseline and receipt["verdict"] == "PASS":
    pointer.write_text(json.dumps({"receipt": str(out / "receipt.json")}) + "\n")
elif not baseline and receipt["verdict"] == "TEST_FAILED":
    code = """import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const { failureDiagnostics } = await import(pathToFileURL(process.cwd() + '/scripts/agent-checks/evidence.mjs'));
process.stdout.write(JSON.stringify(failureDiagnostics(readFileSync(process.argv[1], 'utf8'), process.argv[2])));"""
    diagnostics = json.loads(subprocess.check_output(
        ["node", "--input-type=module", "-e", code, str(out / "stdout.txt"), plan["parser"]], cwd=root))
    message = next((line.strip() for name, diagnosis in diagnostics.items()
                    if receipt["tests"].get(name) == "failed" and isinstance(diagnosis, str)
                    for line in diagnosis.splitlines() if line.strip()), None)
    if message:
        comparison = {
            "baseline": json.loads(pointer.read_text())["receipt"],
            "mutant": str(out / "receipt.json"),
            "changedInputs": [source],
            "failureContains": [message],
        }
        config = out / "comparison.json"
        config.write_text(json.dumps(comparison, ensure_ascii=False, indent=2) + "\n")
        subprocess.run(["pnpm", "check:evidence", "compare", str(config), str(out / "comparison-result.json")], cwd=root, check=False)
sys.exit(0 if receipt["verdict"] == "PASS" else 1)
