#!/usr/bin/env python3
"""关键 UI 变异的原始回执核对；恢复原字节并 touch，失败/存活记录均保留。"""
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
BASE = Path(__file__).resolve().parents[1]
OUT = BASE / "checks/manual-ui-1"
assert not OUT.exists()
OUT.mkdir()
source = ROOT / "apps/desktop/src/recoveryReleaseView.ts"
original = source.read_bytes()
node = ROOT / "apps/desktop/sidecars/node/bin/node"
argv = [str(node), "--test-reporter=tap", "--test", "apps/desktop/src/recoveryReleaseView.test.ts", "apps/desktop/src/runView.test.ts", "apps/desktop/src/terminalView.test.ts"]
plan = {"argv": argv, "parser": "tap", "phase": "green", "inputs": ["apps/desktop/src", "packages/protocol/src/index.ts"], "expectedTests": ["an explicit stopped confirmation and explanation bind the release to the displayed Run and object", "an explanation alone, an unchecked stop assertion, and a stale object cannot release a writer", "a user-confirmed release keeps the unknown command result and does not claim its Workspace write hold remains"], "timeoutMs": 30000, "environment": "macOS arm64；仅合成UI视图/请求，不编译Rust、不启动进程/模型/GUI"}

def evidence(label, phase):
    configured = {**plan, "phase": phase}
    path = OUT / (label + ".plan.json")
    path.write_text(json.dumps(configured, ensure_ascii=False, indent=2) + "\n")
    destination = OUT / label
    subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "run", str(path), str(destination)], cwd=ROOT, check=False)
    return destination / "receipt.json"

baseline = evidence("baseline", "green")
assert json.loads(baseline.read_text())["verdict"] == "PASS"
mutations = [
    ("unchecked-stop", "busy || !item.canConfirm || !stopped ||", "busy || !item.canConfirm ||", "Expected values to be strictly equal"),
    ("historical-release", "if (!release?.applies) return null;", "if (!release) return null;", "Workspace 写入占用保持"),
]
reports = []
for name, before, after, diagnostic in mutations:
    try:
        text = original.decode()
        assert text.count(before) == 1
        source.write_text(text.replace(before, after, 1))
        receipt = evidence(name, "mutant")
        comparison = OUT / (name + ".compare-input.json")
        comparison.write_text(json.dumps({"baseline": str(baseline), "mutant": str(receipt), "changedInputs": ["apps/desktop/src/recoveryReleaseView.ts"], "failureContains": [diagnostic]}, ensure_ascii=False, indent=2) + "\n")
        report = OUT / (name + ".comparison.json")
        subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "compare", str(comparison), str(report)], cwd=ROOT, check=False)
        reports.append({"mutation": name, "report": str(report), "verdict": json.loads(report.read_text())["verdict"]})
    finally:
        source.write_bytes(original)
        os.utime(source, None)
        assert source.read_bytes() == original
        restored = evidence(name + "-restored", "green")
        assert json.loads(restored.read_text())["verdict"] == "PASS"
(OUT / "restore-audit.json").write_text(json.dumps({"sourceSha256": hashlib.sha256(original).hexdigest(), "restoredSha256": hashlib.sha256(source.read_bytes()).hexdigest(), "reports": reports}, ensure_ascii=False, indent=2) + "\n")
assert all(r["verdict"] == "KILLED" for r in reports), reports
