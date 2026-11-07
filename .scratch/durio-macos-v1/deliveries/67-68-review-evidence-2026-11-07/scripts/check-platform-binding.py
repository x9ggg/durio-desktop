"""Verify the platform dependency recorded by actual rustc link commands."""

import hashlib
import json
from pathlib import Path
import sys


log, receipt, binary, supervisor = map(Path, sys.argv[1:])
expected = json.loads(receipt.read_text())["inputs"]
rows = [json.loads(line) for line in log.read_text().splitlines()]
compiled = set()
linked = {}
for row in rows:
    if row["exitCode"] != 0:
        continue
    if row["crate"] == "durio_platform":
        for source, sha in row["platformSources"].items():
            assert expected[source] == sha, (source, sha, expected[source])
        compiled.update(row["platformArtifacts"].items())
    elif "externPlatform" in row:
        pair = row["externPlatform"]["path"], row["externPlatform"]["sha256"]
        if row.get("binaries"):
            assert pair in compiled, (row["crate"], pair)
            for name, sha in row["binaries"].items():
                linked[name, sha] = pair

with binary.open("rb") as file:
    desktop_sha = hashlib.file_digest(file, "sha256").hexdigest()
with supervisor.open("rb") as file:
    supervisor_sha = hashlib.file_digest(file, "sha256").hexdigest()
desktop_dep = linked[str(binary.resolve()), desktop_sha]
supervisor_deps = sorted({dep for (_, sha), dep in linked.items() if sha == supervisor_sha})
assert supervisor_deps, "the executed supervisor's binary SHA is missing from rustc output"
print(json.dumps({
    "platformArtifactsFromThisWorktree": len(compiled),
    "desktop": {"path": str(binary), "sha256": desktop_sha, "platform": desktop_dep},
    "supervisor": {"path": str(supervisor), "sha256": supervisor_sha, "platform": supervisor_deps},
}, indent=2))
