"""只插桩本包真实测试 harness，复用普通依赖；LLVM 原始材料独立保存。"""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[6]
BASE = Path(__file__).resolve().parents[1]
RAW = BASE / "checks/coverage-raw-2"
RAW.mkdir()
profiles = RAW / "profiles"
profiles.mkdir()
wrapper = RAW / "instrument-host-test.py"
wrapper.write_text(
    "#!/usr/bin/env python3\nimport os, sys\n"
    "args = sys.argv[1:]\n"
    "if '--test' in args and '--crate-name' in args and args[args.index('--crate-name') + 1] == 'durio_desktop':\n"
    "    args += ['-C', 'instrument-coverage']\n"
    "os.execv(args[0], args)\n"
)
wrapper.chmod(0o700)
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), LLVM_PROFILE_FILE=str(profiles / "%p-%m.profraw"), RUSTC_WORKSPACE_WRAPPER=str(wrapper))
command = ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
compiled = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
(RAW / "compile.jsonl").write_bytes(compiled.stdout)
(RAW / "compile.stderr.txt").write_bytes(compiled.stderr)
if compiled.returncode:
    sys.stdout.buffer.write(compiled.stdout)
    sys.stderr.buffer.write(compiled.stderr)
    sys.exit(compiled.returncode)
artifacts = []
for line in compiled.stdout.splitlines():
    record = json.loads(line)
    if record.get("reason") == "compiler-artifact" and record.get("profile", {}).get("test") and record.get("target", {}).get("name") == "durio-desktop":
        artifacts.append(record["executable"])
assert len(artifacts) == 1, artifacts
executable = artifacts[0]
test = [executable, "supervisor::tests::each_probe_needs_every_part_of_its_expected_outcome", "--exact", "--color", "never"]
checked = subprocess.run(test, cwd=ROOT, env=env)
if checked.returncode:
    sys.exit(checked.returncode)
sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
version = subprocess.check_output(["rustc", "-vV"], text=True)
host = next(line.split(": ", 1)[1] for line in version.splitlines() if line.startswith("host: "))
llvm = Path(sysroot) / "lib/rustlib" / host / "bin"
profile = RAW / "harness.profdata"
subprocess.run([str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles.glob("*.profraw")), "-o", str(profile)], check=True)
with (RAW / "harness.lcov").open("wb") as output:
    subprocess.run([str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile=" + str(profile), executable], stdout=output, check=True)
metadata = {
    "compile": command,
    "test": test,
    "rustc": version,
    "cargo": subprocess.check_output(["cargo", "--version"], text=True),
    "llvmCov": subprocess.check_output([str(llvm / "llvm-cov"), "--version"], text=True),
    "executableSha256": hashlib.sha256(Path(executable).read_bytes()).hexdigest(),
    "sourceSha256": hashlib.sha256((ROOT / "apps/desktop/src-tauri/src/supervisor.rs").read_bytes()).hexdigest(),
    "method": "actual durio-desktop test harness only; dependencies are not instrumented; exact existing each_probe covers actual refused None/Code0/nonzeroCode/Signal",
    "wrapper": str(wrapper),
    "wrapperSha256": hashlib.sha256(wrapper.read_bytes()).hexdigest(),
}
(RAW / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
