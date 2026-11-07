#!/usr/bin/env python3
"""Own one disabled-entry native73 fixture and its exact Popen children. No post-exit UI query."""
import ctypes
import json
import os
from pathlib import Path
import plistlib
import re
import select
import shutil
import socket
import sqlite3
import stat
import subprocess
import sys
import time
import urllib.request

from prepare import APP, BASE, HERE, ID, KEY, NODE_SHA, PKG, PORT, SNAP, cp, sha, write
import fail_closed_launcher as launcher

DATA = BASE / f"home/Library/Application Support/{ID}"
CACHE = BASE / f"home/Library/Caches/{ID}"
WORKSPACE = BASE / "workspace"
BUNDLE = BASE / (APP + ".app")
IMAGE = BUNDLE / "Contents/MacOS" / PKG
MARKER = BASE / "native73-marker.json"
NODE = SNAP / "apps/desktop/sidecars/node/bin/node"
FAKE = SNAP / "scripts/fake-upstream/serve.mjs"
JOB_PORT = 45473
CLEAN_ENV = {"HOME": str(BASE / "home"), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"}
BASE_RECORD = HERE / "prepared-binding.json"


def image(pid):
    lib = ctypes.CDLL("/usr/lib/libproc.dylib")
    lib.proc_pidpath.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32]
    lib.proc_pidpath.restype = ctypes.c_int
    buffer = ctypes.create_string_buffer(4096)
    count = lib.proc_pidpath(pid, buffer, len(buffer))
    return os.fsdecode(buffer.value) if count > 0 else None


def identity(pid):
    command = subprocess.run(["/bin/ps", "-p", str(pid), "-o", "lstart="],
                             capture_output=True, text=True, check=False)
    return {"pid": pid, "image": image(pid), "start": command.stdout.strip() or None}


def descendants(parent):
    listing = subprocess.check_output(["/bin/ps", "-axo", "pid=,ppid="], text=True)
    parents = [(int(x), int(y)) for x, y in (line.split() for line in listing.splitlines())]
    known = [parent]
    for found in known:
        known.extend(pid for pid, ppid in parents if ppid == found and pid not in known)
    return [identity(pid) for pid in known]


def snapshot():
    result = {}
    for root in [DATA, CACHE, BASE / "account-home", WORKSPACE]:
        for parent, dirs, files in os.walk(root, followlinks=False):
            for name in dirs + files:
                path = Path(parent) / name
                info = path.lstat()
                assert info.st_uid == os.getuid() and not path.is_symlink(), path
                key = str(path.relative_to(BASE))
                result[key] = {"mode": stat.S_IMODE(info.st_mode)}
                if stat.S_ISREG(info.st_mode):
                    result[key].update(bytes=info.st_size, sha256=sha(path))
    return result


def db(offline):
    path = DATA / "core.db"
    if not path.is_file():
        return {}
    assert not path.is_symlink() and path.resolve().is_relative_to(DATA)
    tables = ("workspace", "run", "run_control", "model_request", "attempt", "tool_call",
              "terminal_session", "terminal_instance", "background_job", "draft", "buffer_draft")
    with sqlite3.connect(path.as_uri() + "?mode=ro" + ("&immutable=1" if offline else ""), uri=True) as conn:
        conn.row_factory = sqlite3.Row
        existing = set(row[0] for row in conn.execute("SELECT name FROM sqlite_schema WHERE type='table'"))
        return {table: [
            {key: {"sqliteBlobHex": value.hex()} if isinstance(value, bytes) else value
             for key, value in dict(row).items()}
            for row in conn.execute(f'SELECT * FROM "{table}"')
        ] for table in tables if table in existing}


def local_url(port, path):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(f"http://127.0.0.1:{port}{path}", timeout=1) as response:
        return {"status": response.status, "body": response.read().decode("utf-8")}


def current(pid, upstream, offline=False):
    facts = {"at": time.time(), "owner": identity(pid), "appDescendants": descendants(pid),
             "upstream": identity(upstream), "appData": str(DATA), "cache": str(CACHE),
             "exitMarker": (DATA / "exit.marker").read_text() if (DATA / "exit.marker").is_file() else None,
             "files": {name: (WORKSPACE / name).read_text() for name in ("exit-first.txt", "exit-discard.txt")},
             "store": db(offline)}
    for label, port, path in [("fake", PORT, "/__fake/requests"), ("service", JOB_PORT, "/")]:
        try:
            facts[label] = local_url(port, path)
        except (OSError, ValueError) as error:
            facts[label] = {"failure": str(error)}
    return facts


