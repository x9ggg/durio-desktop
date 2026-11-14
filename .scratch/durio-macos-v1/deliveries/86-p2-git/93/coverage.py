"""Collect real host/helper coverage in this ticket's private instrumented target."""
from pathlib import Path
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import sys

root = Path.cwd()
out = Path(sys.argv[1])
out.mkdir(parents=True)
target = root / "target/coverage-build-93"
env = dict(os.environ, CARGO_LLVM_COV_TARGET_DIR=str(target))
prior = out / "prior-profiles"
prior.mkdir()
for profile in [*root.glob("default_*.profraw"), *target.rglob("*.profraw")]:
    shutil.copy2(profile, prior / str(profile.relative_to(root)).replace("/", "__"))
    profile.unlink()
before = set(root.glob("default_*.profraw"))


def run(argv, environment=env):
    if shutil.disk_usage(root).free < 4 * 1024**3:
        raise RuntimeError("DISK_BELOW_4_GIB: notify coordinator; no automatic cleanup")
    print("Running:", shlex.join(argv), flush=True)
    subprocess.run(argv, cwd=root, env=environment, check=True)


run(["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], os.environ)
shown = subprocess.check_output(["cargo", "llvm-cov", "show-env"], cwd=root, env=env, text=True)
(out / "instrumentation-env.txt").write_text(shown)
instrumented = dict(env)
for line in shown.splitlines():
    if "=" in line:
        key, value = line.split("=", 1)
        instrumented[key] = shlex.split(value)[0]
run(["cargo", "build", "-p", "durio-supervisor", "--target-dir", str(target)], instrumented)
env["DURIO_TEST_SUPERVISOR"] = str(target / "debug/durio-supervisor")
run(["cargo", "llvm-cov", "--no-report", "-p", "durio-desktop", "--",
     "git_panel::tests::", "git_read::", "terminal::tests::", "host::tests::",
     "store::batches::tests::", "--color", "never"])
run(["cargo", "llvm-cov", "--no-report", "-p", "durio-supervisor", "--test", "supervisor",
     "--", "--color", "never"])
run(["cargo", "llvm-cov", "run", "--no-report", "-p", "durio-protocol", "--bin", "gen-ts",
     "--", "--check", "packages/protocol/src/index.ts"])
# The host deliberately clears the helper's environment, so its instrumented
# binary writes Rust's default profile in the inherited working directory.
raw = out / "profiles"
raw.mkdir()
for profile in sorted(set(root.glob("default_*.profraw")) - before):
    shutil.copy2(profile, raw / profile.name)
    shutil.copy2(profile, target / profile.name)
for profile in target.rglob("*.profraw"):
    shutil.copy2(profile, raw / profile.name)
lcov = root / "target/coverage/rust/lcov.info"
lcov.parent.mkdir(parents=True, exist_ok=True)
run(["cargo", "llvm-cov", "report", "--lcov", "--output-path", str(lcov)])
shutil.copy2(lcov, out / "lcov.info")
objects = out / "objects"
objects.mkdir()
for binary in [target / "debug/durio-supervisor", *(target / "debug/deps").iterdir()]:
    if binary.is_file() and not binary.suffix and os.access(binary, os.X_OK):
        subprocess.run(["cp", "-c", str(binary), str(objects / binary.name)], check=True)
manifest = {str(path.relative_to(out)): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in out.rglob("*") if path.is_file()}
(out / "sha256.json").write_text(json.dumps(manifest, indent=2) + "\n")
