#!/usr/bin/env python3
"""Reviewed native73 entry controller: enable once, observe own image, naturally wait/reap, disable."""
import ctypes
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
BASE = Path("/private/tmp/d73q1")
OUT = HERE.parent / "checks/native-red-observation-1"
ID = "app.durio.t73q1"
MARKER = BASE / "native73-marker.json"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")

def image_path(pid):
    lib = ctypes.CDLL("/usr/lib/libproc.dylib")
    lib.proc_pidpath.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32]
    lib.proc_pidpath.restype = ctypes.c_int
    buffer = ctypes.create_string_buffer(4096)
    size = lib.proc_pidpath(pid, buffer, len(buffer))
    return os.fsdecode(buffer.value) if size > 0 else None

def snapshot():
    result = {}
    for relative in ["home/Library/Application Support/" + ID, "home/Library/Caches/" + ID, "account-home", "workspace"]:
        root = BASE / relative
        for parent, dirs, names in os.walk(root, followlinks=False):
            for name in dirs + names:
                path = Path(parent) / name
                info = path.lstat()
                assert info.st_uid == os.getuid() and not stat.S_ISLNK(info.st_mode), path
                key = str(path.relative_to(BASE))
                if stat.S_ISREG(info.st_mode):
                    result[key] = {"bytes": info.st_size, "sha256": sha(path)}
                else:
                    result[key] = {"kind": stat.S_IFMT(info.st_mode)}
    return result

def checked_bundle():
    binding = json.loads((HERE / "prepared-bundle-binding.json").read_text())
    assert BASE.resolve() == BASE and not BASE.is_symlink()
    assert binding["identifier"] == ID and binding["bundle"] == str(BASE / "Durio73.app")
    for name, digest in binding["files"].items():
        path = BASE / name
        for parent in path.parents:
            if parent == BASE:
                break
            assert not parent.is_symlink(), parent
        assert not path.is_symlink() and sha(path) == digest, path
    assert sha(BASE / "fail_closed_launcher.py") == binding["launcherSha256"]
    return binding

def run():
    binding = checked_bundle()
    assert not OUT.exists(), "preserve prior observations"
    marker = json.loads(MARKER.read_text())
    assert marker == binding["marker"] and marker["enabled"] is False
    OUT.mkdir()
    write(OUT / "pre-snapshot.json", snapshot())
    write(OUT / "marker.before.json", marker)
    marker["enabled"] = True
    write(MARKER, marker)
    spec = importlib.util.spec_from_file_location("native73_launcher", BASE / "fail_closed_launcher.py")
    launcher = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(launcher)
    binary, _ = launcher.prepare()
    started = time.time()
    with (OUT / "app.stdout.txt").open("wb") as stdout, (OUT / "app.stderr.txt").open("wb") as stderr:
        process = subprocess.Popen(["/usr/bin/python3", str(BASE / "fail_closed_launcher.py")],
                                   env={}, stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr)
        write(OUT / "controller.json", {"controllerPid": os.getpid(), "pid": process.pid,
              "startedAt": started, "bundle": binding["bundle"], "identifier": ID,
              "expectedImage": str(binary), "appSha256": marker["appSha256"],
              "supervisorSha256": marker["supervisorSha256"], "signalsSentByController": []})
        ready = False
        try:
            while process.poll() is None:
                actual = image_path(process.pid)
                if actual == str(binary) and not ready:
                    write(OUT / "ready.json", {"pid": process.pid, "actualImage": actual,
                          "observedAt": time.time(), "uiReadiness": "must be checked while live by CUA"})
                    print(json.dumps({"ready": True, "pid": process.pid, "identifier": ID}), flush=True)
                    ready = True
                time.sleep(0.1)
            code = process.wait()
        finally:
            marker["enabled"] = False
            write(MARKER, marker)
            write(OUT / "marker.after.json", marker)
        write(OUT / "exit.json", {"pid": process.pid, "exitCode": code, "endedAt": time.time(),
              "naturallyWaitedAndReaped": True, "signalsSentByController": []})
        write(OUT / "post-snapshot.json", snapshot())
        print(json.dumps({"exited": True, "exitCode": code, "entryDisabled": True}), flush=True)

def mark_quit():
    ready = json.loads((OUT / "ready.json").read_text())
    controller = json.loads((OUT / "controller.json").read_text())
    assert image_path(ready["pid"]) == controller["expectedImage"], "never mark an already exited App"
    write(OUT / "quit-action.json", {"at": time.time(), "pid": ready["pid"],
          "action": "CUA requests Cmd-Q with a visibly dirty Monaco buffer; no confirmation click",
          "expected": "App remains open and shows a cancellable quit request"})

if __name__ == "__main__":
    if sys.argv[1:] == ["run-after-review"]:
        run()
    elif sys.argv[1:] == ["mark-quit"]:
        mark_quit()
    else:
        raise SystemExit("native73 requires run-after-review or mark-quit")
