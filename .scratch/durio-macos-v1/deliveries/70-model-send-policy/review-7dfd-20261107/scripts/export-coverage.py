#!/usr/bin/env python3
"""Export focused desktop LCOV and bind it to the binary executed by the saved check."""
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

delivery = Path(__file__).resolve().parent.parent
run = Path(sys.argv[1]).resolve()
profile_dir = Path(sys.argv[2]).resolve()
receipt = json.loads((run / "receipt.json").read_text())
if receipt["verdict"] != "PASS":
    raise SystemExit(f"coverage check did not pass: {receipt['verdict']}")
stderr = (run / "stderr.txt").read_text()
binary = Path(re.search(r"Running unittests src/main.rs \((.+)\)", stderr)[1])
profiles = sorted(profile_dir.glob("*.profraw"))
if not profiles:
    raise SystemExit("the executed tests produced no LLVM profile")
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
llvm = sysroot / "lib/rustlib/aarch64-apple-darwin/bin"
merged = profile_dir / "desktop.profdata"
merge = [str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles), "-o", str(merged)]
export = [str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile", str(merged), str(binary)]
with (delivery / "raw/coverage-export.stderr.txt").open("wb") as diagnostics:
    subprocess.run(merge, check=True, stderr=diagnostics)
    lcov = subprocess.check_output(export, text=True, stderr=diagnostics)
sources = {
    Path("apps/desktop/src-tauri/src") / name
    for name in ("main.rs", "model_service.rs", "model_settings.rs", "relay.rs", "store/runs.rs")
}
by_absolute_path = {str(path.resolve()): path for path in sources}
selected = []
covered_sources = set()
for record in lcov.split("end_of_record"):
    filename = re.search(r"^SF:(.+)$", record, re.MULTILINE)
    if filename and filename[1] in by_absolute_path:
        selected.append(record.strip() + "\nend_of_record\n")
        covered_sources.add(by_absolute_path[filename[1]])
if covered_sources != sources:
    raise SystemExit(f"missing measured source files: {sources - covered_sources}")
lcov = "".join(selected)
(delivery / "raw/coverage.lcov.info").write_text(lcov)
target = Path("target/coverage/rust/apps__desktop__src-tauri/lcov.info")
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(lcov)
with binary.open("rb") as executable:
    sha256 = hashlib.file_digest(executable, "sha256").hexdigest()
(delivery / "raw/coverage-export.json").write_text(json.dumps({
    "binary": str(binary),
    "binarySha256": sha256,
    "profiles": len(profiles),
    "merge": merge,
    "export": export,
    "archivedSources": sorted(map(str, sources)),
}, indent=2) + "\n")
