#!/usr/bin/env python3
"""启动并观察唯一获准的 N 实例。导入时不启动任何进程。

  controller.py run    PARAMS.json ROUND        # ROUND = normal-<n> | blocked-<n>；前台阻塞到 App 退出
  controller.py alive  PARAMS.json ROUND        # 每次 CUA 查询前必跑；exit 0 才可查询
  controller.py state  PARAMS.json ROUND STEP   # App 存活时的只读回读
  controller.py second PARAMS.json ROUND        # normal：真实二次实例转交／聚焦

只对本控制器 Popen 得到、且 image／启动时刻已核对的 PID 等待；不向任何其他 PID 发信号。
"""
import ctypes
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import guard
import nf_common as c
import readback

ROUND_RE = re.compile(r"(normal|blocked)-[0-9]{1,2}")
STEP_RE = re.compile(r"[a-z0-9-]{1,40}")


def image(pid):
    proc_pidpath = ctypes.CDLL("/usr/lib/libproc.dylib").proc_pidpath
    proc_pidpath.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32)
    proc_pidpath.restype = ctypes.c_int
    buf = ctypes.create_string_buffer(4096)
    return os.fsdecode(buf.value) if proc_pidpath(pid, buf, len(buf)) > 0 else None


def started(pid):
    return subprocess.run(["/bin/ps", "-p", str(pid), "-o", "lstart="], capture_output=True, text=True).stdout.strip()


def children(pid):
    rows = subprocess.check_output(["/bin/ps", "-axo", "pid=,ppid="], text=True)
    return {child: {"image": img, "started": started(child)}
            for child, parent in (map(int, row.split()) for row in rows.splitlines())
            if parent == pid and (img := image(child))}


def check_bundle(lay):
    built = json.loads((lay["base"] / "built-binding.json").read_text())
    for relative, digest in built["n"]["files"].items():
        if c.sha(c.inside(lay["base"], lay["bundleN"] / relative)) != digest:
            raise ValueError(f"N bundle changed: {relative}")


def identity(out, lay):
    """返回已核对仍存活的同一实例；不成立时返回 None（调用方不得做 CUA 查询）。"""
    ready = out / "ready.json"
    if not ready.exists() or (out / "exit.json").exists():
        return None
    known = json.loads(ready.read_text())
    pid = known["pid"]
    if image(pid) != str(lay["binaryN"]) or started(pid) != known["started"]:
        return None
    return known


