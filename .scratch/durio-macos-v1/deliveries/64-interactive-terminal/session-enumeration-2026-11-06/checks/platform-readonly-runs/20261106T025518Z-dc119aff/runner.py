"""编译/执行独立只读Rust探针；每步仅对已捕获后代逐PID TERM，绝不使用组信号/KILL。"""
import datetime
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import signal
import subprocess
import sys
import time
import uuid

W = Path.cwd().resolve()
ROOT = Path(os.environ.get("MS_ROOT", "/Users/nineofour/.codex/worktrees/durio-p1-fix-64-session/Durio-desktop")).resolve()
assert W == ROOT or ROOT in W.parents, "probe library must be in the owned worktree/worker"
assert resource.getrlimit(resource.RLIMIT_CORE)[0] == 0, "core dump disabled before native probe"
assert shutil.disk_usage(ROOT).free > 5 * 1024**3, "less than5GiB: retain and stop"
O = ROOT / ".scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06"
ident = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8]
OUT = O / "checks/platform-readonly-runs" / ident
OUT.mkdir(parents=True)
(OUT / "runner.py").write_bytes(Path(__file__).read_bytes())
(OUT / "fixture.rs").write_bytes((O / "fixtures/platform_readonly.rs").read_bytes())
LOG = OUT / "steps.jsonl"
TARGET = ROOT / "target"
ENV = dict(os.environ, CARGO_TARGET_DIR=str(TARGET), CARGO_INCREMENTAL="0")


def append(value):
    with LOG.open("a") as file:
        file.write(json.dumps(value, ensure_ascii=False) + "\n")


def snapshot():
    result = subprocess.run(["ps", "-axo", "pid=,ppid=,lstart=,stat=,comm="], capture_output=True, text=True, check=True, env=dict(os.environ, LC_ALL="C"))
    answer = {}
    for line in result.stdout.splitlines():
        p = line.split(None, 8)
        if len(p) == 9:
            answer[int(p[0])] = {"pid": int(p[0]), "ppid": int(p[1]), "started": " ".join(p[2:7]), "stat": p[7], "comm": p[8]}
    return answer


def same(record, now):
    return now is not None and not now["stat"].startswith("Z") and record["started"] == now["started"]


def collect(process, owned):
    now = snapshot()
    if process.pid in now and process.pid not in owned:
        owned[process.pid] = now[process.pid]
    live = {pid for pid, value in owned.items() if same(value, now.get(pid))}
    changed = True
    while changed:
        changed = False
        for pid, value in now.items():
            if value["ppid"] in live and pid not in live:
                owned[pid] = value
                live.add(pid)
                changed = True


def run(name, argv, limit=180):
    stdout, stderr = OUT / f"{name}.stdout", OUT / f"{name}.stderr"
    owned = {}
    start = time.monotonic()
    with stdout.open("wb") as out, stderr.open("wb") as err:
        isolated = name == "readonly-tests"
        process = subprocess.Popen(argv, cwd=W, env=ENV, stdout=out, stderr=err, start_new_session=isolated)
        append({"event": "start", "step": name, "pid": process.pid, "cwd": str(W), "argv": argv, "limit": limit, "new_session": isolated})
        timed_out = False
        while process.poll() is None:
            collect(process, owned)
            if time.monotonic() - start >= limit:
                timed_out = True
                break
            time.sleep(0.2)
        now = snapshot()
        pending = [value for pid, value in owned.items() if same(value, now.get(pid))]
        if pending:
            append({"event": "term-candidates", "step": name, "owned": pending, "timed_out": timed_out})
            for value in reversed(pending):
                fresh = snapshot().get(value["pid"])
                if same(value, fresh):
                    try:
                        assert value["pid"] > 0, "never signal a process group"
                        os.kill(value["pid"], signal.SIGTERM)
                        append({"event": "TERM", "step": name, "identity": fresh})
                    except ProcessLookupError:
                        pass
            until = time.monotonic() + 5
            while time.monotonic() < until:
                process.poll()
                now = snapshot()
                if not any(same(value, now.get(pid)) for pid, value in owned.items()):
                    break
                time.sleep(0.2)
            now = snapshot()
            left = [value for pid, value in owned.items() if same(value, now.get(pid))]
            if left:
                append({"event": "BLOCKED", "step": name, "left": left})
                print(json.dumps({"probe_blocked": True, "step": name}), flush=True)
                raise RuntimeError("owned process ignores TERM; retain scene and stop")
        process.wait(timeout=1)
    result = {"event": "end", "step": name, "rc": process.returncode, "timed_out": timed_out, "seconds": time.monotonic() - start,
              "stdout_sha256": hashlib.sha256(stdout.read_bytes()).hexdigest(), "stderr_sha256": hashlib.sha256(stderr.read_bytes()).hexdigest()}
    append(result)
    if timed_out:
        print(json.dumps({"probe_timed_out": True, "step": name}), flush=True)
    return result, stdout.read_bytes(), stderr.read_bytes()


