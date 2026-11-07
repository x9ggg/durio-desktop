"""Run only this ticket's finite exact tests; no external cleanup or signal recovery."""
import hashlib
import json
import os
from pathlib import Path
import resource
import signal
import time
import shutil
import stat
import subprocess
import sys

OUT = Path(__file__).resolve().parent
ROOT = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
TARGET = Path("/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target")
TESTS = {
    "run_manager::tests::files::gate_record_failures::when_the_unsaved_buffer_gate_cannot_be_recorded_the_run_stops_and_nothing_is_written",
    "run_manager::tests::files::gate_record_failures::a_failed_file_gate_with_unwritable_result_and_gap_preserves_the_original_failure",
    "run_manager::tests::files::a_write_over_an_unsaved_buffer_waits_for_the_users_choice_and_the_file_shows_busy_meanwhile",
    "run_manager::tests::controls::a_stop_at_the_write_boundary_writes_nothing_for_write_and_edit",
    "run_manager::tests::approvals::an_approval_registration_failure_records_its_tool_as_not_started",
}

def verify_runtime():
    manifest = json.loads((OUT / "private-runtime-1/binding.json").read_text())
    for relative, expected in manifest["files"].items():
        assert hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() == expected, relative
    for relative, expected in manifest["links"].items():
        assert str((ROOT / relative).resolve()) == expected, relative
    for relative, expected in manifest["metadata"].items():
        assert hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() == expected, relative
    assert os.environ.get("PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN") == "error"
    spec = json.loads((OUT / "temporary-root.json").read_text())
    temporary = Path(spec["path"]); observed = temporary.lstat()
    assert temporary.resolve() == temporary and not stat.S_ISLNK(observed.st_mode)
    assert (observed.st_uid, observed.st_gid, observed.st_dev, observed.st_ino, stat.S_IMODE(observed.st_mode)) == (
        spec["uid"], spec["gid"], spec["device"], spec["inode"], spec["mode"])
    assert spec["uid"] == os.getuid() and spec["mode"] == 0o700
    assert os.environ.get("TMPDIR") == str(temporary) + "/"
    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)
    assert "DURIO_TEST_SUPERVISOR" not in os.environ
    assert "DYLD_INSERT_LIBRARIES" not in os.environ
    return temporary

SHORT_TMP = Path(json.loads((OUT / "temporary-root.json").read_text())["path"])
LIMIT_SECONDS = 900

def emit(event, **fields):
    print(json.dumps({"fix61_control": event, **fields}), flush=True)


def private_tmp_matches():
    try:
        spec = json.loads((OUT / "temporary-root.json").read_text())
        observed = SHORT_TMP.lstat()
        return (SHORT_TMP.resolve() == SHORT_TMP and not stat.S_ISLNK(observed.st_mode)
                and (observed.st_uid, observed.st_gid, observed.st_dev, observed.st_ino, stat.S_IMODE(observed.st_mode))
                == (spec["uid"], spec["gid"], spec["device"], spec["inode"], spec["mode"])
                and spec["uid"] == os.getuid() and spec["mode"] == 0o700)
    except OSError:
        return False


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
    if p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents:
        return True
    if p == SHORT_TMP or SHORT_TMP in p.parents:
        return private_tmp_matches()
    return False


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



def main():
    args = sys.argv[1:]
    assert len(args) in {11, 14} and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] in [["--", "--list", "--exact"], ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]]
    assert Path.cwd().resolve() == ROOT
    verify_runtime()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    free = shutil.disk_usage(TARGET).free
    print(json.dumps({"fix61_build_gate": {"freeBytes": free, "minimumBytes": 4 * 1024**3}}), flush=True)
    assert free >= 4 * 1024**3, "command_invalid: coordinator disk gate below4GiB before Cargo"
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
    print(json.dumps({"fix61_command": "started", "pid": process.pid}), flush=True)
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
    verify_runtime()
    print(json.dumps({"fix61_command": "complete", "exit_code": process.returncode, "external_signals_sent": 0}), flush=True)
    emit("command_complete", exit_code=process.returncode, signals_sent=0, elapsed_seconds=time.monotonic() - started)
    return process.returncode


if __name__ == "__main__":
    raise SystemExit(main())
