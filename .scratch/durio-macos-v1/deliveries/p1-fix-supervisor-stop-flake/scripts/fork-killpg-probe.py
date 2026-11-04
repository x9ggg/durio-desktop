"""探针：一个进程组的组长正在不停 fork 时，单次 killpg(SIGKILL) 后组内是否还有成员存活。

组长是 `bash -c 'while :; do /bin/sleep 30 & done'`（自建进程组），随机等待 0–30 ms 后 killpg 一次，
回收组长，再等 200 ms 用 killpg(pgid, 0) 判断组内是否仍有成员（只有 ESRCH 证明组已消失）。
有残留的轮次记录残留成员后再次 killpg 清理。
模式 `once`：只发一次 killpg（监督器原做法）；`sweep`：回收组长后反复 killpg，直到不再有成员收到信号
（ESRCH 或只剩僵尸的 EPERM；修复采用的做法）。用法：python3 -I fork-killpg-probe.py ROUNDS [once|sweep]
"""
import errno, os, random, signal, subprocess, sys, time

rounds = int(sys.argv[1])
mode = sys.argv[2] if len(sys.argv) > 2 else "once"
escaped = 0
for i in range(rounds):
    p = subprocess.Popen(["/bin/bash", "-c", "while :; do /bin/sleep 30 & done"],
                         process_group=0, stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(random.uniform(0, 0.03))
    os.killpg(p.pid, signal.SIGKILL)
    p.wait()
    if mode == "sweep":
        while True:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except OSError:
                break
            time.sleep(0.001)
    time.sleep(0.2)
    try:
        os.killpg(p.pid, 0)
        left = "alive"
    except OSError as e:
        left = "gone" if e.errno == errno.ESRCH else errno.errorcode[e.errno]
    if left != "gone":
        members = subprocess.run(["ps", "-axo", "pid=,pgid=,stat=,etime=,command="],
                                 capture_output=True, text=True).stdout.splitlines()
        members = [m for m in members if m.split()[1] == str(p.pid)]
        escaped += 1
        print(f"round {i}: group {p.pid} {left} after one killpg; members: {members}", flush=True)
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except OSError:
            pass
print(f"mode={mode} rounds={rounds} survived={escaped}")