def finish(result, stdout, stderr):
    sys.stdout.buffer.write(stdout)
    sys.stdout.buffer.flush()
    sys.stderr.buffer.write(stderr)
    sys.stderr.buffer.flush()
    if result["timed_out"]:
        raise SystemExit(124)
    if result["rc"] < 0:
        print(json.dumps({"probe_signal": -result["rc"], "step": result["step"]}), flush=True)
        raise SystemExit(128 - result["rc"])
    raise SystemExit(result["rc"])


if sys.argv[1:] == ["--smoke"]:
    a, _, _ = run("floor-completion", [sys.executable, "-c", "import time; time.sleep(0.15); print('probe supervisor')"], 0.5)
    b, _, _ = run("owned-timeout", [sys.executable, "-c", "import time; time.sleep(3)"], 0.5)
    assert a["rc"] == 0 and not a["timed_out"] and b["rc"] == -15 and b["timed_out"]
    print(json.dumps({"readonly_supervisor_smoke": "PASS", "raw": str(OUT)}), flush=True)
    raise SystemExit(0)
profiles = {
    (): ("all", None),
    ("--own-session",): ("own-session", "readonly_session_members_have_the_requested_identity"),
    ("--child-session",): ("child-session", "readonly_a_separate_child_session_lists_its_member"),
}
assert tuple(sys.argv[1:]) in profiles, "supported profiles: all, --own-session, --child-session, --smoke"
profile, selected_test = profiles[tuple(sys.argv[1:])]

source = W / "crates/platform/src/macos.rs"
fixture = O / "fixtures/platform_readonly.rs"
before = hashlib.sha256(source.read_bytes()).hexdigest()
# 仅改变本次库源文件mtime，避免共享target误复用上个变异体的产物；字节不改。
os.utime(source, None)
build, cargo_out, cargo_err = run("cargo-build", ["cargo", "build", "--locked", "--offline", "-q", "-p", "durio-platform", "--lib", "--message-format=json", "--color", "never"])
messages = [json.loads(line) for line in cargo_out.decode(errors="replace").splitlines() if line.startswith("{")]
if build["timed_out"] or build["rc"]:
    for message in messages:
        rendered = message.get("message", {}).get("rendered")
        if rendered:
            sys.stderr.write(rendered)
    finish(build, cargo_out, cargo_err)


def artifact(name):
    candidates = [(message, filename) for message in messages if message.get("reason") == "compiler-artifact" and message["target"]["name"] == name
                  for filename in message["filenames"] if filename.endswith(".rlib")]
    assert candidates, (name, "no compiled rlib")
    return candidates[-1]


platform_message, platform_rlib = artifact("durio_platform")
_, libc_rlib = artifact("libc")
cache = ROOT / "target/platform-readonly-probes" / ident
cache.mkdir(parents=True)
binary = cache / "readonly-tests"
meta = {"library_root": str(W), "source_before_sha256": before, "fixture_sha256": hashlib.sha256(fixture.read_bytes()).hexdigest(),
        "platform_rlib": platform_rlib, "platform_rlib_sha256": hashlib.sha256(Path(platform_rlib).read_bytes()).hexdigest(), "platform_fresh": platform_message["fresh"],
        "core_limit": resource.getrlimit(resource.RLIMIT_CORE), "raw": str(OUT), "profile": profile,
        "scope": "readonly API only; no returned PID used for cleanup; a separate child session, if selected, exits after sleep3 and is waited by its known Child handle"}
(OUT / "meta.json").write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"readonly_probe": meta}, ensure_ascii=False), flush=True)
compiled, out, err = run("rustc-probe", ["rustc", "--edition=2024", "--crate-name", "durio_readonly_probe", "--test", str(fixture),
                                       "-L", f"dependency={TARGET / 'debug/deps'}", "--extern", f"durio_platform={platform_rlib}", "--extern", f"libc={libc_rlib}",
                                       "-o", str(binary), "--color", "never"])
if compiled["timed_out"] or compiled["rc"]:
    finish(compiled, out, err)
test_argv = [str(binary), "--test-threads=1", "--color", "never", "--show-output"]
if selected_test:
    test_argv += [selected_test, "--exact"]
tested, out, err = run("readonly-tests", test_argv)
after = hashlib.sha256(source.read_bytes()).hexdigest()
if before != after:
    print(json.dumps({"probe_source_changed": True, "before": before, "after": after}), flush=True)
    raise RuntimeError("library source changed while probe ran")
finish(tested, out, err)
