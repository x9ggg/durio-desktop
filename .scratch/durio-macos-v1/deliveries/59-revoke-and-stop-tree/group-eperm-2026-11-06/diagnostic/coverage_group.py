"""Instrument only the real platform lib-test harness; preserve all raw outputs."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[6]
DELIVERY = Path(__file__).resolve().parents[1]
RAW = DELIVERY / "checks/coverage-raw-1"
RAW.mkdir()
profiles = RAW / "profiles"
profiles.mkdir()
wrapper = RAW / "instrument-platform-test.py"
wrapper.write_text(
    "#!/usr/bin/env python3\nimport os, sys\n"
    "args = sys.argv[1:]\n"
    "if '--test' in args and '--crate-name' in args and args[args.index('--crate-name') + 1] == 'durio_platform':\n"
    "    args += ['-C', 'instrument-coverage']\n"
    "os.execv(args[0], args)\n"
)
wrapper.chmod(0o700)
env = dict(
    os.environ,
    CARGO_TARGET_DIR=str(ROOT / "target"),
    LLVM_PROFILE_FILE=str(profiles / "%p-%m.profraw"),
    RUSTC_WORKSPACE_WRAPPER=str(wrapper),
)
command = [
    "cargo", "test", "-p", "durio-platform", "--lib", "--no-run",
    "--message-format=json",
]
compiled = subprocess.run(
    command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE
)
(RAW / "compile.jsonl").write_bytes(compiled.stdout)
(RAW / "compile.stderr.txt").write_bytes(compiled.stderr)
if compiled.returncode:
    sys.stdout.buffer.write(compiled.stdout)
    sys.stderr.buffer.write(compiled.stderr)
    sys.exit(compiled.returncode)
artifacts = []
for line in compiled.stdout.splitlines():
    record = json.loads(line)
    if (record.get("reason") == "compiler-artifact"
            and record.get("profile", {}).get("test")
            and record.get("target", {}).get("name") == "durio_platform"):
        artifacts.append(record["executable"])
assert len(artifacts) == 1, artifacts
executable = Path(artifacts[0])
checked_binary = RAW / "platform-group-harness"
subprocess.run(["/bin/cp", "-c", str(executable), str(checked_binary)], check=True)
test = [
    str(executable), "group::tests::", "--color", "never", "--test-threads=2",
]
checked = subprocess.run(test, cwd=ROOT, env=env)
if checked.returncode:
    sys.exit(checked.returncode)
sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
version = subprocess.check_output(["rustc", "-vV"], text=True)
host = next(line.split(": ", 1)[1] for line in version.splitlines() if line.startswith("host: "))
llvm = Path(sysroot) / "lib/rustlib" / host / "bin"
profile = RAW / "harness.profdata"
subprocess.run([
    str(llvm / "llvm-profdata"), "merge", "-sparse",
    *map(str, profiles.glob("*.profraw")), "-o", str(profile),
], check=True)
report = RAW / "harness.lcov"
with report.open("wb") as output:
    subprocess.run([
        str(llvm / "llvm-cov"), "export", "--format=lcov",
        "--instr-profile=" + str(profile), str(checked_binary),
    ], stdout=output, check=True)
current = ROOT / "target/coverage/rust/lcov.info"
current.parent.mkdir(parents=True, exist_ok=True)
if current.exists():
    shutil.copyfile(current, RAW / "inherited-lcov.info")
shutil.copyfile(report, current)
metadata = {
    "compile": command,
    "test": test,
    "rustc": version,
    "executable": str(executable),
    "executableSha256": hashlib.sha256(checked_binary.read_bytes()).hexdigest(),
    "sourceSha256": hashlib.sha256((ROOT / "crates/platform/src/group.rs").read_bytes()).hexdigest(),
    "wrapperSha256": hashlib.sha256(wrapper.read_bytes()).hexdigest(),
    "lcovSha256": hashlib.sha256(report.read_bytes()).hexdigest(),
    "method": "only actual durio_platform lib test harness instrumented; group tests only; dependencies not instrumented",
}
(RAW / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
