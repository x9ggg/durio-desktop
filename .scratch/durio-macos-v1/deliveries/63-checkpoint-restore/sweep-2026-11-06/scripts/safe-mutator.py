"""mutator 原算法 + 仅按已捕获身份逐 PID TERM 的命令监督器。

不运行旧 cap/cap2，不调用 killpg、KILL 或进程组信号。忽略 TERM 的残留
使本批次立即失败并保留现场；不执行下一变异。超时只保留为无效杀死。
危险的 fork 风暴测试必须另外排除，不能依靠这个监督器回收。
"""
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
import uuid

import mutator.runner as runner

ROOT = Path(os.environ["MS_ROOT"])
LOG = Path(os.environ["MS_LOG"])
OUT = Path(str(LOG) + ".d")
OUT.mkdir(parents=True, exist_ok=True)
LIMIT = float(os.environ.get("MS_LIMIT", "900"))
MINIMUM = float(os.environ.get("MS_MIN_LIMIT", "0"))
BUDGET_REASON = os.environ.get("MS_TIMEOUT_REASON", "no additional floor")
REL = os.environ.get("MS_REL")


def snapshot():
    text = subprocess.run(
        ["ps", "-axo", "pid=,ppid=,lstart=,stat=,comm="], capture_output=True, text=True, check=True
    ).stdout
    answer = {}
    for line in text.splitlines():
        parts = line.split(None, 8)
        if len(parts) == 9:
            answer[int(parts[0])] = {
                "pid": int(parts[0]), "ppid": int(parts[1]),
                "started": " ".join(parts[2:7]), "stat": parts[7], "comm": parts[8],
            }
    return answer


def same(record, current):
    return current is not None and not current["stat"].startswith("Z") and record["started"] == current["started"]


def append(record):
    with LOG.open("a") as handle:
        handle.write(json.dumps(record, ensure_ascii=False) + "\n")


def collect_owned(process, owned):
    current = snapshot()
    if process.pid in current and process.pid not in owned:
        owned[process.pid] = current[process.pid]
    live = {pid for pid, r in owned.items() if same(r, current.get(pid))}
    changed = True
    while changed:
        changed = False
        for pid, record in current.items():
            if record["ppid"] in live and pid not in live:
                owned[pid] = record
                live.add(pid)
                changed = True
    return current


def safe_run(self, command, cwd, timeout):
    ident = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8]
    file = OUT / f"{ident}.out"
    environment = os.environ.copy()
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    runner._prefer_worker_sources(cwd, environment)
    diff = ""
    if REL:
        original, actual = ROOT / REL, cwd / REL
        if original.is_file() and actual.is_file():
            diff = "".join(difflib.unified_diff(
                original.read_text().splitlines(True), actual.read_text().splitlines(True),
                fromfile=str(original), tofile=str(actual), n=0,
            ))
    started = time.monotonic()
    deadline = min(max(timeout, MINIMUM), LIMIT) if timeout is not None else LIMIT
    owned = {}
    with file.open("w") as handle:
        process = subprocess.Popen(
            command, cwd=cwd, shell=isinstance(command, str), stdout=handle,
            stderr=subprocess.STDOUT, env=environment,
        )
        append({"event": "start", "id": ident, "pid": process.pid, "cwd": str(cwd),
                "command": command, "timeout": timeout, "limit": deadline,
                "minimum_compile_budget": MINIMUM, "budget_reason": BUDGET_REASON, "diff": diff})
        timed_out = False
        while process.poll() is None:
            collect_owned(process, owned)
            if time.monotonic() - started >= deadline:
                timed_out = True
                break
            time.sleep(0.5)
        # 子进程身份由本次 Popen 的后代链与启动时间证明。正常结束也检查已捕获的孤儿。
        current = snapshot()
        pending = [r for pid, r in owned.items() if same(r, current.get(pid))]
        if pending:
            append({"event": "term-candidates", "id": ident, "owned": pending, "timed_out": timed_out})
            for record in reversed(pending):
                fresh = snapshot().get(record["pid"])
                if same(record, fresh):
                    try:
                        os.kill(record["pid"], signal.SIGTERM)
                        append({"event": "TERM", "id": ident, "identity": fresh})
                    except ProcessLookupError:
                        pass
            until = time.monotonic() + 5
            while time.monotonic() < until:
                process.poll()  # 回收直属子进程；僵尸不等于还在运行的 TERM 忽略者。
                current = snapshot()
                if not any(same(r, current.get(pid)) for pid, r in owned.items()):
                    break
                time.sleep(0.2)
            current = snapshot()
            left = [r for pid, r in owned.items() if same(r, current.get(pid))]
            if left:
                append({"event": "BLOCKED", "id": ident, "left": left})
                raise RuntimeError(f"owned processes ignore TERM; stop and retain scene: {left}")
        process.wait(timeout=1)
    output = file.read_text(errors="replace")
    append({"event": "end", "id": ident, "seconds": time.monotonic() - started,
            "rc": process.returncode, "timed_out": timed_out,
            "output_sha256": hashlib.sha256(file.read_bytes()).hexdigest()})
    return runner.CommandResult(process.returncode, timed_out, time.monotonic() - started, output)


runner.CommandRunner.run = safe_run
if sys.argv[1:] == ["--smoke"]:
    # 独立Python子进程验证预算下限；不使用Rust/共享target，不影响正在运行的批次。
    MINIMUM = 0.5
    BUDGET_REASON = "controlled smoke only: 0.5s floor over requested 0.01s"
    warm = safe_run(runner.CommandRunner(), [sys.executable, "-c", "import time; time.sleep(0.15); print('floor allowed completion')"], ROOT, 0.01)
    slow = safe_run(runner.CommandRunner(), [sys.executable, "-c", "import time; time.sleep(3)"], ROOT, 0.01)
    assert warm.code == 0 and not warm.timed_out
    assert slow.code == -15 and slow.timed_out
    print("compile-budget supervisor smoke PASS: floor applied; timeout uses only owned PID TERM")
else:
    from mutator.cli import run
    sys.exit(run(sys.argv[1:]))
