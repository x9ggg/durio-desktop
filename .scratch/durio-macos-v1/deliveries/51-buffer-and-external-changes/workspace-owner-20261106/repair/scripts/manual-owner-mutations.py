#!/usr/bin/env python3
"""Mutate regular source copies, retain raw evidence and require same-target diagnostics."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
BASE = Path(__file__).resolve().parents[1]
OUT = BASE / "checks/manual-owner-1"
COPY = OUT / "source"
assert not OUT.exists()
COPY.mkdir(parents=True)
for source in (ROOT / "apps/desktop/src").glob("*.ts"):
    shutil.copyfile(source, COPY / source.name)
PRODUCT = ROOT / "apps/desktop/src/editorView.ts"
SOURCE = COPY / "editorView.ts"
original = PRODUCT.read_bytes()
source_name = str(SOURCE.relative_to(ROOT))
node = str(ROOT / "apps/desktop/sidecars/node/bin/node")
tests = [COPY / "editorView.test.ts", COPY / "bufferView.test.ts"]
names = [name for path in tests for name in re.findall(r"^test\('([^']+)'", path.read_text(), re.M)]
plan = {
    "argv": [node, "--test", "--test-reporter=tap", *(str(p) for p in tests)],
    "parser": "tap", "phase": "green", "inputs": [str(COPY.relative_to(ROOT))],
    "expectedTests": names, "timeoutMs": 30000,
    "environment": "macOS arm64; pinned Node26.13.0; regular source copies of real editor/buffer benches; no Rust/native/ports/credentials/models/default app data/cache",
}


def record(label, phase):
    path = OUT / (label + ".plan.json")
    path.write_text(json.dumps({**plan, "phase": phase}, ensure_ascii=False, indent=2) + "\n")
    destination = OUT / label
    run = subprocess.run([node, "scripts/agent-checks/evidence.mjs", "run", str(path), str(destination)], cwd=ROOT)
    receipt = destination / "receipt.json"
    result = json.loads(receipt.read_text())
    assert run.returncode == 0, (label, run.returncode, result["verdict"])
    return receipt


def in_function(name, before, after):
    source = original.decode()
    start = re.search(r"(?:async )?function " + re.escape(name) + r"\(", source).start()
    end = source.index("\n}\n", start) + 3
    body = source[start:end]
    assert body.count(before) == 1, (name, before, body.count(before))
    return (source[:start] + body.replace(before, after, 1) + source[end:]).encode()


mutations = [
    ("persist-owner", "persist", "const workspaceId = tab?.workspaceId;", "const workspaceId = s.state.workspaceId;", "the original open buffer must not be relabelled"),
    ("drop-owner", "forget", "const workspaceId = tab?.workspaceId;", "const workspaceId = s.state.workspaceId;", "the original open buffer must not be relabelled"),
    ("rename-owner", "redraft", "const workspaceId = before.workspaceId;", "const workspaceId = s.state.workspaceId;", "a rename completing after selection changes must drop from the old owner"),
    ("recovered-owner", "restore", "fresh(file, 1, workspaceId)", "fresh(file, 1, undefined)", "a recovered buffer keeps the Workspace that supplied its draft"),
    ("put-instance", "persist", "if (currentTab(s, tab)) patch(s, key, { drafted: true });", "patch(s, key, { drafted: true });", "the new buffer must not delete a draft it never owned"),
    ("save-instance", "send", "if (!currentTab(s, tab)) return undefined;", "", "a stale save must not replace the new buffer base"),
    ("rename-instance", "redraft", "if (currentTab(s, after)) await persist(s, after.key, buffer);", "await persist(s, after.key, buffer);", "the old rename must not overwrite the new owner draft"),
    ("save-as-selection", "saveAsAt", "epoch !== s.workspaceEpoch || !currentTab(s, tab)", "!currentTab(s, tab)", "a stale save-as must not relabel the original buffer"),
    ("recover-selection", "attach", "  if (epoch !== s.workspaceEpoch) return;\n  const damaged", "  const damaged", "a late recovery must not import another Workspace buffer"),
    ("discard-selection", "discardDraft", "if (epoch !== s.workspaceEpoch) return;", "", "the late deletion of old material must not dismiss another Workspace recovery item"),
    ("decision-selection", "decide", "return epoch === s.workspaceEpoch ? decision : undefined;", "return decision;", "an obsolete decision must not save or attach its id"),
    ("save-loop-selection", "saveAll", "epoch !== s.workspaceEpoch || !currentTab(s, tab)", "!currentTab(s, tab)", "a decision from an old selection must not begin saving another buffer"),
    ("save-loop-instance-result", "saveAll", "if (epoch !== s.workspaceEpoch || !currentTab(s, tab)) return false;", "if (epoch !== s.workspaceEpoch || !currentTab(s, tab)) return true;", "the recorded choice must not approve a different buffer instance"),
    ("host-buffer-owner", "prepareHostWrite", "t?.workspaceId === request.workspaceId", "!!t", "without its owned buffer the host request must keep waiting"),
    ("buffer-file-instance", "currentTab", " && now?.file === before.file", "", "the new buffer must not delete a draft it never owned"),
    ("open-selection", "read", "if (epoch !== s.workspaceEpoch) return undefined;", "", "an obsolete open must not add a buffer"),
]

reports = []
try:
    baseline = record("baseline", "green")
    assert json.loads(baseline.read_text())["verdict"] == "PASS"
    for name, function, before, after, diagnostic in mutations:
        changed = in_function(function, before, after)
        SOURCE.write_bytes(changed)
        (OUT / (name + ".ts.snapshot")).write_bytes(changed)
        receipt = record(name, "mutant")
        comparison = OUT / (name + ".compare.json")
        comparison.write_text(json.dumps({
            "baseline": str(baseline), "mutant": str(receipt),
            "changedInputs": [source_name], "failureContains": [diagnostic],
        }, ensure_ascii=False, indent=2) + "\n")
        report = OUT / (name + ".report.json")
        subprocess.run([node, "scripts/agent-checks/evidence.mjs", "compare", str(comparison), str(report)], cwd=ROOT)
        result = json.loads(report.read_text())
        reports.append({"mutation": name, "verdict": result["verdict"], "killedBy": result.get("killedBy")})
        SOURCE.write_bytes(original)
finally:
    SOURCE.write_bytes(original)
    assert PRODUCT.read_bytes() == original == SOURCE.read_bytes()

restored = record("restored", "green")
summary = {"productSha256": hashlib.sha256(original).hexdigest(), "copyRestoredSha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(), "restoredVerdict": json.loads(restored.read_text())["verdict"], "reports": reports}
(OUT / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")
assert len(reports) == len(mutations) and all(r["verdict"] == "KILLED" for r in reports), reports
