"""Match the executables Cargo ran to the actual local rustc invocations."""

import hashlib
import json
import os
from pathlib import Path
import re
import sys


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


root, stderr, input_manifest, supervisor, *logs = map(Path, sys.argv[1:])
root = root.resolve(strict=True)
equivalent = os.environ.get("DURIO57_EQUIVALENT_PLATFORM_ROOT")
equivalent = Path(equivalent).resolve(strict=True) if equivalent else None
manifest = json.loads(input_manifest.read_text())
expected = manifest.get("inputs", manifest)
desktop_tests = set(re.findall(
    r"Running unittests src/main.rs \((.+/durio_desktop-[^/]+)\)",
    stderr.read_text(),
))
assert len(desktop_tests) == 1, desktop_tests
desktop = Path(desktop_tests.pop()).resolve(strict=True)
supervisor = supervisor.resolve(strict=True)

compiled = {}
links = []
for log in logs:
    for line in log.read_text().splitlines():
        row = json.loads(line)
        if row["exitCode"] != 0:
            continue
        origin = Path(row["source"])
        if not origin.is_relative_to(root):
            if row["crate"] not in ("durio_platform", "durio_supervisor"):
                raise SystemExit(f"desktop compiler used a different checkout: {origin}")
            assert equivalent and origin.is_relative_to(equivalent), origin
        for artifact in row.get("platformArtifacts", {}).items():
            compiled[artifact] = (row["source"], row["sources"])
        if "externPlatform" in row and row.get("binaries"):
            links.append(row)


def bound(path, crate, is_executed_path):
    file_sha = sha(path)
    for row in reversed(links):
        if row["crate"] != crate:
            continue
        aliases = [
            name for name, value in row["binaries"].items()
            if value == file_sha and (not is_executed_path or Path(name) == path)
        ]
        if not aliases:
            continue
        dependency = row["externPlatform"]
        platform_origin, platform_sources = compiled[dependency["path"], dependency["sha256"]]
        for source, digest in (platform_sources | row["sources"]).items():
            assert expected[source] == digest, (source, digest, expected[source])
        assert sha(Path(dependency["path"])) == dependency["sha256"], dependency
        return {
            "path": str(path),
            "sha256": file_sha,
            "compilerOutputs": aliases,
            "compilerSource": row["source"],
            "sourceCount": len(row["sources"]),
            "externPlatform": dependency,
            "platformCompilerSource": platform_origin,
        }
    raise SystemExit(f"no actual linked compiler artifact for {path}")


print(json.dumps({
    "compiledPlatformArtifacts": len(compiled),
    "desktop": bound(desktop, "durio_desktop", True),
    "supervisor": bound(supervisor, "durio_supervisor", False),
}, indent=2))
