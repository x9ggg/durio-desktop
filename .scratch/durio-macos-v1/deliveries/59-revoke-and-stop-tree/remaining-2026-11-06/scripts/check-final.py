import difflib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[6]
BASE = Path(__file__).resolve().parents[1]
CHECKS = BASE / "checks"


def run(plan, name):
    path = BASE / "scripts" / (name + ".json")
    path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
    result = subprocess.run(["pnpm", "check:evidence", "run", str(path), str(CHECKS / name)], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (CHECKS / (name + ".runner.txt")).write_bytes(result.stdout + result.stderr)
    receipt = json.loads((CHECKS / name / "receipt.json").read_text())
    print(name, receipt["verdict"], flush=True)
    return receipt


path = ROOT / "apps/desktop/src-tauri/src/supervisor.rs"
original = path.read_bytes()
source = original.decode()
old = subprocess.check_output(["git", "show", "HEAD:apps/desktop/src-tauri/src/supervisor.rs"], cwd=ROOT, text=True)
start = source.index("fn refused(")
end = source.index("/// bash", start)
old_start = old.index("fn refused(")
old_end = old.index("/// bash", old_start)
mutated = source[:start] + old[old_start:old_end] + source[end:]
(CHECKS / "manual-missing-exit-guard.patch").write_text("".join(difflib.unified_diff(source.splitlines(True), mutated.splitlines(True), fromfile=str(path.relative_to(ROOT)), tofile=str(path.relative_to(ROOT)))))
plan = json.loads((CHECKS / "r4-baseline-probe/plan.json").read_text())
try:
    path.write_text(mutated)
    receipt = run(dict(plan, phase="mutant"), "manual-missing-exit-guard")
finally:
    path.write_bytes(original)
    os.utime(path, None)
assert receipt["verdict"] == "TEST_FAILED"
comparison = {
    "baseline": str(CHECKS / "r4-baseline-probe/receipt.json"),
    "mutant": str(CHECKS / "manual-missing-exit-guard/receipt.json"),
    "changedInputs": [str(path.relative_to(ROOT))],
    "failureContains": ["a missing command exit cannot prove the negative isolation check"],
}
comparison_path = BASE / "scripts/manual-missing-exit-guard-compare.json"
comparison_path.write_text(json.dumps(comparison, indent=2) + "\n")
subprocess.run(["pnpm", "check:evidence", "compare", str(comparison_path), str(CHECKS / "manual-missing-exit-guard.report.json")], cwd=ROOT, check=True)
plan = json.loads((BASE / "scripts/baseline.json").read_text())
plan["argv"].insert(7, "run_manager::tests::stop::bounded::settling_a_read_only_command_refreshes_its_originating_run_without_a_change_batch")
plan["expectedTests"].append("run_manager::tests::stop::bounded::settling_a_read_only_command_refreshes_its_originating_run_without_a_change_batch")
plan["timeoutMs"] = 900000
assert run(plan, "restored-final")["verdict"] == "PASS"
coverage = json.loads((BASE / "scripts/coverage-plan.json").read_text())
assert run(coverage, "coverage-harness")["verdict"] == "PASS"
