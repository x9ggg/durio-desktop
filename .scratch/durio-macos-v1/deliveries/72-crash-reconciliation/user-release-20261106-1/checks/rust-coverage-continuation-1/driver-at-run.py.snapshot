#!/usr/bin/env python3
"""Run only the three unfinished scopes with the exact already-compiled harness."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
BASE = Path(__file__).resolve().parents[1]
OUT = BASE / "checks/rust-coverage-continuation-1"
binding = json.loads((OUT / "binding.json").read_text())
scopes = json.loads((OUT / "scopes.json").read_text())
receipt = json.loads((ROOT / binding["sourceSnapshotReceipt"]).read_text())
binary = Path(binding["binary"])
assert hashlib.sha256(binary.read_bytes()).hexdigest() == binding["binarySha256"]
for path, expected in receipt["inputs"].items():
    assert hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == expected, path
profiles = OUT / "profiles"
assert not profiles.exists()
profiles.mkdir()
env = dict(os.environ, RUST_TEST_THREADS="4", CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", LLVM_PROFILE_FILE=str(profiles / "%p-%m.profraw"))
results = []
for number, scope in enumerate(scopes, 1):
    argv = [str(binary), scope["filter"], "--color", "never"]
    result = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (OUT / f"tests-{number}.stdout.txt").write_bytes(result.stdout)
    (OUT / f"tests-{number}.stderr.txt").write_bytes(result.stderr)
    sys.stdout.buffer.write(result.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(result.stderr)
    summary = re.search(rb"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored", result.stdout)
    expected_hit = all(re.search(r"^test " + re.escape(name) + r" \.\.\. ok$", result.stdout.decode(), re.M) for name in scope["expected"])
    results.append({"argv": argv, "exitCode": result.returncode, "summary": None if summary is None else summary.group(0).decode(), "allExpectedPassed": expected_hit})
    (OUT / "runs.json").write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n")
    if result.returncode or summary is None or int(summary.group(1)) == 0 or not expected_hit:
        sys.exit(1)
assert hashlib.sha256(binary.read_bytes()).hexdigest() == binding["binarySha256"]
for path, expected in receipt["inputs"].items():
    assert hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == expected, path
