"""票 62 剩余位点：mutator 原算法、单 worker、共享本树热 target、只逐 PID TERM。"""
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import time

W = Path.cwd()
assert W == Path("/Users/nineofour/.codex/worktrees/durio-p1-fix-62-sweep/Durio-desktop")
D = W / ".scratch/durio-macos-v1/deliveries/62-version-bound-review/sweep-fix-2026-11-06"
file, name = sys.argv[1:]
assert file in {"apps/desktop/src-tauri/src/store/review.rs", "apps/desktop/src-tauri/src/run_manager.rs"}
attrs = json.loads((W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/attrib-1d17fb81.json").read_text())
sites = [s for s in attrs[file]["sites"] if s["ticket"] == "62"]
lines = sorted({s["line"] for s in sites})
original = (W / file).read_bytes()
assert original == subprocess.run(["git", "show", f"1d17fb81:{file}"], capture_output=True, check=True).stdout
out = D / "checks" / f"{name}.txt"
assert not out.exists()
env = dict(os.environ, CARGO_TARGET_DIR=str(W / "target"), CARGO_INCREMENTAL="0", MS_ROOT=str(W), MS_LOG=str(out.with_suffix(".jsonl")), MS_REL=file, MS_LIMIT="900")
# 仅合成 Review/Restore/批次测试，不运行 Supervisor/fork 风暴夹具或原生宿主。
test = ["cargo", "test", "-p", "durio-desktop", "--", "review::", "restore::", "store::batches::", "--test-threads=1", "--color", "never"]
argv = [sys.executable, str(D / "scripts/mutator-safe.py"), "--no-coverage", "--mutate-all", "--timeout-factor", "60", "--max-workers", "1", "--lines", ",".join(map(str, lines)), "--test-command", shlex.join(test), file]
started = time.monotonic()
with out.open("w") as h:
    h.write(f"# HEAD {subprocess.run(['git','rev-parse','HEAD'],capture_output=True,text=True,check=True).stdout.strip()}; ticket 62; {len(sites)} attributed sites\n")
    h.write(f"# CARGO_TARGET_DIR={env['CARGO_TARGET_DIR']} CARGO_INCREMENTAL=0; 60x; 1 worker\n")
    h.write(f"# {shlex.join(argv)}\n");h.flush()
    p = subprocess.run(argv, env=env, stdout=h, stderr=subprocess.STDOUT)
    assert (W / file).read_bytes() == original
    os.utime(W / file, None)
    h.write(f"\n# exit={p.returncode}; seconds={time.monotonic()-started:.2f}; restored_sha256={hashlib.sha256(original).hexdigest()}\n")
log = out.with_suffix(".jsonl")
assert not any(json.loads(l)["event"] == "BLOCKED" for l in log.read_text().splitlines())
print(out, p.returncode, f"{time.monotonic()-started:.2f}s", flush=True)
