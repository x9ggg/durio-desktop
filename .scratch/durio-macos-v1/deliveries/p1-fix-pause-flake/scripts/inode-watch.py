# 整包运行期间每 5 ms 读一次监督器二进制的 inode，记下每次替换（或缺失）相对运行开始的时刻。
# 被测进程按 cargo test 的方式运行（CARGO=真实 cargo）。usage: inode-watch.py OUTDIR RUNS
import os, shutil, subprocess, sys, threading, time, glob
ROOT = "/Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop"
SUP = f"{ROOT}/target/debug/durio-supervisor"
out, runs = sys.argv[1], int(sys.argv[2]); os.makedirs(out)
bins = [p for p in glob.glob(f"{ROOT}/target/debug/deps/durio_desktop-*") if os.access(p, os.X_OK) and "." not in os.path.basename(p)]
BIN = max(bins, key=os.path.getmtime)
env = dict(os.environ, CARGO=shutil.which("cargo") or os.path.expanduser("~/.cargo/bin/cargo"))
summary = []
for r in range(1, runs + 1):
    events, done = [], threading.Event()
    def ino():
        try: return os.stat(SUP).st_ino
        except FileNotFoundError: return None
    def watch(t0):
        last = ino()
        while not done.is_set():
            now = ino()
            if now != last:
                events.append((time.monotonic() - t0, last, now)); last = now
            time.sleep(0.005)
    t0 = time.monotonic(); th = threading.Thread(target=watch, args=(t0,)); th.start()
    with open(f"{out}/r{r}.txt", "w") as f:
        rc = subprocess.run([BIN], cwd=f"{ROOT}/apps/desktop/src-tauri", env=env, stdout=f, stderr=subprocess.STDOUT).returncode
    done.set(); th.join(); total = time.monotonic() - t0
    line = f"r{r}: exit={rc} duration={total:.1f}s replacements={sum(1 for e in events if e[2] is not None)} missing-observed={sum(1 for e in events if e[2] is None)} at=" + ",".join(f"{e[0]:.2f}s" for e in events)
    summary.append(line); print(line, flush=True)
open(f"{out}/summary.txt", "w").write(f"binary={BIN}\n" + "\n".join(summary) + "\n")
