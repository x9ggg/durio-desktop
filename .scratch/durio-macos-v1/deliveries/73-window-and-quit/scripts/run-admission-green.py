#!/usr/bin/env python3
"""Run only the approved frozen twelve-test candidate, sequentially; preserve failures."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
BASE = Path(__file__).resolve().parents[1]
PACKET = BASE / "host-admission-candidate-1"
BINDING = json.loads((PACKET / "binding.json").read_text())
NODE = ROOT / "apps/desktop/sidecars/node/bin/node"
OUT = Path(sys.argv[1]).resolve()
assert OUT.is_relative_to(BASE / "checks") and not OUT.exists()
OUT.mkdir()
ENV = {**os.environ, "PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN": "error"}
results = []


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inputs_current():
    return [name for name, entry in BINDING["files"].items() if digest(ROOT / name) != entry["sha256"]]


def before_build():
    volume = os.statvfs(ROOT)
    available = volume.f_bavail * volume.f_frsize
    assert available >= 4 * 2**30, ("available bytes below root finite-scope threshold", available)
    assert not inputs_current(), "frozen source changed"
    assert digest(NODE) == BINDING["fixedNode"]["sha256"]
    return available


def evidence(plan_path, destination):
    before_build()
    process = subprocess.run([str(NODE), "scripts/agent-checks/evidence.mjs", "run", str(plan_path), str(destination)], cwd=ROOT, env=ENV)
    receipt = json.loads((destination / "receipt.json").read_text())
    for name, expected in receipt["artifacts"].items():
        assert digest(destination / name) == expected
    result = {"plan": str(plan_path.relative_to(ROOT)), "output": str(destination.relative_to(ROOT)), "verdict": receipt["verdict"], "process": receipt["process"], "inputsStable": receipt["inputs"] == receipt["inputsAfter"], "artifacts": receipt["artifacts"]}
    results.append(result)
    (OUT / "results.json").write_text(json.dumps({"at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "runs": results}, indent=2) + "\n")
    assert result["inputsStable"] and process.returncode == 0 and receipt["verdict"] == "PASS", result
    return destination


before_build()
# Caller must already hold root's unique Rust lease and have recorded no active executor/target handles.
listing = evidence(ROOT / BINDING["plans"][0]["listPlan"], OUT / "list-1")
listed = BINDING["plans"][0]["test"] + ": test"
assert (listing / "stdout.txt").read_text().splitlines().count(listed) == 1
artifacts = []
worker = None
for line in (listing / "stdout.txt").read_text().splitlines():
    try:
        artifact = json.loads(line)
    except ValueError:
        continue
    if artifact.get("reason") != "compiler-artifact":
        continue
    if artifact["target"]["name"] not in ["durio-desktop", "durio_protocol", "durio_platform", "durio_supervisor"]:
        continue
    artifacts.append({key: artifact.get(key) for key in ["package_id", "manifest_path", "target", "profile", "features", "filenames", "executable", "fresh"]})
    assert Path(artifact["manifest_path"]).is_relative_to(ROOT)
    if artifact["target"]["name"] == "durio-desktop" and artifact["profile"]["test"]:
        worker = Path(artifact["executable"])
assert worker and worker.is_file()
subprocess.run(["cp", "-c", "-p", str(worker), str(OUT / "worker")], check=True)
worker_hash = digest(worker)
assert digest(OUT / "worker") == worker_hash
(OUT / "worker-binding.json").write_text(json.dumps({"worker": str(worker), "sha256": worker_hash, "sourceBindingSha256": digest(PACKET / "binding.json"), "localArtifacts": artifacts, "listQualification": "other eleven exact FQN listings previously verified and approved for reuse"}, indent=2) + "\n")

for ordinal, entry in enumerate(BINDING["plans"], 1):
    evidence(ROOT / entry["runPlan"], OUT / f"{ordinal:02}-{entry['name']}")
    assert digest(worker) == worker_hash, "selected worker changed during frozen scope"

assert not inputs_current()
(OUT / "summary.json").write_text(json.dumps({"greenCount": len(BINDING["plans"]), "workerSha256": worker_hash, "sourceFiles": len(BINDING["files"]), "runs": results, "qualification": "only the twelve authorized exact GREEN tests and one artifact list; release/normal resource observations are recorded separately; no full/native/mutation/cleanup"}, indent=2) + "\n")
