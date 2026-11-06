#!/usr/bin/env python3
"""Seed only the approved new native data using the adapted hot harness."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
BASE = Path("/private/tmp/durio-t72-user-release-20261106-1")
OUT = D / "checks/native-short-id-seed-1"
assert not OUT.exists()
OUT.mkdir()
binding = json.loads((D / "checks/native-bundle-short-id-prepared-1/binding.json").read_text())
compiled = json.loads((D / "checks/native-guard-short-id-1/metadata.json").read_text())
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
for name, digest in binding["fileSha256"].items():
    assert sha(Path(name)) == digest, name
binary = Path(json.loads((D / "native-plan-short-id-1/compiled-source-binding.json").read_text())["guardBinary"])
assert sha(binary) == compiled["binarySha256"]
data = Path(binding["marker"]["appData"])
assert list(data.iterdir()) == [], "fresh native data must be empty before this seed"
name = "run_manager::tests::recovery::user_release::seed_a_synthetic_user_release_record_for_native_inspection"
env = {"HOME": "/private/tmp/t72a1/home", "PATH": "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin", "RUST_TEST_THREADS": "4", "DURIO_NATIVE72A_DATA": str(data), "DURIO_NATIVE72A_WORKSPACE": str(BASE / "workspace")}
list_argv = [str(binary), name, "--exact", "--ignored", "--list", "--color", "never"]
listed = subprocess.run(list_argv, cwd=BASE, env=env, capture_output=True)
(OUT / "list.stdout.txt").write_bytes(listed.stdout)
(OUT / "list.stderr.txt").write_bytes(listed.stderr)
assert listed.returncode == 0 and re.findall(r"^(.+): test$", listed.stdout.decode(), re.M) == [name]
argv = [str(binary), name, "--exact", "--ignored", "--color", "never"]
result = subprocess.run(argv, cwd=BASE, env=env, capture_output=True)
(OUT / "stdout.txt").write_bytes(result.stdout)
(OUT / "stderr.txt").write_bytes(result.stderr)
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
assert result.returncode == 0
assert re.findall(r"^test (.+) \.\.\. (ok|FAILED|ignored)$", result.stdout.decode(), re.M) == [(name, "ok")]
assert sha(binary) == compiled["binarySha256"]
(OUT / "metadata.json").write_text(json.dumps({"argv": argv, "listArgv": list_argv, "binarySha256": sha(binary), "environment": env, "sourceBinding": str(D / "native-plan-short-id-1/compiled-source-binding.json"), "accountHome": binding["accountHome"], "scope": "only synthetic historical records; seed never starts a command/model or the native app"}, indent=2) + "\n")
