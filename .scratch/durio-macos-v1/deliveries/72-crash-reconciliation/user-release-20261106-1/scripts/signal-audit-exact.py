#!/usr/bin/env python3
"""One exact ignored signal fixture; list and observed test sets must both match."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
BASE = Path(__file__).resolve().parents[1]
binary = (ROOT / sys.argv[1]).resolve(strict=True)
out = (ROOT / sys.argv[2]).resolve()
assert binary.is_relative_to(ROOT / "target") and out.is_relative_to(BASE / "checks") and not out.exists()
metadata = json.loads((BASE / "checks/rust-coverage-integrated-1/metadata.json").read_text())
receipt = json.loads((BASE / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())
expected_sha = metadata["executableSha256"]
assert expected_sha == "6ff04907c9257824d5dd5b84beb9c11a53992126466c282d982ab80e0bcb5a6c"


def verify_sources():
    assert hashlib.sha256(binary.read_bytes()).hexdigest() == expected_sha
    for path, expected in receipt["inputs"].items():
        assert hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == expected, path


verify_sources()
out.mkdir()
name = "run_manager::tests::recovery::user_release::a_user_release_emits_no_signals_even_when_an_unrelated_pid_is_recorded_without_identity"
profiles = out / "profiles"
profiles.mkdir()
list_profiles = out / "profiles-list"
list_profiles.mkdir()
env = dict(os.environ, RUST_TEST_THREADS="4", CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", LLVM_PROFILE_FILE=str(list_profiles / "%p-%m.profraw"))
list_argv = [str(binary), name, "--exact", "--ignored", "--list", "--color", "never"]
listed = subprocess.run(list_argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
(out / "list.stdout.txt").write_bytes(listed.stdout)
(out / "list.stderr.txt").write_bytes(listed.stderr)
assert listed.returncode == 0
assert re.findall(r"^(\S+): test$", listed.stdout.decode(), re.M) == [name]
env["LLVM_PROFILE_FILE"] = str(profiles / "%p-%m.profraw")
source = BASE / "scripts/signal-spy-darwin.c"
library = out / "signal-spy.dylib"
sdk = subprocess.check_output(["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip()
compiler = subprocess.check_output(["xcrun", "--sdk", "macosx", "--find", "clang"], text=True).strip()
sdk_version = subprocess.check_output(["xcrun", "--sdk", "macosx", "--show-sdk-version"], text=True).strip()
compiler_version = subprocess.check_output([compiler, "--version"], text=True)
assert Path(sdk, "usr/include/dlfcn.h").is_file() and Path(compiler).is_file()
sdk_metadata = {}
for filename in ["SDKSettings.json", "SDKSettings.plist"]:
    path = Path(sdk, filename)
    if path.is_file():
        data = path.read_bytes()
        (out / filename).write_bytes(data)
        sdk_metadata[filename] = hashlib.sha256(data).hexdigest()
(out / "toolchain.json").write_text(json.dumps({"sdkPath": sdk, "sdkVersion": sdk_version, "compiler": compiler, "compilerVersion": compiler_version, "sdkMetadataSha256": sdk_metadata}, ensure_ascii=False, indent=2) + "\n")
compile_argv = [compiler, "-isysroot", sdk, "-dynamiclib", "-Wall", "-Wextra", "-Werror", str(source), "-o", str(library)]
compiled = subprocess.run(compile_argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
(out / "compile.stdout.txt").write_bytes(compiled.stdout)
(out / "compile.stderr.txt").write_bytes(compiled.stderr)
assert compiled.returncode == 0
with tempfile.TemporaryDirectory(prefix="durio-72-signal-exact-") as temporary:
    root = Path(temporary).resolve()
    env.update(DYLD_INSERT_LIBRARIES=str(library), DURIO_TEST_SIGNAL_MARKER=str(root / "active"), DURIO_TEST_SIGNAL_LOG=str(root / "signals.log"))
    argv = [str(binary), name, "--exact", "--ignored", "--color", "never"]
    result = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (out / "stdout.txt").write_bytes(result.stdout)
    (out / "stderr.txt").write_bytes(result.stderr)
    for filename, destination in [("signals.log", "confirmation-signals.txt"), ("signals.positive.log", "positive-control-signals.txt"), ("signals.window.json", "confirmation-window.json")]:
        path = root / filename
        if path.exists():
            (out / destination).write_bytes(path.read_bytes())
    record = {"argv": argv, "listArgv": list_argv, "binarySha256": expected_sha, "sourceSha256": hashlib.sha256(source.read_bytes()).hexdigest(), "librarySha256": hashlib.sha256(library.read_bytes()).hexdigest(), "compileArgv": compile_argv, "returncode": result.returncode, "compiledSourceReceipt": str(BASE / "checks/rust-coverage-receipt-integrated-1/receipt.json"), "scope": "positive own-PID signal0 probe first; separate confirmation marker covers confirm call through real lease availability; shutdown after marker removal"}
    (out / "metadata.json").write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n")
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    if result.returncode:
        sys.exit(result.returncode)
    observed = re.findall(r"^test (\S+) \.\.\. (\S+)$", result.stdout.decode(), re.M)
    assert observed == [(name, "ok")]
    assert re.search(r"test result: ok\. 1 passed; 0 failed; 0 ignored;", result.stdout.decode())
    window = json.loads((out / "confirmation-window.json").read_text())
    positive = (out / "positive-control-signals.txt").read_text()
    assert f"kill {window['pid']} 0" in positive.splitlines()
    assert (out / "confirmation-signals.txt").read_bytes() == b""
    assert window["positiveProbeStartedAt"] <= window["positiveProbeEndedAt"] <= window["confirmationStartedAt"] <= window["confirmationEndedAt"]
verify_sources()
