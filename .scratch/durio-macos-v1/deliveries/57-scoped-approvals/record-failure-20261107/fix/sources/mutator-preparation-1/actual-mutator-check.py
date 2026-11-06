"""Audited finite test command for the installed mutator's one generated Run-key site.

The mutator owns its worker overlay. Reuse its safe input-copy helper so the
project evidence snapshot reads real files and the test compiles that worker.
No toolchain installation, native app, process enumeration or extra cleanup.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

from mutator.workers import _copy_importer

OUT = Path(__file__).resolve().parent
OWNER = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
ROOT = Path.cwd().resolve()
SCOPE = OUT / "actual-mutator-cli-1"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def source_inputs():
    data = json.loads((OUT / "mutator-inputs.json").read_text())
    if ROOT != OWNER:
        ROOT.relative_to(OWNER / "target/mutation-workers")
        assert ROOT.name.startswith("worker-") and ROOT.parent.name.startswith("run-")
        for relative in [*data["inputs"], str((OUT / "mutator-inputs.json").relative_to(OWNER))]:
            _copy_importer(ROOT, OWNER, relative)
    changed = [relative for relative, expected in data["inputs"].items() if sha(ROOT / relative) != expected]
    source = Path("apps/desktop/src-tauri/src/run_manager.rs")
    if ROOT == OWNER:
        assert not changed, changed
    else:
        assert changed == [str(source)], changed
        original = (OWNER / source).read_bytes()
        before = b"self.record_gap(&key.0, &detail);"
        assert original.count(before) == 1
        assert (ROOT / source).read_bytes() == original.replace(before, b"self.record_gap(&key.1, &detail);", 1)
    return data

def exact_run(scope, phase, destination):
    plan = json.loads((OUT / "plans" / (scope + ".green.json")).read_text())
    # Relative argv is identical for owner baseline, materialized mutant, and restoration.
    plan["argv"][1] = str((OUT / "command.py").relative_to(OWNER))
    plan["phase"] = phase
    for relative in [str(Path(__file__).resolve().relative_to(OWNER)), str((OUT / "mutator-inputs.json").relative_to(OWNER))]:
        if relative not in plan["inputs"]: plan["inputs"].append(relative)
    plan["environment"] = "fixed fix57 finite approval measurement, current own-source/runtime binding; installed actual mutator generated only Run-key0->1; owner baseline or materialized private worker, exact source hashes and actual compiler-artifact recorded; fixed Node/Pi and private TMPDIR; no installs/native/default dev data/real Keychain or Provider; normal owned shutdown and positive registered identities observed read-only; zero command dispatch; any timeout/outer signal/missing proof INVALID"
    assert not destination.exists()
    destination.parent.mkdir(parents=True, exist_ok=True)
    spec = destination.parent / (destination.name + ".plan.json")
    spec.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
    command = [str(OWNER / "apps/desktop/sidecars/node/bin/node"), str(OWNER / "scripts/agent-checks/evidence.mjs"), "run", str(spec), str(destination)]
    subprocess.run(command, cwd=ROOT, check=False)
    receipt = json.loads((destination / "receipt.json").read_text())
    artifacts = []
    for line in (destination / "stdout.txt").read_text().splitlines():
        if not line.startswith("{"): continue
        try: item = json.loads(line)
        except json.JSONDecodeError: continue
        if item.get("reason") == "compiler-artifact" and item.get("executable") and "durio-desktop" in item["package_id"]:
            item["actualBinarySha256"] = sha(Path(item["executable"]))
            artifacts.append(item)
    (destination / "compiler-artifact.json").write_text(json.dumps(artifacts, indent=2) + "\n")
    expected = receipt["verdict"]
    if expected not in {"PASS", "TEST_FAILED"}: return 125
    if phase != "mutant" and expected != "PASS": return 125
    diagnostic = "stale approval recording failure belongs to its actual Run" if scope == "stale" else "approval expiry recording failure belongs to its actual Run"
    audit = subprocess.run([sys.executable, str(OUT / "review.py"), str(destination), expected, diagnostic], cwd=ROOT)
    if audit.returncode: return 125
    return 1 if expected == "TEST_FAILED" else 0

def prepare_worker():
    if ROOT == OWNER: return
    # CARGO_MANIFEST_DIR belongs to this worker; invalidate only the desktop local package.
    for name, args in [("dry-run", ["cargo", "clean", "-p", "durio-desktop", "--dry-run"]), ("clean", ["cargo", "clean", "-p", "durio-desktop"])]:
        result = subprocess.run(args, cwd=ROOT, capture_output=True)
        (SCOPE / (ROOT.name + "-cache-" + name + ".stdout.txt")).write_bytes(result.stdout)
        (SCOPE / (ROOT.name + "-cache-" + name + ".stderr.txt")).write_bytes(result.stderr)
        assert result.returncode == 0

def main():
    # The generic mutator injects PYTHONPATH only for worker discovery; our Rust/fake environment stays identical.
    os.environ.pop("PYTHONPATH", None)
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    data = source_inputs()
    SCOPE.mkdir(exist_ok=True)
    prepare_worker()
    restoration = len(sys.argv) == 2 and sys.argv[1] == "restore"
    phase = "mutant" if ROOT != OWNER else "green"
    stage = "restore" if restoration else ("mutant" if phase == "mutant" else "baseline")
    (SCOPE / (stage + "-source.json")).write_text(json.dumps({"actualRoot": str(ROOT), "owner": str(OWNER), "sourceInputs": {name: sha(ROOT / name) for name in data["inputs"]}}, indent=2) + "\n")
    results = [exact_run(scope, phase, SCOPE / stage / scope) for scope in ["stale", "expiry"]]
    if 125 in results: return 125
    return 1 if any(results) else 0

if __name__ == "__main__":
    raise SystemExit(main())
