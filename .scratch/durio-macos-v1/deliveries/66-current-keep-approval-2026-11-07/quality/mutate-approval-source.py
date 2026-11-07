"""Restore the former instance lookup only for the recorded mutation run."""
from difflib import unified_diff
from pathlib import Path
import hashlib
import json
import subprocess

delivery = Path(__file__).resolve().parents[1]
source = Path("apps/desktop/src-tauri/src/run_manager/services.rs")
baseline = json.loads((delivery / "checks/02-jobs-green/receipt.json").read_text())
assert baseline["verdict"] == "PASS"
original = source.read_bytes()
sha = lambda data: hashlib.sha256(data).hexdigest()
assert sha(original) == baseline["inputs"][str(source)]
old = b'        let kept = self\n            .dispatch_control(key, || {'
assert original.count(old) == 1
historical = """        let identity = format!("instance:{instance_id}");
        let previous = self
            .store()?
            .approved_resources(&key.0)
            .map_err(|e| format!("读取审批失败：{e}"))?
            .into_iter()
            .find(|(_, resources)| resources.iter().any(|r| r.identity == identity))
            .map(|(approval, _)| approval);
        let approval_id = previous.as_deref().or(approval_id);
""".encode()
mutated = original.replace(old, historical + old)
with (delivery / "checks/03-retry-source-mutant.patch").open("x") as patch:
    patch.writelines(unified_diff(
        original.decode().splitlines(keepends=True),
        mutated.decode().splitlines(keepends=True),
        fromfile=str(source),
        tofile=str(source),
    ))
try:
    source.write_bytes(mutated)
    subprocess.run([
        "sh", str(delivery / "quality/run-case.sh"), "03-retry-source-mutant",
    ], check=True)
finally:
    source.write_bytes(original)
    assert source.read_bytes() == original
    print("restored source sha256:", sha(original))
