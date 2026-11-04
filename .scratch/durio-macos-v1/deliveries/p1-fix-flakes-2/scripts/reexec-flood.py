# 对照：与 firstexec-flood.py 同样的线程数与进程启动频率，但每个线程反复 exec 同一个已执行过的脚本（没有新文件首次 exec）。
# usage: reexec-flood.py DIR K LOG STOPFILE
import os, subprocess, sys, threading, time, uuid
d, k, log, stop = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
os.makedirs(d, exist_ok=True)
lock = threading.Lock(); out = open(log, "a")
def worker():
    p = os.path.join(d, f"g{uuid.uuid4().hex}")
    with open(p, "w") as f: f.write("#!/bin/sh\nexit 0\n")
    os.chmod(p, 0o755)
    subprocess.run([p], env={})
    while not os.path.exists(stop):
        t = time.monotonic(); subprocess.run([p], env={}); a = time.monotonic() - t
        with lock: out.write(f"{time.strftime('%T')} reexec={a:.3f}\n"); out.flush()
ts = [threading.Thread(target=worker) for _ in range(k)]
for t in ts: t.start()
for t in ts: t.join()