def prepare():
    assert launcher.BASE == BASE and launcher.ID == ID
    assert not BASE.exists() and not BASE.is_symlink() and not BASE_RECORD.exists()
    assert sha(NODE) == NODE_SHA
    built = json.loads((HERE / "built-binding.json").read_text())
    assert sha(HERE / "source-binding.json") == built["sourceBindingSha256"]
    assert sha(HERE / "runtime-binding.json") == built["runtimeBindingSha256"]
    bundle = Path(built["bundle"])
    for rel, digest in built["fileSha256"].items():
        assert sha(bundle / rel) == digest
    supervisor = Path(built["supervisor"])
    assert sha(supervisor) == built["supervisorSha256"]
    assert sha(bundle / "Contents/MacOS" / PKG) == built["appSha256"]
    # Never create the owned area if the fixed synthetic port is already occupied.
    for port in (PORT, JOB_PORT):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", port))
    BASE.mkdir(mode=0o700)
    for path in [DATA, CACHE, BASE / "account-home/Library/Keychains", WORKSPACE, BASE / "tools/bin"]:
        path.mkdir(mode=0o700, parents=True)
    cp(bundle, BUNDLE)
    cp(supervisor, IMAGE.with_name("durio-supervisor"))
    cp(NODE, BASE / "tools/bin/node")
    npm = BASE / "tools/bin/npm"
    npm.write_text("#!/bin/sh\nexit 64\n")
    npm.chmod(0o700)
    source = SNAP / "apps/desktop/src-tauri/src/test_support.rs"
    serve = source.read_text().split('pub const SERVE_PL: &str = r#"', 1)[1].split('"#;', 1)[0]
    (WORKSPACE / "serve.pl").write_text('$SIG{TERM} = sub { print "NATIVE73_JOB_STOP\\n"; exit 8 }; '
                                       '$SIG{ALRM} = sub { exit 91 }; alarm 360;\n' + serve)
    (WORKSPACE / "terminal73.sh").write_text('''#!/bin/bash
trap 'printf "NATIVE73_TERMINAL_STOP:%s\\n" "$$"; exit 7' TERM
printf 'NATIVE73_TERMINAL_START:%s\\n' "$$"
end=$((SECONDS+360))
while (( SECONDS < end )); do
  if [ -e terminal-go ] && [ ! -e terminal-said ]; then
    printf 'NATIVE73_TERMINAL_AFTER_HIDE:%s\\n' "$$"
    : > terminal-said
  fi
  sleep 0.2
done
exit 91
''')
    (WORKSPACE / "exit-first.txt").write_text("native73 disk-first baseline\n")
    (WORKSPACE / "exit-discard.txt").write_text("native73 disk-discard baseline\n")
    cp(HERE / "fail_closed_launcher.py", BASE / "fail_closed_launcher.py")
    entry = IMAGE.with_name("launcher73")
    entry.write_text('#!/bin/sh\nexec /usr/bin/python3 "/private/tmp/d73q2/fail_closed_launcher.py"\n')
    entry.chmod(0o755)
    plist = BUNDLE / "Contents/Info.plist"
    info = plistlib.loads(plist.read_bytes())
    assert info["CFBundleIdentifier"] == ID
    info["CFBundleExecutable"] = entry.name
    plist.write_bytes(plistlib.dumps(info))
    marker = {"testMarker": launcher.MARKER, "enabled": False, "appData": str(DATA),
              "appCache": str(CACHE), "accountHome": str(BASE / "account-home"),
              "appSha256": built["appSha256"], "supervisorSha256": built["supervisorSha256"]}
    write(MARKER, marker)
    MARKER.chmod(0o600)
    write(BASE_RECORD, {"bundle": str(BUNDLE), "identifier": ID, "image": str(IMAGE), "marker": marker,
          "appAndFixtureFileSha256": {str(p.relative_to(BASE)): sha(p) for root in [BUNDLE, WORKSPACE, BASE / "tools"]
            for p in root.rglob("*") if p.is_file()},
          "launcherSha256": sha(BASE / "fail_closed_launcher.py"), "sourceBindingSha256": built["sourceBindingSha256"],
          "runtimeBindingSha256": built["runtimeBindingSha256"], "fakeSha256": sha(FAKE),
          "fakeImplementationSha256": sha(FAKE.with_name("fake-model.mjs")),
          "supervisorSocketBytes": len(os.fsencode(DATA / "run/supervisor.sock")),
          "gatewaySocketBytes": len(os.fsencode(DATA / "run/gateway.sock")),
          "priorAppLaunched": False})
    print(json.dumps({"identifier": ID, "bundle": str(BUNDLE), "disabled": True}))


