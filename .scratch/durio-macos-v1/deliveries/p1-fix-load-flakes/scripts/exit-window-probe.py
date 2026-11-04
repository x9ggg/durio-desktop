"""探针：组长退出途中，supervisor 的「组里没有运行中成员」判定与 waitid(WNOHANG|WNOWAIT) 能否看到组长已退出之间是否有窗口。
逐轮：fork 一个自成进程组的子进程（组长），它 sleep；父进程 killpg(SIGTERM)，随后按 durio_platform 的方式轮询：
proc_listpids(PGRP) + proc_pidinfo(PROC_PIDTBSDINFO) 都不再给出运行中成员、且 killpg(0) 不成功 → 视为“已收束”，
立刻 waitid(P_PID, WEXITED|WNOWAIT|WNOHANG)。si_pid==0 即窗口命中（supervisor 会回报 exit None）。"""
import ctypes, os, signal, sys, time
libc = ctypes.CDLL(None, use_errno=True)
PROC_PIDTBSDINFO = 3
SIZE = 136
PROC_PGRP_ONLY = 2

def pidinfo_ok(pid):
    buf = ctypes.create_string_buffer(SIZE)
    n = libc.proc_pidinfo(pid, PROC_PIDTBSDINFO, ctypes.c_uint64(0), buf, SIZE)
    if n == SIZE:
        pgid = int.from_bytes(buf.raw[60:64], 'little')  # pbi_pgid 偏移（不依赖，只作对照）
        return True
    return False

def members(group):
    arr = (ctypes.c_int * 64)()
    n = libc.proc_listpids(PROC_PGRP_ONLY, group, arr, ctypes.sizeof(arr))
    return [arr[i] for i in range(n // 4)]

def running(group):
    r = [p for p in members(group) if pidinfo_ok(p)]
    if r:
        return r
    rc = libc.killpg(group, 0)
    if rc == 0:
        return [p for p in members(group) if pidinfo_ok(p)] or ['alive-unlisted']
    return []

class siginfo(ctypes.Structure):
    _fields_ = [('si_signo', ctypes.c_int), ('si_errno', ctypes.c_int), ('si_code', ctypes.c_int),
                ('si_pid', ctypes.c_int), ('rest', ctypes.c_byte * 120)]
P_PID = 1; WEXITED = 4; WNOWAIT = 0x20; WNOHANG = 1

def exited(pid):
    info = siginfo()
    rc = libc.waitid(P_PID, pid, ctypes.byref(info), WEXITED | WNOWAIT | WNOHANG)
    assert rc == 0, ctypes.get_errno()
    return info.si_pid != 0

rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 200
hits = 0; hit_lag = []
for i in range(rounds):
    pid = os.fork()
    if pid == 0:
        os.setpgid(0, 0)
        os.execv('/bin/sleep', ['sleep', '30'])
    try:
        os.setpgid(pid, pid)
    except OSError:
        pass
    while not pidinfo_ok(pid):
        time.sleep(0.001)
    time.sleep(0.01)
    os.killpg(pid, signal.SIGTERM)
    while running(pid):
        time.sleep(0.005)
    t0 = time.monotonic()
    if not exited(pid):
        hits += 1
        while not exited(pid):
            time.sleep(0.0005)
        hit_lag.append(time.monotonic() - t0)
    os.waitpid(pid, 0)
print(f"rounds={rounds} window_hits={hits} lag_ms={[round(x*1000,2) for x in hit_lag[:20]]} max_ms={round(max(hit_lag)*1000,2) if hit_lag else 0}")
