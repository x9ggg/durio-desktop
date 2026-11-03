# 测量新复制的监督器二进制首次 exec 与再次 exec 的耗时；进程因缺少环境变量立即退出。usage: firstexec.py N OUTFILE
import os, shutil, subprocess, sys, tempfile, time
SUP = "/Users/nineofour/.codex/worktrees/durio-p1-fix-pause-flake/Durio-desktop/target/debug/durio-supervisor"
n, out = int(sys.argv[1]), sys.argv[2]
d = tempfile.mkdtemp(dir=os.path.dirname(os.path.abspath(out)))
def run(p):
    t = time.monotonic(); subprocess.run([p], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={}); return time.monotonic() - t
with open(out, "a") as f:
    for i in range(n):
        p = os.path.join(d, f"s{i}"); shutil.copy2(SUP, p)
        a = run(p); b = run(p)
        f.write(f"{time.strftime('%T')} load1={os.getloadavg()[0]:.1f} first={a:.3f}s second={b:.3f}s\n"); f.flush()
shutil.rmtree(d)
