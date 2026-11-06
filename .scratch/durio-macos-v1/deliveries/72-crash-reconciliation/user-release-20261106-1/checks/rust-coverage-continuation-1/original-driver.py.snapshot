#!/usr/bin/env python3
"""72-A 的真实 host-only LLVM 覆盖；每次新输出目录，保留编译/运行/原始 profile。"""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
OUT = (ROOT / sys.argv[1]).resolve()
assert OUT.is_relative_to(ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1/checks") and not OUT.exists()
OUT.mkdir()
profiles = OUT / "profiles"
profiles.mkdir()
wrapper = Path(__file__).with_name("instrument-host-test.py")
wrapper.chmod(0o700)
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4", LLVM_PROFILE_FILE=str(profiles / "%p-%m.profraw"), RUSTC_WORKSPACE_WRAPPER=str(wrapper))
compile_argv = ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
compiled = subprocess.run(compile_argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
(OUT / "compile.jsonl").write_bytes(compiled.stdout)
(OUT / "compile.stderr.txt").write_bytes(compiled.stderr)
if compiled.returncode:
    sys.stdout.buffer.write(compiled.stdout)
    sys.stderr.buffer.write(compiled.stderr)
    sys.exit(compiled.returncode)
artifacts = [json.loads(line) for line in compiled.stdout.splitlines()]
executables = [a["executable"] for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("profile", {}).get("test") and a.get("target", {}).get("name") == "durio-desktop"]
assert len(executables) == 1, executables
executable = executables[0]
if len(sys.argv) > 2 and sys.argv[2] == "--compile-only":
    metadata = {"compile": compile_argv, "executable": executable, "executableSha256": hashlib.sha256(Path(executable).read_bytes()).hexdigest(), "wrapperSha256": hashlib.sha256(wrapper.read_bytes()).hexdigest(), "purpose": "host-only compile for an exact RED; no test has run and no coverage is claimed"}
    (OUT / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(metadata))
    sys.exit(0)
filters = ["run_manager::tests::recovery::", "store::process_release::tests::", "store::recovery::tests::", "review::tests::", "restore::tests::", "store::terminals::tests::", "store::tools::tests::", "store::turns::tests::a_continued_run_reads_back_its_turn_pause_stop_and_unsettled_processes_from_their_own_columns", "store::startup::tests::a_ticket_72_version_33_fork_is_refused_without_changing_its_schema_or_records"]
checks = []
failed = 0
for number, selected in enumerate(filters, 1):
    argv = [executable, selected, "--color", "never"]
    result = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (OUT / f"tests-{number}.stdout.txt").write_bytes(result.stdout)
    (OUT / f"tests-{number}.stderr.txt").write_bytes(result.stderr)
    sys.stdout.buffer.write(result.stdout)
    sys.stdout.flush()
    sys.stderr.buffer.write(result.stderr)
    summary = re.search(rb"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored", result.stdout)
    checks.append({"argv": argv, "returncode": result.returncode, "summary": None if summary is None else summary.group(0).decode()})
    if result.returncode or summary is None or int(summary.group(1)) == 0:
        failed = result.returncode or 1
        break
sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
version = subprocess.check_output(["rustc", "-vV"], text=True)
host = next(line.split(": ", 1)[1] for line in version.splitlines() if line.startswith("host: "))
llvm = Path(sysroot) / "lib/rustlib" / host / "bin"
profile = OUT / "harness.profdata"
subprocess.run([str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles.glob("*.profraw")), "-o", str(profile)], check=True)
with (OUT / "harness.lcov").open("wb") as report:
    subprocess.run([str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile=" + str(profile), executable], stdout=report, check=True)
metadata = {"compile": compile_argv, "checks": checks, "executable": executable, "executableSha256": hashlib.sha256(Path(executable).read_bytes()).hexdigest(), "wrapperSha256": hashlib.sha256(wrapper.read_bytes()).hexdigest(), "rustc": version, "cargo": subprocess.check_output(["cargo", "--version"], text=True), "method": "actual durio_desktop --test only; ordinary dependencies reused; RUST_TEST_THREADS4 CARGO_INCREMENTAL0 CARGO_BUILD_JOBS2; new synthetic Host data and controlled fixtures"}
(OUT / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
sys.exit(failed)
