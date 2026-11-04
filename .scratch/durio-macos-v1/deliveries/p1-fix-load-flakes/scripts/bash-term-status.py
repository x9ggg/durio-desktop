"""bash 3.2 以 `-c` 运行「…; sleep 30」时（组长是 bash，前台子进程 sleep），对整组 killpg(SIGTERM)，统计 bash 的
退出方式：被信号 15 终止，还是以退出码 143 正常退出。usage: bash-term-status.py N DIR"""
import os, signal, sys, time, collections
n, d = int(sys.argv[1]), sys.argv[2]
os.makedirs(d, exist_ok=True)
pidf = os.path.join(d, "p")
c = collections.Counter()
for i in range(n):
    try: os.unlink(pidf)
    except FileNotFoundError: pass
    pid = os.fork()
    if pid == 0:
        os.setpgid(0, 0)
        os.execv("/bin/bash", ["bash", "-c", f"echo ran >> /dev/null; echo $$ > {pidf}; sleep 30"])
    while not (os.path.exists(pidf) and open(pidf).read().endswith("\n")):
        time.sleep(0.005)
    time.sleep(0.05)
    os.killpg(pid, signal.SIGTERM)
    _, st = os.waitpid(pid, 0)
    c["signal %d" % os.WTERMSIG(st) if os.WIFSIGNALED(st) else "code %d" % os.WEXITSTATUS(st)] += 1
print(f"load1={os.getloadavg()[0]:.1f} rounds={n} {dict(c)}")
