"""Record two isolated TypeScript behavior mutants via the repo evidence runner."""
import json
from pathlib import Path
import subprocess
import sys

root = Path(sys.argv[1])
tools = Path("/Users/nineofour/.local/share/uv/tools/mutator/bin/python")
script = root / "apply-site.py"
quality = root / "checks/quality-mutator-node-1"
source = Path("apps/desktop/src/editorView.ts")
node = "apps/desktop/sidecars/node/bin/node"

def dump(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")

def evidence(plan, receipt):
    subprocess.run(["pnpm", "check:evidence", "run", str(plan), str(receipt)], check=True)

def measure(label, form, operator, mutant, test, name, failure):
    dest = quality / label
    dest.mkdir()
    argv = [node, "--test", "--test-timeout=10000", "--test-reporter=tap", "--test-name-pattern=" + name, test]
    plan = {
        "argv": argv, "parser": "tap", "phase": "green", "inputs": [
            "apps/desktop/src", "packages/protocol/src", "pnpm-lock.yaml", node
        ], "expectedTests": [name], "timeoutMs": 30000,
        "environment": "固定 Node 26.13.0；同树同入口，唯一 mutator AST 位点；真实 Binding/Editor 或 QuitController"
    }
    dump(dest / "baseline.plan.json", plan)
    dump(dest / "mutant.plan.json", {**plan, "phase": "mutant"})
    evidence(dest / "baseline.plan.json", dest / "baseline")
    original = source.read_bytes()
    try:
        subprocess.run([tools, script, source, form, operator, mutant, dest / "site.json"], check=True)
        evidence(dest / "mutant.plan.json", dest / "mutant")
    finally:
        source.write_bytes(original)
        assert source.read_bytes() == original
    comparison = dest / "compare.plan.json"
    dump(comparison, {
        "baseline": str(dest / "baseline/receipt.json"), "mutant": str(dest / "mutant/receipt.json"),
        "changedInputs": [str(source)], "failureContains": [failure],
    })
    subprocess.run(["pnpm", "check:evidence", "compare", str(comparison), str(dest / "result.json")], check=True)

measure(
    "probe-owner", "reportDirtyBuffers", "!==", "===",
    "apps/desktop/src/monacoBinding.test.ts",
    "a host probe follows the dirty model owner across Workspace switches without waiting for a draft",
    "otherOwner",
)
measure(
    "quit-discards", "quitDiscards", "===", "!==",
    "apps/desktop/src/bufferView.test.ts",
    "quit confirmation protects real buffers before stopping and again before the final host exit",
    "Host receives the explicit discard",
)
