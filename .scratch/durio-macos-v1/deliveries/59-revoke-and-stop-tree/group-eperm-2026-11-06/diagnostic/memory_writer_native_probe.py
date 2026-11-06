"""One finite input amplification through the real compiled Supervisor protocol."""

import ctypes
import datetime
import difflib
import errno
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import time


class FixtureInvalid(Exception):
    pass


class BsdInfo(ctypes.Structure):
    _fields_ = [
        *[(name, ctypes.c_uint32) for name in (
            "flags", "status", "xstatus", "pid", "ppid", "uid", "gid",
            "ruid", "rgid", "svuid", "svgid", "reserved",
        )],
        ("comm", ctypes.c_char * 16),
        ("name", ctypes.c_char * 32),
        *[(name, ctypes.c_uint32) for name in (
            "nfiles", "group", "jobc", "tty", "ttygroup",
        )],
        ("nice", ctypes.c_int32),
        ("startsec", ctypes.c_uint64),
        ("startusec", ctypes.c_uint64),
    ]


LIBPROC = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
LIBPROC.proc_pidinfo.argtypes = [
    ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int,
]
LIBPROC.proc_pidinfo.restype = ctypes.c_int


def bsd_info(pid, include_exited=False):
    info = BsdInfo()
    ctypes.set_errno(0)
    filled = LIBPROC.proc_pidinfo(
        pid, 3, int(include_exited), ctypes.byref(info), ctypes.sizeof(info)
    )
    original_errno = ctypes.get_errno()
    result = {"pid": pid, "includeExited": include_exited,
              "filled": filled, "errno": original_errno}
    if filled == ctypes.sizeof(info):
        result["info"] = {
            "pid": info.pid, "group": info.group, "status": info.status,
            "startedMicros": info.startsec * 1_000_000 + info.startusec,
        }
    return result


def exists(pid):
    # A null signal is only a read-only existence probe, matching the old fixture.
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def process_snapshot(pid):
    cwd = subprocess.run(
        ["/usr/sbin/lsof", "-a", "-p", str(pid), "-d", "cwd", "-Fn"],
        capture_output=True, text=True, timeout=3,
    )
    state = subprocess.run(
        ["/bin/ps", "-p", str(pid), "-o", "stat=,rss="],
        capture_output=True, text=True, timeout=3,
    )
    values = state.stdout.strip().split()
    return {
        "regular": bsd_info(pid),
        "includingExited": bsd_info(pid, True),
        "cwd": [line[1:] for line in cwd.stdout.splitlines() if line.startswith("n")],
        "cwdExit": cwd.returncode,
        "state": values[0] if values else "",
        "rssKiB": int(values[1]) if len(values) > 1 else None,
    }


def wait_file(path, deadline, poll):
    while time.monotonic() < deadline:
        poll()
        try:
            text = path.read_text()
            if text.endswith("\n") and text.strip():
                return text.strip()
        except FileNotFoundError:
            pass
        time.sleep(0.025)
    raise FixtureInvalid(f"finite fixture did not produce {path.name}")


def gone(pid, seconds):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if not exists(pid):
            return True
        time.sleep(0.025)
    return False


