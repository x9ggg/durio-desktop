#!/usr/bin/env python3
"""Verify all six changed-function mutations in a regular source copy, with raw TAP evidence."""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
BASE = Path(__file__).resolve().parents[1]
PREVIOUS = BASE / "checks/manual-ui-clues-integrated-1"
OUT = BASE / "checks/manual-ui-clues-integrated-2"
COPY = ROOT / "target/user-release-ui-clues-integrated-1"
assert not OUT.exists() and COPY.is_dir()
OUT.mkdir()
product = ROOT / "apps/desktop/src/recoveryReleaseView.ts"
original = product.read_bytes()
source = COPY / "recoveryReleaseView.ts"
test = COPY / "recoveryReleaseView.test.ts"
assert source.read_bytes() == original
assert test.read_bytes() == (ROOT / "apps/desktop/src/recoveryReleaseView.test.ts").read_bytes()
node = ROOT / "apps/desktop/sidecars/node/bin/node"
source_name = str(source.relative_to(ROOT))
plan = {
    "argv": [str(node), "--test-reporter=tap", "--test", str(test)],
    "parser": "tap", "phase": "green",
    "inputs": [source_name, str(test.relative_to(ROOT))],
    "expectedTests": json.loads((BASE / "plans/ui-integrated.json").read_text())["expectedTests"],
    "timeoutMs": 30000,
    "environment": "Current UI source/test regular copies; synthetic objects only. Product source is never mutated; no Rust/Host/GUI/ports/model.",
}


def evidence(label, phase):
    path = OUT / (label + ".plan.json")
    path.write_text(json.dumps({**plan, "phase": phase}, ensure_ascii=False, indent=2) + "\n")
    destination = OUT / label
    result = subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "run", str(path), str(destination)], cwd=ROOT)
    receipt = destination / "receipt.json"
    recorded = json.loads(receipt.read_text())
    expected = "PASS" if phase == "green" else "TEST_FAILED"
    # The evidence CLI accepts a recorded TEST_FAILED in phase:mutant with exit 0.
    assert result.returncode == 0, (label, result.returncode)
    assert recorded["verdict"] == expected, (label, recorded["verdict"])
    return receipt


baseline = evidence("baseline", "green")
previous_baseline = PREVIOUS / "baseline/receipt.json"
assert json.loads(previous_baseline.read_text())["verdict"] == "PASS"
mutations = [
    ("recorded-pid-zero", "item.processLeader ??", "item.processLeader ||", "已存 PID：0；启动时刻（微秒）：0"),
    ("recorded-time-zero", "item.processStarted ??", "item.processStarted ||", "已存 PID：0；启动时刻（微秒）：0"),
    ("pending-members", "item.collection.state === 'pending'", "item.collection.state !== 'pending'", "原进程组已存成员 PID（历史记录）：42、43"),
    ("empty-members", "members || '没有已存成员 PID'", "members && '没有已存成员 PID'", "没有已存成员 PID"),
    ("historical-fact", "if (!item.release.applies)", "if (item.release.applies)", "历史确认不适用于当前对象"),
    ("unavailable-action", "else if (!item.canConfirm)", "else if (item.canConfirm)", "不能沿用此确认入口"),
]
reports = []
try:
    for name, before, after, diagnostic in mutations:
        text = original.decode()
        assert text.count(before) == 1, name
        changed = text.replace(before, after, 1).encode()
        source.write_bytes(changed)
        (OUT / (name + ".ts.snapshot")).write_bytes(changed)
        if name == "recorded-pid-zero":
            # Preserve and use the already recorded real failure with its same-HEAD baseline.
            receipt = PREVIOUS / name / "receipt.json"
            assert json.loads(receipt.read_text())["verdict"] == "TEST_FAILED"
            assert changed == (PREVIOUS / (name + ".ts.snapshot")).read_bytes()
            comparison_baseline = previous_baseline
        else:
            receipt = evidence(name, "mutant")
            comparison_baseline = baseline
        comparison = OUT / (name + ".compare-input.json")
        comparison.write_text(json.dumps({"baseline": str(comparison_baseline), "mutant": str(receipt), "changedInputs": [source_name], "failureContains": [diagnostic]}, ensure_ascii=False, indent=2) + "\n")
        report = OUT / (name + ".comparison.json")
        subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "compare", str(comparison), str(report)], cwd=ROOT, check=True)
        result = json.loads(report.read_text())
        assert result["verdict"] == "KILLED", result
        reports.append({"mutation": name, "comparison": str(report), "killedBy": result.get("killedBy")})
        source.write_bytes(original)
finally:
    source.write_bytes(original)
    assert product.read_bytes() == source.read_bytes() == original

evidence("restored", "green")
(OUT / "restoration.json").write_text(json.dumps({"originalProductSha256": hashlib.sha256(original).hexdigest(), "currentProductSha256": hashlib.sha256(product.read_bytes()).hexdigest(), "restoredCopySha256": hashlib.sha256(source.read_bytes()).hexdigest(), "reports": reports}, ensure_ascii=False, indent=2) + "\n")
assert len(reports) == 6