def set_marker(value):
    assert not MARKER.is_symlink() and MARKER.resolve().is_relative_to(BASE)
    path = MARKER.with_suffix(".new")
    write(path, value)
    path.chmod(0o600)
    path.replace(MARKER)


def path_for(phase):
    assert re.fullmatch(r"(clean|active|reopen)-[1-9][0-9]*", phase)
    return HERE.parent / "checks" / ("native-green-" + phase)


def run(phase):
    out = path_for(phase)
    assert not out.exists()
    assert BASE.resolve() == BASE and launcher.ID == ID
    binding = json.loads(BASE_RECORD.read_text())
    marker = json.loads(MARKER.read_text())
    assert marker == binding["marker"] and marker["enabled"] is False
    for rel, digest in binding["appAndFixtureFileSha256"].items():
        # Only two editable buffers and owned terminal control files can change after preparation.
        if rel in {"workspace/exit-first.txt", "workspace/exit-discard.txt"}:
            continue
        path = BASE / rel
        assert not path.is_symlink() and path.resolve().is_relative_to(BASE) and sha(path) == digest, path
    assert sha(BASE / "fail_closed_launcher.py") == binding["launcherSha256"]
    assert sha(NODE) == NODE_SHA and sha(FAKE) == binding["fakeSha256"]
    assert sha(FAKE.with_name("fake-model.mjs")) == binding["fakeImplementationSha256"]
    out.mkdir()
    write(out / "marker.before.json", marker)
    write(out / "pre-snapshot.json", snapshot())
    fake = None
    observed = []
    with (out / "upstream.stderr.txt").open("xb") as fake_err, (out / "app.stdout.txt").open("xb") as stdout, (out / "app.stderr.txt").open("xb") as stderr:
        try:
            fake = subprocess.Popen([str(NODE), str(FAKE)], env={**CLEAN_ENV, "DURIO_FAKE_UPSTREAM_PORT": str(PORT),
                "DURIO_FAKE_UPSTREAM_KEY": KEY}, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=fake_err)
            assert select.select([fake.stdout], [], [], 6)[0], "fake loopback bootstrap timed out"
            ready = fake.stdout.readline()
            (out / "upstream.ready.txt").write_bytes(ready)
            assert fake.poll() is None and json.loads(ready)["port"] == PORT
            set_marker({**marker, "enabled": True})
            binary, env = launcher.prepare()
            assert binary == IMAGE and env == CLEAN_ENV
            app = subprocess.Popen(["/usr/bin/python3", str(BASE / "fail_closed_launcher.py")],
                env={}, stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr)
            write(out / "controller.json", {"pid": app.pid, "expectedImage": str(IMAGE), "bundle": str(BUNDLE),
                  "upstreamPid": fake.pid, "identifier": ID, "controllerPid": os.getpid(),
                  "expectedAppSha256": marker["appSha256"], "armedAt": time.time()})
            ready_written = False
            seen = set()
            while app.poll() is None:
                actual = image(app.pid)
                if actual == str(IMAGE):
                    if not ready_written:
                        write(out / "ready.json", {"pid": app.pid, "actualImage": actual, "at": time.time(), "identity": identity(app.pid)})
                        print(json.dumps({"pid": app.pid, "identifier": ID, "liveImage": actual, "phase": phase}), flush=True)
                        ready_written = True
                    for item in descendants(app.pid):
                        pair = (item["pid"], item["start"], item["image"])
                        if item["image"] and pair not in seen:
                            seen.add(pair)
                            observed.append(item)
                time.sleep(0.15)
            status = app.wait()
            write(out / "exit.json", {"pid": app.pid, "status": status, "naturalWaitReap": True,
                  "appSignalsSentByController": [], "at": time.time()})
            write(out / "post-state-before-fixture-close.json", current(app.pid, fake.pid, offline=True))
            write(out / "observed-owned.json", {"seen": observed, "afterExit": [identity(item["pid"]) for item in observed]})
        finally:
            set_marker(marker)
            write(out / "marker.after.json", marker)
            if fake:
                fake.stdin.close()
                fake_exit = fake.wait(timeout=10)
                write(out / "upstream-exit.json", {"pid": fake.pid, "status": fake_exit, "identityAfter": identity(fake.pid), "close": "own stdin EOF then wait"})
    reject = subprocess.run(["/usr/bin/python3", str(BASE / "fail_closed_launcher.py")], env={},
                            capture_output=True, check=False)
    (out / "disabled-entry.stdout.txt").write_bytes(reject.stdout)
    (out / "disabled-entry.stderr.txt").write_bytes(reject.stderr)
    assert reject.returncode == 64
    write(out / "post-snapshot.json", snapshot())
    logs = out / "logs"
    logs.mkdir()
    for p in (DATA / "logs").rglob("*.log"):
        assert not p.is_symlink() and p.resolve().is_relative_to(DATA / "logs"), p
        dst = logs / p.relative_to(DATA / "logs")
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, dst)
    print(json.dumps({"phase": phase, "status": status, "pid": app.pid, "disabledEntryStatus": reject.returncode}), flush=True)