def run(config, artifacts):
    root = Path.cwd()
    artifacts.mkdir(parents=True, exist_ok=False)
    events = artifacts.joinpath("timeline.jsonl").open("x")
    frames = artifacts.joinpath("frames.jsonl").open("x")
    origin = time.monotonic()

    def event(name, **data):
        value = {
            "event": name,
            "at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "elapsedSeconds": time.monotonic() - origin,
            **data,
        }
        events.write(json.dumps(value, ensure_ascii=False) + "\n")
        events.flush()

    binary = (root / config["binaryPath"]).resolve()
    actual_hash = hashlib.sha256(binary.read_bytes()).hexdigest()
    if actual_hash != config["binarySha256"] or ctypes.sizeof(BsdInfo) != 136:
        raise FixtureInvalid("binary or local BSD layout differs from the approved binding")
    baseline = config["baselineCommand"]
    native_writer = (root / config["writerPath"]).resolve()
    writer_hash = hashlib.sha256(native_writer.read_bytes()).hexdigest()
    if writer_hash != config["writerSha256"]:
        raise FixtureInvalid("native writer differs from its compiler binding")
    command = config["command"]
    artifacts.joinpath("command-diff.patch").write_text("".join(difflib.unified_diff(
        [baseline + "\n"], [command + "\n"],
        fromfile="observed-v3-small-bash-writer", tofile="finite-native-memory-writer-mechanism-probe",
    )))
    event("binding", binary=str(binary), binarySha256=actual_hash,
          baselineReceipt=config["baselineReceipt"], command=command,
          nativeWriterSha256=writer_hash, mechanismRegression=True)

    temp = Path(tempfile.mkdtemp(prefix="d59-")).resolve()
    work = temp / "home/projects/work"
    work.mkdir(parents=True)
    shutil.copy2(native_writer, work / "finite-memory-writer")
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(str(temp / "s.sock"))
    listener.listen(1)
    listener.settimeout(10)
    connection = None
    child = None
    writer = None
    leader = None
    reaped = False
    cleanup_gone = False
    observation = {}
    failure = None
    started = time.monotonic()
    try:
        with artifacts.joinpath("supervisor.stdout.txt").open("xb") as stdout, \
                artifacts.joinpath("supervisor.stderr.txt").open("xb") as stderr:
            child = subprocess.Popen(
                [str(binary)], cwd=root,
                env={"DURIO_SUPERVISOR_SOCKET": str(temp / "s.sock"),
                     "DURIO_SUPERVISOR_TOKEN": "synthetic-supervisor-token",
                     "DURIO_SUPERVISOR_RUN": "run-1"},
                stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr,
            )
            event("supervisor_spawned", snapshot=process_snapshot(child.pid))
            connection, _ = listener.accept()
            connection.setblocking(False)
            pending = bytearray()

            def receive(timeout=15):
                deadline = time.monotonic() + timeout
                while b"\n" not in pending:
                    readable, _, _ = select.select(
                        [connection], [], [], max(0, deadline - time.monotonic()))
                    if not readable:
                        return None
                    chunk = connection.recv(65536)
                    if not chunk:
                        raise FixtureInvalid("supervisor closed before its real result")
                    pending.extend(chunk)
                    if len(pending) > 1_000_000:
                        raise FixtureInvalid("unexpectedly large finite fixture result")
                end = pending.index(b"\n") + 1
                line = bytes(pending[:end])
                del pending[:end]
                frame = json.loads(line)
                frames.write(json.dumps(frame, ensure_ascii=False) + "\n")
                frames.flush()
                event("frame", frame=frame)
                return frame

            def reject_early_result():
                frame = receive(timeout=0)
                if frame is not None:
                    raise FixtureInvalid(
                        "real result arrived before ready/Stop: "
                        + json.dumps(frame, ensure_ascii=False))

            def send(frame):
                connection.sendall(json.dumps(frame).encode() + b"\n")
                event("sent", frame=frame)

            hello = receive()
            if hello != {"type": "hello", "protocolVersion": 11, "runId": "run-1",
                         "token": "synthetic-supervisor-token"}:
                raise FixtureInvalid("the synthetic real-protocol handshake differs")
            send({"type": "welcome"})
            send({
                "type": "exec", "execId": 10, "command": command, "cwd": str(work),
                "env": [["HOME", "/synthetic/home"], ["PATH", "/usr/bin:/bin"]],
                "grant": {"readWrite": [str(work)], "readOnly": [],
                          "home": str(temp / "home"), "denied": [],
                          "machServices": [], "listen": []},
            })
            frame = receive()
            if not frame or frame.get("type") != "started" or not frame.get("startedMicros"):
                raise FixtureInvalid("the real command did not start with a bound identity")
            leader = frame["leader"]
            shell = int(wait_file(work / "shell.pid", started + 10, reject_early_result))
            writer = int(wait_file(work / "writer.pid", started + 10, reject_early_result))
            wait_file(work / "writer.log", started + 10, reject_early_result)
            leader_before = process_snapshot(leader)
            writer_before = process_snapshot(writer)
            event("ready", leader=leader_before, writer=writer_before)
            reject_early_result()
            identity = writer_before["regular"].get("info")
            if (shell != leader or not identity or identity["group"] != leader
                    or writer_before["cwd"] != [str(work)]
                    or leader_before["regular"].get("info", {}).get("startedMicros")
                    != frame["startedMicros"]
                    or (writer_before["rssKiB"] or 0) < config["allocationBytes"] // 1024 * 0.9
                    or time.monotonic() - started >= 5):
                raise FixtureInvalid("memory, identity, cwd or finite-deadline margin was not established")
            send({"type": "stop", "execId": 10, "graceMs": config["graceMs"]})
            time.sleep(0.5)
            state = process_snapshot(leader)
            writer_alive = exists(writer)
            event("during_grace", leader=state, writerAlive=writer_alive)
            result = receive()
            if not result or result.get("type") != "finished":
                raise FixtureInvalid("the real supervisor did not report Finished")
            observation = {
                "leaderDuringGrace": state["state"],
                "writerDuringGrace": writer_alive,
                "frame": result,
                "writerGoneWithinOriginalWait": gone(writer, 5),
            }
            written = (work / "writer.log").read_bytes()
            time.sleep(0.2)
            observation["writingStopped"] = (work / "writer.log").read_bytes() == written
            event("original_assertion_observations", **observation)
    except Exception as error:
        failure = error
        event("probe_exception", errorType=type(error).__name__, detail=str(error))
    finally:
        if connection is not None:
            try:
                connection.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            connection.close()
        listener.close()
        if child is not None:
            try:
                status = child.wait(timeout=12)
                reaped = True
                event("supervisor_reaped", pid=child.pid, status=status)
            except subprocess.TimeoutExpired:
                event("cleanup_blocked", ownedSupervisorPid=child.pid)
        if writer is None and (work / "writer.pid").exists():
            writer = int((work / "writer.pid").read_text().strip())
        if writer is not None:
            cleanup_gone = gone(writer, max(0, started + 12 - time.monotonic()))
        else:
            cleanup_gone = time.monotonic() >= started + 8
        for name in ("shell.pid", "writer.pid", "writer.log"):
            if (work / name).exists():
                shutil.copyfile(work / name, artifacts / name)
        event("cleanup", writer=writer, writerGone=cleanup_gone,
              supervisorReaped=reaped, extraSignalsSent=False)
        if reaped and cleanup_gone:
            shutil.rmtree(temp)
        else:
            event("retained_fixture", path=str(temp))
            failure = FixtureInvalid("finite cleanup incomplete; no extra signals or workers were started")
        events.close()
        frames.close()
    if failure is not None:
        raise failure
    artifacts.joinpath("result.json").write_text(json.dumps(
        observation, ensure_ascii=False, indent=2) + "\n")
    checks = [
        ("Z" in observation["leaderDuringGrace"], "leader was held as a zombie during grace"),
        (observation["writerDuringGrace"], "writer ignored TERM during grace"),
        (observation["frame"]["exit"] == {"kind": "signal", "signal": 15}, "real leader exit is SIGTERM 15"),
        (observation["frame"]["collection"] == {"state": "collected", "forced": True},
         "real collection expected Collected forced=true, got " + json.dumps(observation["frame"]["collection"])),
        (observation["writerGoneWithinOriginalWait"], "writer disappeared within the original five-second wait"),
        (observation["writingStopped"], "writer stopped changing its log"),
    ]
    failures = [message for passed, message in checks if not passed]
    if failures:
        raise AssertionError("; ".join(failures))


if __name__ == "__main__":
    config = json.loads(Path(sys.argv[1]).read_text())
    print("TAP version 13", flush=True)
    try:
        run(config, Path(sys.argv[2]))
    except AssertionError as error:
        print("not ok 1 - " + config["testName"])
        print("  ---\n  error: " + json.dumps(str(error)) + "\n  ...\n1..1")
        sys.exit(1)
    except Exception as error:
        print("Bail out! fixture invalid: " + str(error), flush=True)
        sys.exit(2)
    else:
        print("ok 1 - " + config["testName"] + "\n1..1")
