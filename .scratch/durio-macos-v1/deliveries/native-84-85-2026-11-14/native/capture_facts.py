"""Read-only capture of run counts and non-secret native launch/quit facts."""
from datetime import datetime, timezone
from pathlib import Path
import json
import sqlite3
import subprocess
import sys

root = Path(__file__).resolve().parent
data = Path("/Users/nineofour/Library/Application Support/app.durio.desktop.dev")
connection = sqlite3.connect("file:" + str(data / "core.db") + "?mode=ro", uri=True)
result = {
    "at": datetime.now(timezone.utc).isoformat(),
    "database": str(data / "core.db"),
    "counts": {name: connection.execute("select count(*) from " + name).fetchone()[0]
               for name in ("run", "model_request", "attempt")},
    "workspaces": [dict(zip(("id", "root_path"), row))
                   for row in connection.execute("select id,root_path from workspace order by id")],
    "currentWorkspace": connection.execute("select workspace_id from current_workspace").fetchall(),
    "runStatuses": connection.execute("select id,status from run order by id").fetchall(),
    "runDirectory": sorted(path.name for path in (data / "run").iterdir()),
}
connection.close()
processes = subprocess.check_output(["/bin/ps", "-axo", "pid=,ppid=,comm="], text=True)
result["processes"] = [row.strip() for row in processes.splitlines()
                       if "durio" in row.lower() or "SecurityAgent" in row]
marker = data / "exit.marker"
result["exitMarker"] = marker.read_text() if marker.is_file() else None
host = data / "logs/host.jsonl"
if not host.exists():
    host = data / "logs/host.log"
result["hostLog"] = str(host)
if host.is_file():
    result["lastHostLines"] = host.read_text().splitlines()[-5:]
destination = root / (sys.argv[1] + ".json")
with destination.open("x") as output:
    json.dump(result, output, ensure_ascii=False, indent=2)
    output.write("\n")
print(json.dumps({"saved": str(destination), "counts": result["counts"], "processes": result["processes"]}))
