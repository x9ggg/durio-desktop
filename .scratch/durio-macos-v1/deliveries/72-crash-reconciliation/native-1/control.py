#!/usr/bin/env python3
"""票 72 受控原生崩溃观察。只管理本脚本启动、身份再次匹配的 debug app；不用进程组信号。"""
import datetime, hashlib, json, os, signal, subprocess, sys
from pathlib import Path
REPO = Path(__file__).resolve().parents[5]
APP = Path("/private/tmp/durio-t72-native-20261106-1/Durio72.app/Contents/MacOS/durio-desktop")
BASE = Path("/private/tmp/durio-t72-native-20261106-1")
SHORT = Path("/private/tmp/t72n1")
OUT = Path(__file__).resolve().parent

def current(pid):
    result = subprocess.run(["/bin/ps", "-ww", "-o", "lstart=,args=", "-p", str(pid)], text=True, capture_output=True, check=True)
    return result.stdout.strip()

def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()

if sys.argv[1] == "launch":
    if SHORT.is_symlink():
        assert SHORT.resolve() == BASE.resolve()
    else:
        SHORT.symlink_to(BASE, target_is_directory=True)
    upstream = json.loads((BASE / "upstream.json").read_text())
    env = {
        "HOME": str(SHORT / "home"), "PATH": "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
        "DURIO_MODEL_BASE_URL": f"http://127.0.0.1:{upstream['port']}/v1",
        "DURIO_MODEL_ID": "fake-model", "DURIO_MODEL_SERVICE": "Synthetic crash 72",
        "DURIO_MODEL_CREDENTIAL_ENV": "DURIO_SYNTHETIC_72", "DURIO_SYNTHETIC_72": "synthetic-72-no-real-provider",
    }
    attempt = sys.argv[2]
    with (OUT / f"app-{attempt}.log").open("wb") as log:
        child = subprocess.Popen([str(APP.with_name("launcher72"))], env={}, cwd=REPO, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT)
        import time
        for _ in range(200):
            if child.poll() is not None: raise RuntimeError("launcher refused; read app log")
            if current(child.pid).endswith(str(APP)): break
            time.sleep(0.01)
        else: raise RuntimeError("launcher did not exec the pinned app")
        record = {"pid": child.pid, "identity": current(child.pid), "executable": str(APP), "sha256": hashlib.sha256(APP.read_bytes()).hexdigest(), "startedAt": now(), "home": env["HOME"], "data": str(BASE / "home/Library/Application Support/app.durio.desktop.dev.native72")}
        (OUT / f"identity-{attempt}.json").write_text(json.dumps(record, indent=2) + "\n")
        print(json.dumps(record), flush=True)
        code = child.wait()
        (OUT / f"exit-{attempt}.json").write_text(json.dumps({"pid":child.pid,"returncode":code,"at":now()}) + "\n")
        print(f"app returncode={code}", flush=True)
elif sys.argv[1] == "kill":
    attempt = sys.argv[2]
    record = json.loads((OUT / f"identity-{attempt}.json").read_text())
    observed = current(record["pid"])
    assert observed == record["identity"], (observed, record)
    assert str(APP) in observed and record["executable"] == str(APP)
    assert hashlib.sha256(APP.read_bytes()).hexdigest() == record["sha256"]
    event = {"pid":record["pid"],"identityRechecked":observed,"signal":"SIGKILL","at":now(),"scope":"only debug app started by this helper"}
    (OUT / f"kill-{attempt}.json").write_text(json.dumps(event, indent=2) + "\n")
    os.kill(record["pid"], signal.SIGKILL)
    print(json.dumps(event))
else:
    raise SystemExit("launch <attempt> | kill <attempt>")
