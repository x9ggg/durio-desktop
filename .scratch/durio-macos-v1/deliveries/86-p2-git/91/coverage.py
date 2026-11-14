"""Collect host-interface coverage and preserve the raw evidence outside the worktree."""
from pathlib import Path
import json
import shutil
import subprocess
import sys

out = Path("/Users/nineofour/Durio-artifacts/p2-git-86/91")
suffix = sys.argv[1] if len(sys.argv) > 1 else ""
if shutil.disk_usage(Path.cwd()).free < 4 * 1024 ** 3:
    raise RuntimeError("DISK_BELOW_4_GIB: report to coordinator")
plan = json.loads((out / "green-rust-plan.json").read_text())
plan["argv"] = ["cargo", "llvm-cov", "--no-report", "-p", "durio-desktop", *plan["argv"][4:]]
plan_path = out / f"coverage-rust{suffix}-plan.json"
plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
Path("target/coverage/rust").mkdir(parents=True, exist_ok=True)
commands = [
    ["cargo", "llvm-cov", "clean", "--workspace"],
    ["pnpm", "check:evidence", "run", str(plan_path), str(out / f"coverage-rust{suffix}")],
    ["cargo", "llvm-cov", "run", "--no-report", "-p", "durio-protocol", "--bin", "gen-ts", "--", "--check", "packages/protocol/src/index.ts"],
    ["cargo", "llvm-cov", "report", "--lcov", "--output-path", "target/coverage/rust/lcov.info"],
]
for command in commands:
    print("Running:", " ".join(command), flush=True)
    subprocess.run(command, check=True)
shutil.copy2("target/coverage/rust/lcov.info", out / f"coverage-rust{suffix}/lcov.info")
