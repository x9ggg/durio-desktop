# K 个线程同时各自写出一个新脚本并首次 exec，测每个的耗时；再各自二次 exec。usage: firstexec-burst.py DIR K...
import os, subprocess, sys, threading, time, uuid
d = sys.argv[1]; os.makedirs(d, exist_ok=True)
def one(res, i):
    p = os.path.join(d, f"g{uuid.uuid4().hex}")
    with open(p, "w") as f: f.write("#!/bin/sh\necho GREETING_FROM_TOOL\n")
    os.chmod(p, 0o755)
    t = time.monotonic(); subprocess.run([p], stdout=subprocess.DEVNULL, env={}); a = time.monotonic() - t
    t = time.monotonic(); subprocess.run([p], stdout=subprocess.DEVNULL, env={}); b = time.monotonic() - t
    res[i] = (a, b)
for k in map(int, sys.argv[2:]):
    res = [None] * k
    ts = [threading.Thread(target=one, args=(res, i)) for i in range(k)]
    t0 = time.monotonic()
    for t in ts: t.start()
    for t in ts: t.join()
    firsts = sorted(r[0] for r in res); seconds = sorted(r[1] for r in res)
    print(f"{time.strftime('%T')} load1={os.getloadavg()[0]:.1f} K={k} wall={time.monotonic()-t0:.2f}s first: median={firsts[k//2]:.3f} max={firsts[-1]:.3f}  second: median={seconds[k//2]:.3f} max={seconds[-1]:.3f}", flush=True)
