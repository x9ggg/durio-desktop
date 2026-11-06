"""只读盘点本树 cwd／命令路径的孤儿；不发信号。"""

import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[6]
BASE = Path(__file__).resolve().parents[1]
listed = subprocess.run(["lsof", "-n", "-P", "-d", "cwd", "-Fpcn"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
scoped = {}
record = {}
for line in listed.stdout.splitlines():
    if line.startswith("p"):
        record = {"pid": int(line[1:])}
    elif line.startswith("c"):
        record["name"] = line[1:]
    elif line.startswith("n"):
        cwd = line[1:]
        if cwd == str(ROOT) or cwd.startswith(str(ROOT) + "/"):
            scoped[record["pid"]] = dict(record, cwd=cwd)
processes = subprocess.check_output(["ps", "-axo", "pid=,ppid=,lstart=,command="], text=True)
orphans = []
for line in processes.splitlines():
    fields = line.strip().split(None, 7)
    if len(fields) < 8:
        continue
    pid, parent = map(int, fields[:2])
    command = fields[7]
    if pid > 0 and parent == 1 and (pid in scoped or str(ROOT) in command):
        executable = subprocess.run(["lsof", "-n", "-P", "-a", "-p", str(pid), "-d", "txt", "-Fn"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        paths = [item[1:] for item in executable.stdout.splitlines() if item.startswith("n")]
        orphans.append(dict(scoped.get(pid, {}), pid=pid, ppid=parent, startTime=" ".join(fields[2:7]), command=command, executablePaths=paths))
result = {"root": str(ROOT), "mode": "read-only; no signals", "lsofExitCode": listed.returncode, "orphans": orphans}
(BASE / "checks/orphans-after-hook.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
print(json.dumps(result, ensure_ascii=False))
