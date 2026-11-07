"""Run one exact behavior mutant; archive it and restore the verified source."""

from difflib import unified_diff
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


scenario = sys.argv[1]
variants = {
    "mutant-final-guard": (
        b'            self.check_handoff(ready)\n'
        b'                .map_err(|why| Undispatched::Halted(format!("{why}' +
        '，命令未执行'.encode() + b'")))?;',
        b'            let _ = ready;',
        "the old approval must not authorize a different directory",
    ),
    "mutant-inherited-object": (
        b'        let Effective {\n            mut authorized,\n            access,\n            approved,\n',
        b'        let Effective {\n            mut authorized,\n            access,\n            approved: _,\n',
        "an inherited approval must not reach a replacement directory",
    ),
    "mutant-toolchain-comparison": (
        b'if self.execution_toolchain()? != ready.toolchain {',
        b'if self.execution_toolchain()?.basis != ready.toolchain.basis {',
        "a replacement toolchain program must not run",
    ),
    "mutant-shell-handoff-record": (
        b's.mark_tool_handed_over(&ready.tool_call_id, true)',
        b's.mark_tool_handed_over(&ready.tool_call_id, false)',
        "a shell command ran even though its handoff could not be recorded",
    ),
}
old, new, diagnostic = variants[scenario]
root = Path.cwd().resolve(strict=True)
delivery = Path(__file__).resolve().parents[1]
raw = delivery / "raw"
target = Path("/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target")
source = Path("apps/desktop/src-tauri/src/run_manager.rs")
original = source.read_bytes()
baseline = raw / "green/receipt.json"
expected = json.loads(baseline.read_bytes())
sha = lambda b: hashlib.sha256(b).hexdigest()
assert sha(original) == expected["inputs"][str(source)]
assert original.count(old) == 1
mutated = original.replace(old, new)
if scenario == "mutant-inherited-object":
    retain = b'declared.iter().cloned().chain(approved).collect()'
    assert mutated.count(retain) == 1
    mutated = mutated.replace(retain, b'declared.clone()')

with (raw / f"{scenario}.patch").open("x") as file:
    file.writelines(unified_diff(
        original.decode().splitlines(keepends=True),
        mutated.decode().splitlines(keepends=True),
        fromfile=str(source),
        tofile=str(source),
    ))
try:
    source.write_bytes(mutated)
    with (raw / f"{scenario}.runner.stdout.txt").open("xb") as stdout, (
        raw / f"{scenario}.runner.stderr.txt"
    ).open("xb") as stderr:
        subprocess.run(
            [str(delivery / "scripts/run-evidence.sh"), "mutant-final-guard", scenario],
            stdout=stdout, stderr=stderr, check=True,
        )
finally:
    source.write_bytes(original)
    restored = sha(source.read_bytes())
    assert restored == expected["inputs"][str(source)]
    (raw / f"{scenario}.restored.json").write_text(json.dumps({
        "restoredSourceSha256": restored,
        "mutatedSourceSha256": sha(mutated),
        "baselineReceipt": str(baseline),
    }, indent=2) + "\n")

env = {
    **os.environ,
    "PATH": str(root / "apps/desktop/sidecars/node/bin") + ":/opt/homebrew/bin:" + os.environ["PATH"],
}
env["DURIO57_EQUIVALENT_PLATFORM_ROOT"] = json.loads(
    (raw / "green-platform-equivalence.json").read_bytes()
)["originRoot"]
receipt = raw / scenario / "receipt.json"
with (raw / f"{scenario}-platform-binding.json").open("xb") as output:
    subprocess.run([
        "/opt/homebrew/bin/python3", str(delivery / "scripts/read-bindings.py"),
        str(root), str(raw / scenario / "stderr.txt"), str(receipt),
        str(target / "debug/durio-supervisor"), str(raw / "51-origin-platform-rustc.jsonl"),
        str(raw / f"{scenario}-rustc.jsonl"),
    ], env=env, stdout=output, check=True)

comparison = delivery / "plans" / f"{scenario}-compare.json"
spec = {
    "baseline": str(baseline.relative_to(root)),
    "mutant": str(receipt.relative_to(root)),
    "changedInputs": [str(source)],
    "failureContains": [diagnostic],
}
if comparison.exists():
    assert json.loads(comparison.read_bytes()) == spec
else:
    comparison.write_text(json.dumps(spec, indent=2) + "\n")
subprocess.run([
    "pnpm", "--silent", "check:evidence", "compare", str(comparison),
    str(raw / f"{scenario}-compare.json"),
], env=env, check=True)
