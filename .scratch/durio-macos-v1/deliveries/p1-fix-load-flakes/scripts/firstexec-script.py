# 新写出的 shell 脚本首次 exec 与再次 exec 的耗时（与授权用例里的 tools/bin/greet 同形）。usage: firstexec-script.py N DIR
import os, subprocess, sys, time
n, d = int(sys.argv[1]), sys.argv[2]
os.makedirs(d, exist_ok=True)
def run(p):
    t = time.monotonic(); subprocess.run([p], stdout=subprocess.DEVNULL, env={}); return time.monotonic() - t
for i in range(n):
    p = os.path.join(d, f"greet{i}")
    with open(p, "w") as f: f.write("#!/bin/sh\necho GREETING_FROM_TOOL\n")
    os.chmod(p, 0o755)
    a = run(p); b = run(p)
    print(f"{time.strftime('%T')} load1={os.getloadavg()[0]:.1f} first={a:.3f}s second={b:.3f}s", flush=True)
