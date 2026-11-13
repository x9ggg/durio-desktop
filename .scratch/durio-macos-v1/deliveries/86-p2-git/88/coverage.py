"""Collect host-interface and protocol-generator coverage without running the App."""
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
     "git_read::tests", "file_watch::tests", "--color", "never"],
    ["cargo", "llvm-cov", "run", "--no-report", "-p", "durio-protocol",
     "--bin", "gen-ts", "--", "--check", "packages/protocol/src/index.ts"],
    ["cargo", "llvm-cov", "report", "--lcov", "--output-path", "target/coverage/rust/lcov.info"],
]
for command in commands:
    print("Running:", " ".join(command), flush=True)
    subprocess.run(command, check=True)
shutil.copy2("target/coverage/rust/lcov.info", out / "lcov.info")
