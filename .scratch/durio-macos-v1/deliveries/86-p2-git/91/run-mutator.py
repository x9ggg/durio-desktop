"""Run the mutator itself in isolated workers; retain receipts and raw tool reports."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import time

root = Path.cwd()
out = Path("/Users/nineofour/Durio-artifacts/p2-git-86/91")
runner = root / ".scratch/durio-macos-v1/deliveries/86-p2-git/91/mutation-runner.py"
sources = [
    ("capture", "apps/desktop/src-tauri/src/git_read/capture.rs"),
    ("precheck", "apps/desktop/src-tauri/src/restore/git_precheck.rs"),
    ("view", "apps/desktop/src/restoreGitView.ts"),
]
results = []
round_name = sys.argv[1] if len(sys.argv) > 1 else "2"
selected = set(sys.argv[2:])
for name, source in sources:
    if selected and name not in selected:
        continue
    if shutil.disk_usage(root).free < 4 * 1024 ** 3:
        raise RuntimeError("DISK_BELOW_4_GIB: report to coordinator")
    command = ["scripts/agent-checks/heavy.sh", "mutator", "--no-coverage", "--mutate-all",
        "--test-command", f"python3 {runner} {source}",
        "--timeout-factor", "3", "--max-workers", "1", "--verbose", source]
    started = time.time()
    log = out / f"mutator-{name}-{round_name}.log"
    with log.open("x") as stream:
        result = subprocess.run(command, cwd=root, stdout=stream, stderr=subprocess.STDOUT)
    results.append({"source": source, "argv": command, "exit": result.returncode,
        "started": started, "finished": time.time(), "log": str(log)})
    shutil.copytree(root / ".metrics", out / f"metrics-{name}-{round_name}")
    (out / f"mutator-runs-{round_name}.json").write_text(json.dumps(results, indent=2) + "\n")
    print(name, result.returncode, log, flush=True)
    if result.returncode not in [0, 3]:
        raise RuntimeError(f"{name}: mutation baseline or harness failed")
