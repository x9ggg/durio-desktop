"""测量：组长收到信号后，proc_pidinfo 报 ESRCH 到 waitid(WNOHANG|WNOWAIT) 报已退出之间的时长。
argv: 轮数 子进程命令（sh -c 字符串）。紧密轮询（无 sleep）。"""
import ctypes, os, signal, sys, time
libc = ctypes.CDLL(None, use_errno=True)
SIZE = 136
def pidinfo_ok(pid):
    buf = ctypes.create_string_buffer(SIZE)
    return libc.proc_pidinfo(pid, 3, ctypes.c_uint64(0), buf, SIZE) == SIZE
class siginfo(ctypes.Structure):
    _fields_ = [('a', ctypes.c_int * 3), ('si_pid', ctypes.c_int), ('rest', ctypes.c_byte * 120)]
def exited(pid):
    info = siginfo()
    assert libc.waitid(1, pid, ctypes.byref(info), 4 | 0x20 | 1) == 0
    return info.si_pid != 0
rounds = int(sys.argv[1]); cmd = sys.argv[2]; ready = sys.argv[3]
windows = []
for i in range(rounds):
    try: os.unlink(ready)
    except FileNotFoundError: pass
    pid = os.fork()
    if pid == 0:
        os.setpgid(0, 0)
        os.execv('/bin/bash', ['bash', '-c', cmd])
    while not os.path.exists(ready):
        time.sleep(0.005)
    sig = signal.SIGKILL if len(sys.argv) > 4 else signal.SIGTERM
    os.killpg(pid, sig)
    while pidinfo_ok(pid):
        pass
    t0 = time.monotonic()
    while not exited(pid):
        pass
    windows.append((time.monotonic() - t0) * 1000)
    os.waitpid(pid, 0)
windows.sort()
print(f"rounds={rounds} p50={windows[len(windows)//2]:.2f}ms p90={windows[int(len(windows)*0.9)]:.2f}ms max={windows[-1]:.2f}ms")
