"""Bind focused LLVM profiles to the tested desktop artifact and export changed sources."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

repo, profiles, binding, receipt, dest = map(Path, sys.argv[1:])
repo = repo.resolve(strict=True)
desktop = json.loads(binding.read_text())["desktop"]
result = json.loads(receipt.read_text())
assert result["verdict"] == "PASS", result["verdict"]
binary = Path(desktop["path"])
with binary.open("rb") as stream:
    assert hashlib.file_digest(stream, "sha256").hexdigest() == desktop["sha256"]
raw = sorted(profiles.glob("*.profraw"))
assert raw
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
llvm = sysroot / "lib/rustlib/aarch64-apple-darwin/bin"
merged = profiles / "desktop.profdata"
merge = [str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, raw), "-o", str(merged)]
export = [str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile", str(merged), str(binary)]
with (dest / "llvm-export.stderr.txt").open("wb") as stderr:
    subprocess.run(merge, check=True, stderr=stderr)
    report = subprocess.check_output(export, text=True, stderr=stderr)
sources = {repo / "apps/desktop/src-tauri/src" / path for path in (
    "buffers.rs", "buffers/live.rs", "main.rs", "restore.rs", "run_manager/files/write.rs",
)}
selected = []
observed = set()
for record in report.split("end_of_record"):
    match = re.search(r"^SF:(.+)$", record, re.MULTILINE)
    if match and (path := Path(match[1])) in sources:
        selected.append(record.strip() + "\nend_of_record\n")
        observed.add(path)
assert observed == sources, (observed, sources)
lcov = "".join(selected)
(dest / "host-lcov.info").write_text(lcov)
local = repo / "target/coverage/rust/editor-handoff/lcov.info"
local.parent.mkdir(parents=True, exist_ok=True)
local.write_text(lcov)
print(json.dumps({
    "desktop": desktop,
    "rawProfiles": len(raw),
    "mergeArgv": merge,
    "exportArgv": export,
    "sources": sorted(str(path.relative_to(repo)) for path in observed),
}, indent=2))
