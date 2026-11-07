#!/usr/bin/env python3
"""Finite integration mutations on regular source copies; never edit product inputs."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
OUT = Path(__file__).resolve().parents[1] / "checks/manual-quit-ui-3"
COPY = OUT / "source"
COPY.mkdir(parents=True, exist_ok=False)
for source in (ROOT / "apps/desktop/src").glob("*.ts"):
    shutil.copy2(source, COPY / source.name)
shutil.copytree(ROOT / "apps/desktop/src/fixtures", COPY / "fixtures")
originals = {name: (COPY / name).read_bytes() for name in ["editorView.ts", "monacoBinding.ts"]}
node = str(ROOT / "apps/desktop/sidecars/node/bin/node")
plan = {
    "argv": [node, "--test", "--test-reporter=tap", *(str(COPY / name) for name in ["bufferView.test.ts", "editorView.test.ts", "monacoBinding.test.ts"])],
    "parser": "tap", "phase": "green", "inputs": [str(COPY.relative_to(ROOT))],
    "expectedTests": [
        "quit decisions and the final barrier reject snapshots from a replaced Monaco model",
        "a pending rename redraft stays before a later edit at its destination",
        "a pending rename redraft stays before a later discard at its destination",
        "a delayed old model edit cannot initialize or dirty the same-path reopened buffer",
    ],
    "timeoutMs": 30000,
    "environment": "fixed Node26.13; ordinary exact source copies of integrated51/74 and73 editor/Binding/fixtures; actual product APIs, browser Monaco dependency alone replaced; no Rust/App/provider/HTTPS/default data; production sources untouched",
}


def record(label, phase):
    file = OUT / (label + ".plan.json")
    file.write_text(json.dumps({**plan, "phase": phase}, indent=2) + "\n")
    dest = OUT / label
    subprocess.run([node, "scripts/agent-checks/evidence.mjs", "run", str(file), str(dest)], cwd=ROOT, check=True)
    return dest / "receipt.json"


mutations = [
    ("quit-snapshot-generation", "editorView.ts", "    generation: snapshot.generation,\n    file: tab.file,", "    generation: tab.generation,\n    file: tab.file,", "an obsolete Monaco model must not authorize discarding the current buffer during quit"),
    ("final-snapshot-generation", "editorView.ts", "if (tab.saving || !sameBufferVersion(tab, bufferVersion(tab, current))) return false;", "if (tab.saving || tab.current?.revision !== current.revision || tab.current.eol !== current.eol) return false;", "the final quit barrier must validate the actual model identity even when revision and EOL match"),
    ("rename-reserves-destination", "editorView.ts", """function redraft(s: Session, before: Tab, after: Tab, buffer: Snapshot) {
  const carried = { ...buffer, generation: after.generation };
  const dropped = forgetTab(s, before);
  const needed = draftNeeded(s, after);
  // 受理时就占住目标路径的顺序，不能让等待旧删除的 continuation 越过新编辑或明确放弃。
  return draftTask(s, after, async () => {
    await dropped;
    return currentTab(s, after) ? persistNow(s, after, carried, needed) : true;
  });
}""", """async function redraft(s: Session, before: Tab, after: Tab, buffer: Snapshot) {
  const carried = { ...buffer, generation: after.generation };
  await forgetTab(s, before);
  if (currentTab(s, after)) await persist(s, after.key, carried);
}""", "a delayed rename must not resurrect explicitly discarded content after prepareQuit succeeds"),
    ("binding-keeps-original-model", "monacoBinding.ts", "      if (this.models.get(spec.key)?.generation !== spec.generation) return;\n", "", "an old model must not report edits for the reopened buffer"),
]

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
        comparison.write_text(json.dumps({"baseline": str(baseline), "mutant": str(receipt), "changedInputs": [str((COPY / file).relative_to(ROOT))], "failureContains": [diagnostic]}, indent=2) + "\n")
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
(OUT / "summary.json").write_text(json.dumps({"source": {name: hashlib.sha256(data).hexdigest() for name, data in originals.items()}, "reports": reports, "restored": json.loads(restored.read_text())["verdict"]}, indent=2) + "\n")
assert len(reports) == len(mutations) and all(report["verdict"] == "KILLED" for report in reports), reports
