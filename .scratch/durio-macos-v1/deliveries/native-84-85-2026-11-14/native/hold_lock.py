"""Hold the repository heavy lock for a bounded native UI acceptance session."""
from datetime import datetime, timezone
from pathlib import Path
import json
import os
import time

root = Path(__file__).resolve().parent
stop = root / "STOP"
if stop.exists():
    raise SystemExit("STOP already exists; use a fresh evidence directory")
with (root / "lock-acquired.json").open("x") as output:
    json.dump({"pid": os.getpid(), "at": datetime.now(timezone.utc).isoformat()}, output)
deadline = time.monotonic() + 1800
while not stop.exists() and time.monotonic() < deadline:
    time.sleep(1)
with (root / "lock-released.json").open("x") as output:
    json.dump({"reason": "STOP" if stop.exists() else "deadline", "at": datetime.now(timezone.utc).isoformat()}, output)