def run(params_path, round_name):
    params = c.load_params(params_path)
    lay = c.layout(params)
    profile = round_name.split("-")[0]
    out = Path(params["evidenceRoot"]) / "rounds" / round_name
    out.mkdir(parents=True)
    guard.preflight(params_path, f"{round_name}-before-claim")
    check_bundle(lay)
    if profile == "normal" and not (Path(params["evidenceRoot"]) / "seed" / "restore.result.json").exists():
        raise ValueError("normal round requires the seed step first")
    c.bind(out / "data.before.json", readback.state(lay, profile))
    holder = None
    status, ready, seen = None, False, {}
    with (out / "stdout.txt").open("xb") as so, (out / "stderr.txt").open("xb") as se:
        try:
            if profile == "blocked":
                holder = subprocess.Popen([sys.executable, "-B", c.HERE / "holder.py", params_path],
                                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=se, env={"PATH": "/usr/bin:/bin"})
                holder_ready = json.loads(holder.stdout.readline())
                c.bind(out / "holder.json", holder_ready | json.loads((lay["holder"] / "ready.json").read_text()))
            guard.marker(params_path, "enable", profile)
            app = subprocess.Popen([sys.executable, "-B", c.HERE / "launcher.py", params_path], env={},
                                   stdin=subprocess.DEVNULL, stdout=so, stderr=se)
            c.bind(out / "controller.json", {"pid": app.pid, "expectedImage": str(lay["binaryN"]), "identifier": lay["id"]})
            next_scan = 0.0
            while app.poll() is None:
                if image(app.pid) == str(lay["binaryN"]):
                    if not ready:
                        ident = {"pid": app.pid, "started": started(app.pid), "image": str(lay["binaryN"]), "at": time.time_ns()}
                        c.bind(out / "ready.json", ident)
                        print(json.dumps(ident), flush=True)
                        ready = True
                    if time.monotonic() >= next_scan:
                        seen.update(children(app.pid))
                        next_scan = time.monotonic() + 0.2
                time.sleep(0.05)
            status = app.wait()
        finally:
            guard.marker(params_path, "disable")
            if holder:
                holder.stdin.close()
                holder_status = holder.wait(timeout=10)
                c.bind(out / "holder-exit.json", {"status": holder_status})
    refused = subprocess.run([sys.executable, "-B", c.HERE / "launcher.py", params_path], env={}, capture_output=True)
    (out / "disabled-launch.stderr.txt").write_bytes(refused.stderr)
    deadline = time.monotonic() + 5
    while any(image(pid) == info["image"] and started(pid) == info["started"] for pid, info in seen.items()):
        if time.monotonic() >= deadline:
            break
        time.sleep(0.05)
    profiles = sorted(lay["profiles"][profile]["profraw"].glob("*.profraw"))
    c.bind(out / "exit.json", {
        "pid": app.pid, "status": status, "observedReady": ready, "exitAt": time.time_ns(),
        "launcherRefusalAfter": refused.returncode, "seenChildren": seen,
        "childrenStillAlive": {pid: image(pid) for pid, info in seen.items()
                               if image(pid) == info["image"] and started(pid) == info["started"]},
        "profraw": {p.name: c.sha(p) for p in profiles},
    })
    c.bind(out / "data.after.json", readback.state(lay, profile))
    if status != 0 or not ready or refused.returncode != 64:
        raise SystemExit(f"round {round_name} did not end with a natural exit 0 and a refusing launcher")


def main(argv):
    if len(argv) < 3 or argv[0] not in ("run", "alive", "state", "second") or not ROUND_RE.fullmatch(argv[2]):
        raise SystemExit(__doc__)
    action, params_path, round_name = argv[:3]
    if action == "run" and len(argv) == 3:
        return run(params_path, round_name)
    params = c.load_params(params_path)
    lay = c.layout(params)
    out = Path(params["evidenceRoot"]) / "rounds" / round_name
    known = identity(out, lay)
    if known is None:
        raise SystemExit(3)  # 不存活或身份不符：禁止 CUA 查询
    if action == "alive" and len(argv) == 3:
        print(json.dumps(known))
    elif action == "state" and len(argv) == 4 and STEP_RE.fullmatch(argv[3]):
        c.bind(out / f"state-{argv[3]}.json", readback.state(lay, round_name.split("-")[0]) | {"identity": known})
    elif action == "second" and len(argv) == 3 and round_name.startswith("normal"):
        index = len(list(out.glob("second-*.json"))) + 1
        second = subprocess.Popen([sys.executable, "-B", c.HERE / "launcher.py", params_path], env={},
                                  stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        launched_at = time.time_ns()
        try:
            stdout, stderr = second.communicate(timeout=15)
            status = second.returncode
        except subprocess.TimeoutExpired:
            # 只处理本控制器刚启动、仍是 N 镜像的二次进程。
            if image(second.pid) == str(lay["binaryN"]):
                second.kill()
            stdout, stderr = second.communicate()
            status = f"timeout:{second.returncode}"
        c.bind(out / f"second-{index}.json", {
            "pid": second.pid, "launchedAt": launched_at, "status": status,
            "stdout": stdout.decode(errors="replace"), "stderr": stderr.decode(errors="replace"),
            "primaryAfter": identity(out, lay),
        })
        if status != 0 or identity(out, lay) is None:
            raise SystemExit("second instance did not forward to the live primary")
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    os.umask(0o022)
    main(sys.argv[1:])
