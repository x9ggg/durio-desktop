#!/usr/bin/env python3
"""One actual CLI mutation: materialize the worker's real Node inputs for evidence."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file())
NODE = ROOT / "apps/desktop/sidecars/node/bin/node"
EVIDENCE = ROOT / "scripts/agent-checks/evidence.mjs"
MUTATOR = "/Users/nineofour/.local/bin/mutator"
SOURCE = ROOT / "apps/desktop/src"
STAGE = Path("/private/tmp/d73-mui1")
OUT = HERE / "run-1"
NAME = "a rejected final command keeps the actual Monaco barrier while the Host remains committing"
MESSAGE = "a failed response cannot reopen Monaco while the actual Host still owns irreversible commit"

def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2, sort_keys=True)
        f.write("\n")

def adapter():
    cwd = Path.cwd().resolve()
    assert cwd == STAGE or cwd.is_relative_to(STAGE / "target/mutation-workers"), cwd
    ordinal = len(list(OUT.glob("case-*"))) + 1
    case = OUT / f"case-{ordinal}"
    case.mkdir()
    actual = cwd / "src/quitController.ts"
    frozen = case / "input"
    frozen.mkdir()
    shutil.copytree(cwd / "src", frozen / "src", symlinks=False)
    shutil.copy2(cwd / "package.json", frozen)
    typescript = (ROOT / "node_modules/typescript").resolve()
    (frozen / "node_modules").mkdir()
    (frozen / "node_modules/typescript").symlink_to(typescript, target_is_directory=True)
    assert sha(frozen / "src/quitController.ts") == sha(actual)
    mutation = sha(actual) != sha(SOURCE / "quitController.ts")
    write(case / "worker.json", {"mutatorCwd": str(cwd), "workerSource": str(actual),
          "sha256": sha(actual), "isMutation": mutation, "nodeSha256": sha(NODE),
          "typescript": str(typescript), "typescriptSourceSha256": sha(typescript / "lib/typescript.js")})
    plan = case / "plan.json"
    write(plan, {"argv": [str(NODE), "--test", "--test-reporter=tap", "--test-name-pattern=" + "^" + re.escape(NAME) + "$", "src/monacoBinding.test.ts"],
          "parser": "tap", "phase": "mutant" if mutation else "green", "inputs": ["src", "package.json"], "expectedTests": [NAME],
          "timeoutMs": 30000, "environment": "Actual Mutator worker bytes materialized with real Monaco Binding and test Monaco fixture; pinned Node and private verified TypeScript; no App/provider/Rust"})
    result = subprocess.run([str(NODE), str(EVIDENCE), "run", str(plan), str(case / "evidence")], cwd=frozen)
    actual = json.loads((case / "evidence/receipt.json").read_text())
    assert actual["inputs"] == actual["inputsAfter"]
    return {"PASS": 0, "TEST_FAILED": 1}.get(actual["verdict"], 126)

if sys.argv[1:] == ["adapter"]:
    sys.exit(adapter())

assert not STAGE.exists() and not STAGE.is_symlink()
assert sha(NODE) == "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
STAGE.mkdir()
OUT.mkdir()
shutil.copytree(SOURCE, STAGE / "src", ignore=shutil.ignore_patterns("*.tsx", "*.css"), symlinks=False)
write(STAGE / "package.json", {"type": "module"})
original = sha(SOURCE / "quitController.ts")
assert "return !['committing', 'exiting'].includes(view.phase);" in (STAGE / "src/quitController.ts").read_text().splitlines()[21]
argv = [MUTATOR, "--root", str(STAGE), "--lines", "22", "--no-coverage", "--mutate-all",
        "--max-workers", "1", "--timeout-factor", "100", "--verbose",
        "--test-command", str(Path(sys.executable)) + " " + str(HERE / "actual-mutator.py") + " adapter",
        str(STAGE / "src/quitController.ts")]
# Use shlex quoting: mutator's test-command is intentionally a shell command.
import shlex
argv[-2] = shlex.join([sys.executable, str(HERE / "actual-mutator.py"), "adapter"])
write(OUT / "actual-cli.argv.json", argv)
with (OUT / "cli.stdout.txt").open("xb") as out, (OUT / "cli.stderr.txt").open("xb") as err:
    rc = subprocess.run(argv, cwd=STAGE, env={**os.environ, "PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN": "error"}, stdout=out, stderr=err).returncode
write(OUT / "cli-exit.json", {"status": rc})
assert sha(STAGE / "src/quitController.ts") == sha(SOURCE / "quitController.ts") == original
base, changed = [OUT / f"case-{idx}" for idx in (1, 2)]
assert not json.loads((base / "worker.json").read_text())["isMutation"] and json.loads((changed / "worker.json").read_text())["isMutation"]
comparison = OUT / "compare.plan.json"
write(comparison, {"baseline": str(base / "evidence/receipt.json"), "mutant": str(changed / "evidence/receipt.json"),
                   "changedInputs": ["src/quitController.ts"], "failureContains": [MESSAGE]})
subprocess.run([str(NODE), str(EVIDENCE), "compare", str(comparison), str(OUT / "compare.json")], cwd=STAGE, check=False)
restore = subprocess.run([sys.executable, str(HERE / "actual-mutator.py"), "adapter"], cwd=STAGE)
result = json.loads((OUT / "compare.json").read_text())
write(OUT / "summary.json", {"cliStatus": rc, "actualEvidenceVerdict": result["verdict"],
      "restoredStatus": restore.returncode, "productSourceStillOriginal": sha(SOURCE / "quitController.ts") == original})
print(json.dumps({"cliStatus": rc, "verdict": result["verdict"], "restored": restore.returncode}))
assert rc == 0 and result["verdict"] == "KILLED" and restore.returncode == 0
