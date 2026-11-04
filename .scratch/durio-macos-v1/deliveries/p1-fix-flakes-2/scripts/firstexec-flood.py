# 持续制造「新文件首次 exec」：K 个线程各自循环写出新脚本并 exec 一次，直到 STOP 文件出现；每轮记录耗时。
# usage: firstexec-flood.py DIR K LOG STOPFILE
import os, subprocess, sys, threading, time, uuid
d, k, log, stop = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
os.makedirs(d, exist_ok=True)
lock = threading.Lock(); out = open(log, "a")
def worker():
    while not os.path.exists(stop):
        p = os.path.join(d, f"g{uuid.uuid4().hex}")
        with open(p, "w") as f: f.write("#!/bin/sh\nexit 0\n")
        os.chmod(p, 0o755)
        t = time.monotonic(); subprocess.run([p], env={}); a = time.monotonic() - t
        os.unlink(p)
        with lock: out.write(f"{time.strftime('%T')} first={a:.3f}\n"); out.flush()
ts = [threading.Thread(target=worker) for _ in range(k)]
for t in ts: t.start()
for t in ts: t.join()
