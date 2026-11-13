"""Capture the actual local commit and its mandatory pre-commit checks."""
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import subprocess
import sys

out = Path(sys.argv[1])
out.mkdir()
message = out.parent / "commit-message.txt"
git = lambda *args: subprocess.check_output(["git", *args], text=True).strip()
record = {
    "argv": ["git", "commit", "--no-gpg-sign", "-F", str(message)],
    "startedAt": datetime.now(timezone.utc).isoformat(),
    "headBefore": git("rev-parse", "HEAD"),
}
with (out / "stdout.txt").open("wb") as stdout, (out / "stderr.txt").open("wb") as stderr:
    result = subprocess.run(record["argv"], stdout=stdout, stderr=stderr)
record.update(
    finishedAt=datetime.now(timezone.utc).isoformat(),
    exitCode=result.returncode,
    headAfter=git("rev-parse", "HEAD"),
    treeAfter=git("rev-parse", "HEAD^{tree}"),
    outputs={name: hashlib.sha256((out / name).read_bytes()).hexdigest() for name in ("stdout.txt", "stderr.txt")},
)
(out / "result.json").write_text(json.dumps(record, indent=2) + "\n")
print(json.dumps(record))
raise SystemExit(result.returncode)
