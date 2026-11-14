"""Capture the agreed Run seam plus affected lifecycle regressions and protocol coverage."""
from pathlib import Path
import shutil
import subprocess
import sys

out = Path(sys.argv[1])
out.mkdir(parents=True)
Path("target/coverage/rust").mkdir(parents=True, exist_ok=True)
commands = [
    ["cargo", "llvm-cov", "clean", "--workspace"],
    ["cargo", "llvm-cov", "--no-report", "-p", "durio-desktop", "--",
     "git_effects", "run_manager::tests::an_ambiguous_git_operation_is_uncollected_without_blocking_the_tool", "run_manager::tests::files", "run_manager::tests::pause",
     "run_manager::tests::stop", "--test-threads", "4", "--color", "never"],
    ["cargo", "llvm-cov", "run", "--no-report", "-p", "durio-protocol",
     "--bin", "gen-ts", "--", "--check", "packages/protocol/src/index.ts"],
    ["cargo", "llvm-cov", "report", "--lcov", "--output-path", "target/coverage/rust/lcov.info"],
]
for command in commands:
    if shutil.disk_usage(".").free < 4 * 1024 ** 3:
        raise RuntimeError("DISK_BELOW_4_GIB: report to coordinator without cleanup")
    print("Running:", " ".join(command), flush=True)
    subprocess.run(command, check=True)
shutil.copy2("target/coverage/rust/lcov.info", out / "lcov.info")
