#!/usr/bin/env python3
"""Bounded behavior mutations on regular source copies; preserve every result."""
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
BASE = Path(__file__).resolve().parents[1]
OUT = BASE / "checks/manual-quit-ui-2"
COPY = OUT / "source"
COPY.mkdir(parents=True, exist_ok=False)
for source in (ROOT / "apps/desktop/src").glob("*.ts"):
    shutil.copyfile(source, COPY / source.name)
originals = {name: (COPY / name).read_bytes() for name in ["editorView.ts", "quitController.ts", "draftDelay.ts"]}
node = str(ROOT / "apps/desktop/sidecars/node/bin/node")
tests = [COPY / "bufferView.test.ts", COPY / "editorView.test.ts"]
names = [name.replace("\\'", "'") for p in tests for name in re.findall(r"^test\(\s*'((?:\\.|[^'\\])*)'", p.read_text(), re.M)]
assert len(names) == len(set(names))
plan = {
    "argv": [node, "--test", "--test-reporter=tap", *(str(p) for p in tests)],
    "parser": "tap", "phase": "green", "inputs": [str(COPY.relative_to(ROOT))],
    "expectedTests": names, "timeoutMs": 30000,
    "environment": "fixed Node26.13.0; regular byte-bound copies of current integrated51/73 real editor/buffer/controller/debounce fixtures; no Rust/App/ports/credentials/provider/HTTPS/default data",
}


def record(label, phase):
    file = OUT / (label + ".plan.json")
    file.write_text(json.dumps({**plan, "phase": phase}, ensure_ascii=False, indent=2) + "\n")
    dest = OUT / label
    subprocess.run([node, "scripts/agent-checks/evidence.mjs", "run", str(file), str(dest)], cwd=ROOT, check=True)
    return dest / "receipt.json"


# Each replacement is one independent current requirement failure, not a source-line quota.
mutations = [
    ("draft-order", "editorView.ts", "const next = previous.then(work, work);", "const next = work();", "the old accepted write must complete before deleting its draft"),
    ("accepted-put-buffer", "editorView.ts", "() => persistNow(s, tab, accepted, needed)", "() => persistNow(s, find(s, key) ?? tab, accepted, needed)", "the queued request must not borrow the replacement buffer owner or disk base"),
    ("accepted-drop-buffer", "editorView.ts", "() => forgetNow(s, tab, needed)", "() => forgetNow(s, find(s, tab.key) ?? tab, needed)", "old acknowledgements must not patch the replacement buffer"),
    ("put-completion-buffer", "editorView.ts", "if (currentTab(s, tab)) patch(s, key, { drafted: true });", "patch(s, key, { drafted: true });", "old acknowledgements must not patch the replacement buffer"),
    ("drop-completion-buffer", "editorView.ts", "if (currentTab(s, tab)) patch(s, key, { drafted: false });", "patch(s, key, { drafted: false });", "old acknowledgements must not patch the replacement buffer"),
    ("pending-put-needs-drop", "editorView.ts", "!!tab.drafted || s.drafts.has(tab.key) || s.failedDrafts.has(draftIdentity(tab))", "!!tab.drafted || s.failedDrafts.has(draftIdentity(tab))", "only the moved old buffer loses its completed draft"),
    ("remember-failed-draft", "editorView.ts", "else s.failedDrafts.set(draftIdentity(tab), { tab, work });", "else s.failedDrafts.delete(draftIdentity(tab));", "the previous namespace deletion is still a real unresolved draft operation"),
    ("await-all-paths", "editorView.ts", "while (s.drafts.size) await Promise.all(s.drafts.values());", "await Promise.resolve();", "a visible clean replacement does not make the old recovery namespace work complete"),
    ("retry-old-path-result", "editorView.ts", "if (!(await draftTask(s, tab, work))) return false;", "if (false) return false;", "the previous namespace deletion is still a real unresolved draft operation"),
    ("close-owner", "editorView.ts", "    tab?.workspaceId === approval.workspaceId &&\n", "", "an old Workspace decision cannot close the new owner buffer"),
    ("final-buffer-barrier", "quitController.ts", "this.state.view.phase !== 'ready' || !(await this.protect(id, current))", "this.state.view.phase !== 'ready'", "resource stop and host exit each follow a current completed buffer barrier"),
    ("late-stop-result", "quitController.ts", "      if (!current()) return;\n      this.show(view);", "      this.show(view);", "returning to the app wins over an earlier stop completion"),
    ("force-before-pending", "quitController.ts", "this.state.view.phase !== 'pending' || !(await this.protect(id, current))", "!(await this.protect(id, current))", "force is only a second choice after unresolved stop"),
    ("cancel-after-commit", "quitController.ts", "    if (['committing', 'exiting'].includes(this.state.view.phase)) return Promise.resolve();\n", "", "committing or exiting cannot be canceled through a stale UI action"),
    ("cancel-old-action-token", "quitController.ts", "token === this.action && this.state.view.id === id", "this.state.view.id === id", "a pending cancellation invalidates the earlier confirm before its acknowledgement"),
    ("cancel-debounce", "draftDelay.ts", "      for (const key of pending.keys()) remove(key);\n", "", "a late debounce must not resurrect explicitly discarded content"),
    ("suppress-new-debounce", "draftDelay.ts", "    if (paused) return;\n", "", "a late debounce must not resurrect explicitly discarded content"),
    ("resume-debounce", "draftDelay.ts", "      paused = false;\n", "", "returning keeps the existing dirty buffer eligible for normal recovery drafts"),
]

