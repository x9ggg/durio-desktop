"""Observe the one authorized isolation shell. Nothing is launched on import."""
import ctypes
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import time

import fail_closed_launcher as launcher
from prepare import APP, BASE, BINARY, DATA, HERE, IDENT, SNAP, bind, sha

BUNDLE = BASE / f"{APP}.app"
IMAGE = BUNDLE / "Contents/MacOS" / BINARY
WORK = BASE / "workspace"
MARKER = BASE / "native51-marker.json"
ROUNDS = ("cancel-crash", "recover-finish", "clean-reopen", "model-write")
STEPS = ("startup", "durable", "review-discard", "after-cancel", "recovered",
         "before-finish", "gate", "after-write")
FILES = {"draft.txt": "native51 disk baseline\n", "durio-marker.txt": "native51 agent disk baseline\n"}


def image(pid):
    function = ctypes.CDLL("/usr/lib/libproc.dylib").proc_pidpath
    function.argtypes = (ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32)
    function.restype = ctypes.c_int
    buf = ctypes.create_string_buffer(4096)
    return os.fsdecode(buf.value) if function(pid, buf, len(buf)) > 0 else None


def started(pid):
    return subprocess.run(["/bin/ps", "-p", str(pid), "-o", "lstart="],
                          capture_output=True, text=True).stdout.strip()


def selected(path):
    return launcher.inside(BASE, str(path.relative_to(BASE)))


def mark(config):
    pending = selected(MARKER.with_suffix(".pending"))
    bind(pending, config)
    pending.chmod(0o600)
    pending.replace(MARKER)


def check_bundle():
    built = json.loads((HERE / "built-binding.json").read_text())
    source = json.loads((HERE / "source-binding.json").read_text())
    assert built["bundle"] == str(BUNDLE) and built["appWasNotLaunched"] and built["noSign"]
    assert sha(HERE / "source-binding.json") == built["sourceBindingSha256"]
    assert sha(HERE / "runtime-binding.json") == built["runtimeBindingSha256"]
    for path, digest in built["bundleFiles"].items():
        assert sha(selected(BUNDLE / path)) == digest
    for path, digest in source["sourceSha256"].items():
        assert sha(selected(SNAP / path)) == source["overlaySha256"].get(path, digest)
    assert sha(selected(SNAP / "apps/desktop/sidecars/node/bin/node")) == built["nodeSha256"]


def state():
    database = selected(DATA / "core.db")
    drafts, proof = [], None
    if database.is_file():
        with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True, timeout=2) as conn:
            drafts = conn.execute("SELECT workspace_id,target,content,saved_at FROM buffer_draft ORDER BY target").fetchall()
            proof = conn.execute("SELECT quit_id FROM quit_completion WHERE singleton=1").fetchone()
    marker = selected(DATA / "exit.marker")
    return {"at": time.time_ns(), "drafts": drafts, "proof": proof,
            "marker": marker.read_text() if marker.exists() else None,
            "workspace": {name: selected(WORK / name).read_text() for name in FILES}}


def children(pid):
    rows = subprocess.check_output(["/bin/ps", "-axo", "pid=,ppid="], text=True)
    return {child: {"image": current, "started": started(child)}
            for child, parent in (map(int, row.split()) for row in rows.splitlines())
            if parent == pid and (current := image(child))}


def expected(out):
    identity = json.loads((out / "ready.json").read_text())
    pid = identity["pid"]
    assert image(pid) == str(IMAGE) == identity["actualImage"]
    assert started(pid) == identity["started"] and identity["started"]
    return identity


def run(round_name):
    check_bundle()
    out = HERE / f"observed-{round_name}"
    out.mkdir()
    old = json.loads(selected(MARKER).read_text())
    assert old["enabled"] is False
    bind(out / "marker.before.json", old)
    if round_name == "cancel-crash":
        for name, content in FILES.items():
            with selected(WORK / name).open("x") as f:
                f.write(content)
    assert bool(old.get("modelTlsPort")) == (round_name == "model-write")
    bind(out / "data.before.json", state())
    seen, signaled, ready, next_children = {}, False, False, 0.0
    with (out / "stdout.txt").open("xb") as stdout, (out / "stderr.txt").open("xb") as stderr:
        try:
            mark(old | {"enabled": True})
            binary, env = launcher.prepare()
            assert binary == IMAGE and env["HOME"] == str(BASE / "home")
            app = subprocess.Popen([sys.executable, HERE / "fail_closed_launcher.py"],
                                   env={}, stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr)
            bind(out / "controller.json", {"pid": app.pid, "expectedImage": str(IMAGE), "identifier": IDENT})
            while app.poll() is None:
                if image(app.pid) == str(IMAGE):
                    if not ready:
                        identity = {"pid": app.pid, "actualImage": str(IMAGE), "started": started(app.pid), "at": time.time_ns()}
                        assert identity["started"]
                        bind(out / "ready.json", identity)
                        print(json.dumps(identity), flush=True)
                        ready = True
                    if time.monotonic() >= next_children:
                        seen.update(children(app.pid))
                        next_children = time.monotonic() + 0.2
                    if round_name == "cancel-crash" and (out / "request-kill.json").is_file() and not signaled:
                        requested = json.loads((out / "request-kill.json").read_text())
                        assert requested["pid"] == app.pid and requested["started"] == expected(out)["started"]
                        bind(out / "before-signal.json", state())
                        app.kill()
                        signaled = True
                time.sleep(0.05)
            status = app.wait()
        finally:
            mark(old)
            bind(out / "marker.after.json", old)
    rejected = subprocess.run([sys.executable, HERE / "fail_closed_launcher.py"], env={}, capture_output=True)
    (out / "disabled-launch.stderr.txt").write_bytes(rejected.stderr)
    deadline = time.monotonic() + 5
    while any(image(pid) == info["image"] and started(pid) == info["started"] for pid, info in seen.items()):
        if time.monotonic() >= deadline:
            break
        time.sleep(0.05)
    for path in selected(DATA / "logs").glob("*.log"):
        (out / path.name).write_bytes(selected(path).read_bytes())
    bind(out / "exit.json", {"pid": app.pid, "status": status, "observedReady": ready,
                            "kill": signaled, "exitAt": time.time_ns(), "launcherRefusal": rejected.returncode,
                            "originalImageAfter": image(app.pid), "seenChildren": seen,
                            "childImagesAfter": {pid: image(pid) for pid in seen},
                            "data": state()})
    print(json.dumps({"pid": app.pid, "wait": status, "disabledLauncher": rejected.returncode}), flush=True)
    assert signaled == (round_name == "cancel-crash")
    assert rejected.returncode == 64 and ready and status == (-9 if signaled else 0)


def main(args):
    assert len(args) >= 2 and args[1] in ROUNDS
    action, round_name = args[:2]
    out = HERE / f"observed-{round_name}"
    if action == "run" and len(args) == 2:
        run(round_name)
    elif action == "state" and len(args) == 3 and args[2] in STEPS:
        identity = expected(out)
        snapshot = state() | {"identity": identity}
        bind(out / f"{args[2]}.json", snapshot)
        print(json.dumps(snapshot, ensure_ascii=False))
    elif action == "request-kill" and args == ["request-kill", "cancel-crash"]:
        assert (out / "after-cancel.json").is_file()
        bind(out / "request-kill.json", expected(out) | {"requestedAt": time.time_ns()})
    else:
        raise ValueError(args)


if __name__ == "__main__":
    main(sys.argv[1:])