def after_first_controller(phase):
    out = path_for(phase)
    ctrl = json.loads((out / "controller.json").read_text())
    result = json.loads((out / "exit.json").read_text())
    assert ctrl["pid"] == result["pid"] and image(ctrl["pid"]) is None
    assert image(ctrl["upstreamPid"]) is None
    assert json.loads(MARKER.read_text())["enabled"] is False
    facts = current(ctrl["pid"], ctrl["upstreamPid"], offline=True)
    write(out / "post-state-read-only.json", facts)
    write(out / "post-snapshot-read-only.json", snapshot())
    logs = out / "logs"
    logs.mkdir()
    for path in (DATA / "logs").rglob("*.log"):
        assert not path.is_symlink() and path.resolve().is_relative_to(DATA / "logs")
        dst = logs / path.relative_to(DATA / "logs")
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, dst)
    reject = subprocess.run(["/usr/bin/python3", str(BASE / "fail_closed_launcher.py")],
                            env={}, capture_output=True, check=False)
    assert reject.returncode == 64
    (out / "disabled-entry.stdout.txt").write_bytes(reject.stdout)
    (out / "disabled-entry.stderr.txt").write_bytes(reject.stderr)
    print(json.dumps({"samePidReaped": ctrl["pid"], "status": result["status"], "exitMarker": facts["exitMarker"],
                      "fileReadback": facts["files"], "disabledLauncherStatus": reject.returncode}))


def observe(phase, label):
    assert re.fullmatch(r"[a-z][a-z0-9-]{2,45}", label)
    out = path_for(phase)
    ctrl = json.loads((out / "controller.json").read_text())
    ready = json.loads((out / "ready.json").read_text())
    assert ctrl["pid"] == ready["pid"] and identity(ctrl["pid"]) == ready["identity"], "exact app is no longer live"
    result = current(ctrl["pid"], ctrl["upstreamPid"])
    write(out / (label + ".json"), result)
    print(json.dumps({"label": label, "pid": ctrl["pid"], "sameLiveApp": True,
          "counts": {table: len(items) for table, items in result["store"].items()},
          "service": result["service"], "fake": len(json.loads(result["fake"].get("body", "[]")))}))


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["prepare"]:
        prepare()
    elif len(args) == 2 and args[0] == "run":
        run(args[1])
    elif len(args) == 2 and args[0] == "after-first-controller":
        after_first_controller(args[1])
    elif len(args) == 3 and args[0] == "observe":
        observe(args[1], args[2])
    else:
        raise SystemExit("native73 controller: prepare | run PHASE | observe PHASE LABEL")
