#!/opt/homebrew/bin/python3
import hashlib
import json
import re
from pathlib import Path
import sys

log, rustc_rows, out = map(Path, sys.argv[1:])
text = log.read_text()
paths = re.findall(r'Running unittests src/main\.rs \(([^\n]+/durio_desktop-[0-9a-f]+)\)', text)
if len(paths) != 1:
    raise SystemExit(f"durio-desktop test executable must be identified once, got {paths}")
path = Path(paths[0]).resolve(strict=True)
row = None
for line in rustc_rows.read_text().splitlines():
    candidate = json.loads(line)
    args = candidate["argv"]
    if "--test" in args and any(arg == "extra-filename=" + path.name.removeprefix("durio_desktop") for arg in args):
        row = candidate
if row is None:
    raise SystemExit("no matching test compiler record")
for linked in row["externs"].values():
    with Path(linked["path"]).open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != linked["sha256"]:
            raise SystemExit(f"extern changed: {linked['path']}")
with path.open("rb") as f:
    row["binary"] = {"path": str(path), "sha256": hashlib.file_digest(f, "sha256").hexdigest()}
out.write_text(json.dumps(row, indent=2) + "\n")
