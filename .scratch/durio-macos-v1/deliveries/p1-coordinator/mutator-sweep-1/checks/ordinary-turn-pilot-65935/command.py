"""仅用于本次 ordinary Turn 四点 pilot；当前准备阶段不执行本文件。

evidence 自身的组信号计时器设置到最大值，本包装器先到 900s 上限。
超时仅逐正 PID TERM，须同时匹配本次后代链、start 与已记录 cwd；
无法确认或 TERM 后仍存活则 INVALID 并保留现场，绝不升级信号。
"""
import hashlib
import json
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import time


TESTS = {'run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments'}
ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT.parents[1] / "mutator-target"
LIMIT_SECONDS = 900


def emit(event, **fields):
    print(json.dumps({"measurement14": event, **fields}, ensure_ascii=False), flush=True)


def snapshot():
    output = subprocess.check_output(
        ["ps", "-axo", "pid=,ppid=,lstart=,stat="], text=True
    )
    found = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) == 8:
            pid, ppid = int(parts[0]), int(parts[1])
            found[pid] = {"pid": pid, "ppid": ppid, "start": " ".join(parts[2:7]), "stat": parts[7]}
    return found


def cwd_of(pid):
    result = subprocess.run(
        ["/usr/sbin/lsof", "-a", "-p", str(pid), "-d", "cwd", "-Fn"],
        capture_output=True, text=True,
    )
    paths = [line[1:] for line in result.stdout.splitlines() if line.startswith("n")]
    return paths[0] if len(paths) == 1 else None


def inside_allowed(path):
    if not path:
        return False
    p = Path(path)
    return p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents


def same_start(previous, current):
    return current is not None and current["start"] == previous["start"] and not current["stat"].startswith("Z")


def collect(owned):
    current = snapshot()
    changed = True
    while changed:
        changed = False
        for pid, item in current.items():
            parent = owned.get(item["ppid"])
            if pid <= 0 or pid in owned or parent is None or not same_start(parent, current.get(item["ppid"])):
                continue
            item = {**item, "cwd": cwd_of(pid), "depth": parent["depth"] + 1}
            owned[pid] = item
            changed = True
    return current


def live_owned(owned, current):
    return [item for pid, item in owned.items() if same_start(item, current.get(pid))]


def runtime_matches():
    manifest = json.loads((ROOT / ".measurement-ordinary/runtime-manifest.json").read_text())
    for path, expected in manifest["files"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != expected:
            emit("runtime_dependency_invalid", path=path)
            return False
    return True


def main():
    args = sys.argv[1:]
    assert len(args) == 13 and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] in TESTS and args[7:] == ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]
    assert Path.cwd().resolve() == ROOT
    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)
    assert os.environ.get("TMPDIR") == str(ROOT / ".measurement-ordinary/tmp") + "/"
    if not runtime_matches():
        return 125
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    interrupted = {"value": False}
    def request_stop(*_):
        interrupted["value"] = True
        emit("wrapper_interrupted_invalid")
    signal.signal(signal.SIGTERM, request_stop)
    signal.signal(signal.SIGINT, request_stop)
    started = time.monotonic()
    process = subprocess.Popen(args, cwd=ROOT)
    current = snapshot()
    owned = {}
    if process.pid in current:
        owned[process.pid] = {**current[process.pid], "cwd": cwd_of(process.pid), "depth": 0}
    emit("command_started", pid=process.pid, cwd=str(ROOT), limit_seconds=LIMIT_SECONDS)
    while process.poll() is None and not interrupted["value"] and time.monotonic() - started < LIMIT_SECONDS:
        collect(owned)
        time.sleep(0.25)
    timed_out = process.poll() is None and not interrupted["value"]
    current = collect(owned)
    if not timed_out:
        until = time.monotonic() + 3
        while live_owned(owned, current) and time.monotonic() < until:
            time.sleep(0.1)
            current = collect(owned)
    live = live_owned(owned, current)
    signals_sent = []
    blocked = []
    if live:
        # 先停止 cargo，避免它继续调度；只有已捕获的纯测试/编译后代会进入此清理。
        for prior in sorted(live, key=lambda item: item["depth"]):
            fresh = snapshot().get(prior["pid"])
            fresh_cwd = cwd_of(prior["pid"]) if same_start(prior, fresh) else None
            if not same_start(prior, fresh):
                continue
            if prior["pid"] <= 0 or not inside_allowed(prior["cwd"]) or fresh_cwd != prior["cwd"]:
                blocked.append({"recorded": prior, "fresh": fresh, "fresh_cwd": fresh_cwd})
                continue
            try:
                os.kill(prior["pid"], signal.SIGTERM)
                signals_sent.append({**fresh, "cwd": fresh_cwd})
            except ProcessLookupError:
                pass
        until = time.monotonic() + 5
        while time.monotonic() < until:
            process.poll()
            current = snapshot()
            if not live_owned(owned, current):
                break
            time.sleep(0.1)
        left = live_owned(owned, snapshot())
        emit("command_invalid", timed_out=timed_out, signals_sent=signals_sent, blocked=blocked, left=left)
        return 124 if timed_out else 125
    if interrupted["value"] or timed_out or process.returncode is None or process.returncode < 0:
        emit("command_invalid", timed_out=timed_out, exit_code=process.returncode, signals_sent=signals_sent)
        return 124 if timed_out else 125
    if not runtime_matches():
        return 125
    emit("command_complete", exit_code=process.returncode, signals_sent=0, elapsed_seconds=time.monotonic() - started)
    return process.returncode


if __name__ == "__main__":
    raise SystemExit(main())
