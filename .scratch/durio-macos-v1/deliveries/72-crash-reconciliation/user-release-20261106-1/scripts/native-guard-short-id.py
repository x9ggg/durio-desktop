#!/usr/bin/env python3
"""Compile the reviewed source overlay and execute only its three guard tests."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
OVERLAY = ROOT / "target/native72a-source-short-id-1"
OUT = ROOT / sys.argv[1]
assert OUT.parent == D / "checks" and not OUT.exists()
OUT.mkdir()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
receipt = json.loads((D / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())
binding = json.loads((D / "native-plan-short-id-1/source-binding.json").read_text())

def verify():
    for name, digest in receipt["inputs"].items():
        assert sha(ROOT / name) == digest, name
    for name, digest in binding["overlayHashes"].items():
        assert sha(OVERLAY / name) == digest, name
    for name, digest in receipt["inputs"].items():
        if name in binding["originalHashes"] or name == "Cargo.lock" or name.startswith(".scratch/"):
            continue
        assert sha(OVERLAY / name) == digest, name
    assert sha(OVERLAY / "apps/desktop/src-tauri/src/native72a_guard.rs") == binding["guardSha256"]

verify()
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4")
env.pop("RUSTC_WORKSPACE_WRAPPER", None)
compile_argv = ["cargo", "test", "--offline", "-p", "durio-desktop-native72a", "--no-run", "--message-format=json"]
compiled = subprocess.run(compile_argv, cwd=OVERLAY, env=env, capture_output=True)
(OUT / "compile.jsonl").write_bytes(compiled.stdout)
(OUT / "compile.stderr.txt").write_bytes(compiled.stderr)
if compiled.returncode:
    sys.stderr.buffer.write(compiled.stderr)
    sys.exit(compiled.returncode)
artifacts = [json.loads(line) for line in compiled.stdout.splitlines()]
binaries = [a["executable"] for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("profile", {}).get("test") and a.get("target", {}).get("name") == "durio-desktop-native72a"]
assert len(binaries) == 1, binaries
binary = binaries[0]
names = ["native72a_guard::tests::" + name for name in [
    "tauri_resolved_data_and_cache_must_both_match_the_allowlist_before_host_can_start",
    "wrong_or_absent_marker_refuses_the_resolved_paths_before_host_can_start",
    "symlinked_data_or_cache_cannot_escape_before_host_can_start",
    "the_synthetic_account_home_cannot_be_missing_redirected_or_rebound",
    "actual_control_socket_names_fit_short_home_but_long_and_multibyte_paths_are_refused",
]]
runs = []
for number, name in enumerate(names, 1):
    list_argv = [binary, name, "--exact", "--list", "--color", "never"]
    listed = subprocess.run(list_argv, cwd=OVERLAY, env=env, capture_output=True)
    (OUT / f"list-{number}.stdout.txt").write_bytes(listed.stdout)
    (OUT / f"list-{number}.stderr.txt").write_bytes(listed.stderr)
    assert listed.returncode == 0
    assert re.findall(r"^(.+): test$", listed.stdout.decode(), re.M) == [name]
    argv = [binary, name, "--exact", "--color", "never"]
    result = subprocess.run(argv, cwd=OVERLAY, env=env, capture_output=True)
    (OUT / f"test-{number}.stdout.txt").write_bytes(result.stdout)
    (OUT / f"test-{number}.stderr.txt").write_bytes(result.stderr)
    sys.stdout.buffer.write(result.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(result.stderr)
    observed = re.findall(r"^test (.+) \.\.\. (ok|FAILED|ignored)$", result.stdout.decode(), re.M)
    assert observed == [(name, "ok")], observed
    assert result.returncode == 0
    runs.append({"argv": argv, "listArgv": list_argv, "observed": observed, "returncode": result.returncode})
verify()
(OUT / "metadata.json").write_text(json.dumps({"compileArgv": compile_argv, "cwd": str(OVERLAY), "binary": binary, "binarySha256": sha(Path(binary)), "runs": runs, "guardSha256": binding["guardSha256"], "overlayLockSha256": sha(OVERLAY / "Cargo.lock"), "originalCompiledInputsExact": len(receipt["inputs"]), "scope": "five synthetic guard tests only; no Host, GUI, app data, models or credentials"}, indent=2) + "\n")
