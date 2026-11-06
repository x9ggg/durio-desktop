"""只读盘点 PPID 1 的本责任树进程，记录 cwd 与身份，不发任何信号。"""
import datetime
import json
from pathlib import Path
import subprocess

W = Path.cwd()
assert W == Path("/Users/nineofour/.codex/worktrees/durio-p1-fix-62-sweep/Durio-desktop")
raw = subprocess.run(["ps", "-axo", "pid=,ppid=,lstart=,stat=,command="], capture_output=True, text=True, check=True).stdout
records = {}
for line in raw.splitlines():
    v = line.split(None, 8)
    if len(v) == 9 and v[1] == "1":
        pid = int(v[0])
        records[pid] = {"pid": pid, "ppid": 1, "started": " ".join(v[2:7]), "stat": v[7], "command": v[8]}
args = ["lsof", "-a", "-p", ",".join(map(str, records)), "-d", "cwd", "-Fpn"]
r = subprocess.run(args, capture_output=True, text=True)
current = None
cwd = {}
for line in r.stdout.splitlines():
    if line.startswith("p"):
        current = int(line[1:])
    elif line.startswith("n") and current in records:
        cwd[current] = line[1:]
owned = []
for pid, record in records.items():
    location = cwd.get(pid)
    if location == str(W) or (location and location.startswith(str(W) + "/")):
        owned.append(dict(record, cwd=location))
executable_matches = [dict(record, cwd=cwd.get(pid)) for pid, record in records.items() if str(W) in record["command"]]
print(json.dumps({"time": datetime.datetime.now(datetime.timezone.utc).isoformat(), "root": str(W), "ppid1Records": len(records), "visibleCwdCount": len(cwd), "lsofExit": r.returncode, "ownedByCwd": owned, "executablePathMatches": executable_matches, "signalsSent": []}, ensure_ascii=False, indent=2))
