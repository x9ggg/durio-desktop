"""只在复制的平台 crate 中精确变异，保留标准证据并恢复原字节。"""
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
DELIVERY = ROOT / ".scratch/durio-macos-v1/deliveries/64-interactive-terminal/isolated-session-2026-11-06"
WORKSPACE = ROOT / "target/64-isolated-mutation-workspace"
SOURCE = WORKSPACE / "crates/platform/src/macos.rs"
ENV = os.environ.copy()
ENV.update(CARGO_TARGET_DIR=str(ROOT / "target/mutator-target"), CARGO_INCREMENTAL="0", RUST_TEST_THREADS="4")


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def run(directory, tag, test, phase):
    plan = {
        "argv": ["cargo", "test", "-p", "durio-platform", *test, "--", "--exact", "--color", "never", "--show-output"],
        "parser": "cargo", "phase": phase,
        "inputs": ["crates/platform", "Cargo.toml", "Cargo.lock"],
        "expectedTests": [test[-1]], "timeoutMs": 180000,
        "environment": "macOS arm64；RUST_TEST_THREADS=4；仅复制的平台crate；本树共享暖target/mutator-target；独立session公开自查或纯errno分类，不向缺失PID发信号；没有执行超时或清理信号",
    }
    plan_path = directory / f"{tag}.plan.json"
    write_json(plan_path, plan)
    result = subprocess.run(["pnpm", "--silent", "check:evidence", "run", str(plan_path), str(directory / tag)], cwd=WORKSPACE, env=ENV, capture_output=True, text=True)
    (directory / f"{tag}.runner.txt").write_text(result.stdout + result.stderr)
    receipt = json.loads((directory / tag / "receipt.json").read_text())
    print(directory.name, tag, receipt["verdict"], flush=True)
    return receipt


original = SOURCE.read_bytes()
assert original == (ROOT / "crates/platform/src/macos.rs").read_bytes()
cases = [
    ("positive-pid-filter", ["--test", "session_members", "the_callers_session_lists_the_caller_as_a_positive_process"],
     "                .filter(|pid| *pid > 0)\n", "", "querying the caller's session must not inspect PID 0 as the caller"),
    ("esrch-false-to-true", ["--lib", "macos::tests::a_signal_error_proves_absence_only_for_esrch"],
     "if error.raw_os_error() == Some(libc::ESRCH) {\n        Ok(false)",
     "if error.raw_os_error() == Some(libc::ESRCH) {\n        Ok(true)", "ESRCH is absence, never successful signal delivery"),
    ("esrch-guard-equality", ["--lib", "macos::tests::a_signal_error_proves_absence_only_for_esrch"],
     "if error.raw_os_error() == Some(libc::ESRCH) {",
     "if error.raw_os_error() != Some(libc::ESRCH) {", "called `Result::unwrap()` on an `Err` value: Os { code: 3"),
]
for name, test, old, new, diagnostic in cases:
    if sys.argv[1:] and name not in sys.argv[1:]:
        continue
    directory = DELIVERY / "checks/canonical-2" / name
    directory.mkdir(parents=True)
    baseline = run(directory, "baseline", test, "green")
    assert baseline["verdict"] == "PASS", (name, baseline["verdict"])
    text = original.decode()
    assert text.count(old) == 1
    mutant = text.replace(old, new).encode()
    (directory / "mutant.diff").write_text("".join(difflib.unified_diff(text.splitlines(True), mutant.decode().splitlines(True), fromfile="crates/platform/src/macos.rs", tofile="crates/platform/src/macos.rs")))
    try:
        SOURCE.write_bytes(mutant)
        os.utime(SOURCE, None)
        receipt = run(directory, "mutant", test, "mutant")
    finally:
        SOURCE.write_bytes(original)
        os.utime(SOURCE, None)
    assert SOURCE.read_bytes() == original
    comparison = {"baseline": str(directory / "baseline/receipt.json"), "mutant": str(directory / "mutant/receipt.json"), "changedInputs": ["crates/platform/src/macos.rs"], "failureContains": [diagnostic]}
    write_json(directory / "comparison.json", comparison)
    result = subprocess.run(["pnpm", "--silent", "check:evidence", "compare", str(directory / "comparison.json"), str(directory / "report.json")], cwd=WORKSPACE, env=ENV, capture_output=True, text=True)
    (directory / "comparison.runner.txt").write_text(result.stdout + result.stderr)
    report = json.loads((directory / "report.json").read_text())
    write_json(directory / "restored-source.json", {"originalSha256": hashlib.sha256(original).hexdigest(), "restoredSha256": hashlib.sha256(SOURCE.read_bytes()).hexdigest(), "ownerSha256": hashlib.sha256((ROOT / "crates/platform/src/macos.rs").read_bytes()).hexdigest(), "touchedAfterRestore": True})
    print(name, report["verdict"], report.get("killedBy"), flush=True)
    assert report["verdict"] == "KILLED", report
    restored = run(directory, "restored", test, "green")
    assert restored["verdict"] == "PASS", restored["verdict"]
