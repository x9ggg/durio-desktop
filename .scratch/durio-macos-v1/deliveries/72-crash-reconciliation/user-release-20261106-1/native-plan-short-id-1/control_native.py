#!/usr/bin/env python3
"""Launch only this pinned synthetic bundle, then wait for a normal UI exit."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
D = HERE.parent
BASE = Path("/private/tmp/durio-t72-user-release-20261106-1")
assert len(sys.argv) == 2 and sys.argv[1] in {"1", "2", "3"}
number = sys.argv[1]
OUT = D / "checks/native72a-short-id-observation-1"
OUT.mkdir(exist_ok=True)
log = OUT / f"app-{number}.log"
identity = OUT / f"identity-{number}.json"
exit_file = OUT / f"exit-{number}.json"
assert not log.exists() and not identity.exists() and not exit_file.exists()
binding = json.loads((D / "checks/native-bundle-short-id-prepared-1/binding.json").read_text())
for name, digest in binding["fileSha256"].items():
    path = Path(name)
    assert not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest() == digest, name
entry = BASE / "Durio72A.app/Contents/MacOS/launcher72a"
started = datetime.datetime.now(datetime.timezone.utc).isoformat()
with log.open("xb") as output:
    child = subprocess.Popen([str(entry)], env={}, cwd=BASE, stdout=output, stderr=subprocess.STDOUT)
    ps = subprocess.run(["/bin/ps", "-p", str(child.pid), "-o", "pid=,ppid=,pgid=,lstart=,command="], capture_output=True, text=True)
    assert ps.returncode == 0, ps.stderr
    record = {"pid": child.pid, "startedAt": started, "argv": [str(entry)], "callerEnvironment": "empty", "ps": ps.stdout, "appSha256": binding["marker"]["appSha256"], "identifier": binding["identifier"], "base": str(BASE)}
    identity.write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(record), flush=True)
    code = child.wait()
exit_file.write_text(json.dumps({**record, "finishedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(), "returncode": code, "waitedAndReaped": True}, indent=2) + "\n")
assert code == 0, code
