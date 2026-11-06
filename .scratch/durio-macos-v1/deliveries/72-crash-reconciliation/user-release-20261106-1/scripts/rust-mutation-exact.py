#!/usr/bin/env python3
"""Compile a regular source copy and run the fixed five full names exactly."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
COPY = ROOT / "target/user-release-rust-mutants-ee478-1"
OUT = D / "checks/manual-rust-mutations-ee478-1/runs" / str(time.time_ns())
OUT.mkdir(parents=True)
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
changed = {"apps/desktop/src-tauri/src/store/process_release.rs", "apps/desktop/src-tauri/src/run_manager/recovery.rs", "apps/desktop/src-tauri/src/review.rs"}
receipt = json.loads((D / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())
platform_name = "crates/platform/src/macos.rs"
platform_adapted = (ROOT / platform_name).read_text().replace('account_field(|entry| entry.pw_dir, "主目录")', 'Ok(PathBuf::from(' + json.dumps(str(COPY / "account-home")) + '))', 1).encode()
def verify():
    for name, digest in receipt["inputs"].items():
        assert sha(ROOT / name) == digest, name
        if name == platform_name:
            assert (COPY / name).read_bytes() == platform_adapted
        elif not name.startswith(".scratch/") and name not in changed:
            assert sha(COPY / name) == digest, name
    for name in changed:
        assert not (COPY / name).is_symlink()
verify()
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4")
env.pop("RUSTC_WORKSPACE_WRAPPER", None)
compile_argv = ["cargo", "test", "--offline", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
compiled = subprocess.run(compile_argv, cwd=COPY, env=env, capture_output=True)
(OUT / "compile.jsonl").write_bytes(compiled.stdout)
(OUT / "compile.stderr.txt").write_bytes(compiled.stderr)
if compiled.returncode:
    sys.stderr.buffer.write(compiled.stderr)
    sys.exit(compiled.returncode)
artifacts = [json.loads(line) for line in compiled.stdout.splitlines()]
binaries = [a["executable"] for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("profile", {}).get("test") and a.get("target", {}).get("name") == "durio-desktop"]
assert len(binaries) == 1, binaries
binary = binaries[0]
names = [
    "run_manager::tests::recovery::user_release::an_unchecked_or_empty_explanation_wrong_run_and_wrong_instance_never_release_the_writer",
    "store::process_release::tests::the_store_transaction_rechecks_run_and_target_and_rolls_back_a_capture_failure",
    "run_manager::tests::recovery::user_release::double_clicks_are_idempotent_and_releasing_one_of_two_objects_keeps_the_other_write_hold",
    "review::tests::a_batch_keeps_its_first_result",
    "run_manager::tests::recovery::user_release::confirmation_is_unavailable_until_its_real_lease_is_acquired_and_an_event_announces_readiness",
]
runs = []
failed = False
for number, name in enumerate(names, 1):
    list_argv = [binary, name, "--exact", "--list", "--color", "never"]
    listed = subprocess.run(list_argv, cwd=COPY, env=env, capture_output=True)
    (OUT / f"list-{number}.stdout.txt").write_bytes(listed.stdout)
    (OUT / f"list-{number}.stderr.txt").write_bytes(listed.stderr)
    assert listed.returncode == 0
    assert re.findall(r"^(.+): test$", listed.stdout.decode(), re.M) == [name]
    argv = [binary, name, "--exact", "--color", "never"]
    result = subprocess.run(argv, cwd=COPY, env=env, capture_output=True)
    (OUT / f"test-{number}.stdout.txt").write_bytes(result.stdout)
    (OUT / f"test-{number}.stderr.txt").write_bytes(result.stderr)
    sys.stdout.buffer.write(result.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(result.stderr)
    observed = re.findall(r"^test (.+) \.\.\. (ok|FAILED|ignored)$", result.stdout.decode(), re.M)
    assert len(observed) == 1 and observed[0][0] == name and observed[0][1] in {"ok", "FAILED"}, observed
    assert result.returncode in {0, 101}, result.returncode
    assert (result.returncode == 0) == (observed[0][1] == "ok")
    failed |= result.returncode != 0
    runs.append({"argv": argv, "listArgv": list_argv, "observed": observed, "returncode": result.returncode})
verify()
clone = OUT / Path(binary).name
subprocess.run(["cp", "-c", binary, str(clone)], check=True)
metadata = {"compileArgv": compile_argv, "cwd": str(COPY), "binary": binary, "binarySha256": sha(Path(binary)), "preservedBinary": str(clone), "preservedBinarySha256": sha(clone), "sourceCopySha256": {n: sha(COPY / n) for n in changed}, "runs": runs, "originalInputsUnchanged": len(receipt["inputs"]), "syntheticAccountHome": str(COPY / "account-home"), "platformAdaptedSha256": hashlib.sha256(platform_adapted).hexdigest()}
(OUT / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
print(json.dumps({"exactRunMetadata": str(OUT / "metadata.json"), "failed": failed}))
sys.exit(101 if failed else 0)
