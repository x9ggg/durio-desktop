#!/usr/bin/env python3
"""只读核对本票独立树中的孤儿；不发送信号，也不记录其他工作区的进程参数。"""

import json
import os
from pathlib import Path
import subprocess
import sys

root = Path.cwd().resolve()
assert root.parent.name == "durio-p1-fix-51-sweep", root
out = Path(sys.argv[1])
assert not out.exists(), out
rows = subprocess.check_output(["ps", "-axo", "pid=,ppid=,uid=,comm="], text=True)
candidates = {}
for row in rows.splitlines():
    fields = row.split(None, 3)
    if len(fields) == 4:
        pid, ppid, uid, command = fields
        if int(ppid) == 1 and int(uid) == os.getuid():
            candidates[int(pid)] = dict(pid=int(pid), ppid=1, uid=int(uid), executable=command)
if candidates:
    result = subprocess.run(["lsof", "-nP", "-a", "-p", ",".join(map(str, candidates)),
                             "-d", "cwd", "-Fn"], capture_output=True, text=True)
    current = None
    for line in result.stdout.splitlines():
        if line.startswith("p"):
            current = candidates.get(int(line[1:]))
        elif line.startswith("n") and current is not None:
            current["cwd"] = line[1:]
owned = []
for current in candidates.values():
    cwd = Path(current.get("cwd", "/"))
    executable = Path(current["executable"])
    if cwd == root or root in cwd.parents or root in executable.parents:
        current["command"] = subprocess.check_output(
            ["ps", "-p", str(current["pid"]), "-o", "command="], text=True).strip()
        current["started"] = subprocess.check_output(
            ["ps", "-p", str(current["pid"]), "-o", "lstart="], text=True).strip()
        owned.append(current)
out.write_text(json.dumps(dict(root=str(root), orphans=owned, signalsSent=[]),
                          ensure_ascii=False, indent=2) + "\n")
print(json.dumps(dict(output=str(out), ownedOrphans=len(owned))))