selected = {"force-before-pending", "cancel-after-commit", "cancel-old-action-token", "cancel-debounce"}
mutations = [m for m in mutations if m[0] in selected]
mutations = [(a, b, c, d, "the final quit barrier must cancel an already scheduled debounce" if a == "cancel-debounce" else e) for a,b,c,d,e in mutations]
mutations.append(("duplicate-confirm", "quitController.ts", "if (!id || (this.state.busy && !replace)) return;", "if (!id) return;", "a duplicate confirmation must not issue a second host stop"))
reports = []
try:
    baseline = record("baseline", "green")
    assert json.loads(baseline.read_text())["verdict"] == "PASS"
    for name, file, before, after, diagnostic in mutations:
        text = originals[file].decode()
        assert text.count(before) == 1, (name, text.count(before))
        changed = text.replace(before, after, 1).encode()
        (COPY / file).write_bytes(changed)
        (OUT / (name + ".snapshot")).write_bytes(changed)
        receipt = record(name, "mutant")
        comparison = OUT / (name + ".compare.json")
        comparison.write_text(json.dumps({"baseline": str(baseline), "mutant": str(receipt), "changedInputs": [str((COPY / file).relative_to(ROOT))], "failureContains": [diagnostic]}, ensure_ascii=False, indent=2) + "\n")
        report = OUT / (name + ".report.json")
        subprocess.run([node, "scripts/agent-checks/evidence.mjs", "compare", str(comparison), str(report)], cwd=ROOT)
        result = json.loads(report.read_text())
        reports.append({"mutation": name, "verdict": result["verdict"], "killedBy": result.get("killedBy")})
        (COPY / file).write_bytes(originals[file])
finally:
    for file, data in originals.items():
        (COPY / file).write_bytes(data)
        assert (ROOT / "apps/desktop/src" / file).read_bytes() == data

restored = record("restored", "green")
summary = {"source": {name: hashlib.sha256(data).hexdigest() for name, data in originals.items()}, "expectedTestCount": len(names), "restored": json.loads(restored.read_text())["verdict"], "reports": reports}
(OUT / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")
assert len(reports) == len(mutations) and all(report["verdict"] == "KILLED" for report in reports), reports
