#!/usr/bin/env python3
"""Bind the LCOV report to the actually executed desktop test binary."""
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

delivery = Path(__file__).resolve().parent.parent
evidence = Path(sys.argv[2]).resolve()
dest = delivery / "raw"
if len(sys.argv) > 3:
    dest = Path(sys.argv[3]).resolve()
    dest.mkdir()
stderr = (evidence / "stderr.txt").read_text()
binary = Path(re.search(r"Running unittests src/main.rs \((.+)\)", stderr)[1])
profiles = sorted(Path(sys.argv[1]).resolve().glob("*.profraw"))
if not profiles:
    raise SystemExit("the executed tests produced no LLVM profile")
receipt = json.loads((evidence / "receipt.json").read_text())
if receipt["verdict"] != "PASS":
    raise SystemExit("coverage scope did not pass")
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
llvm = sysroot / "lib/rustlib/aarch64-apple-darwin/bin"
merged = profiles[0].parent / "desktop.profdata"
merge = [str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles), "-o", str(merged)]
export = [str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile", str(merged), str(binary)]

with (dest / "coverage-export.stderr.txt").open("wb") as diagnostics:
    subprocess.run(merge, check=True, stderr=diagnostics)
    lcov = subprocess.check_output(export, text=True, stderr=diagnostics)
targets = {
    Path("apps/desktop/src-tauri/src") / file
    for file in (
        "host.rs",
        "run_manager.rs",
        "toolchain.rs",
        "verification.rs",
        "verification/inputs.rs",
        "verification/judge.rs",
        "verification/plan.rs",
    )
}
if len(sys.argv) > 4:
    targets = {Path(name) for name in sys.argv[4:]}
target_by_path = {str(path.resolve()): path for path in targets}
records = [record.strip() for record in lcov.split("end_of_record") if record.strip()]
selected = []
matched = set()
for record in records:
    filename = re.search(r"^SF:(.+)$", record, re.MULTILINE)
    if filename and filename[1] in target_by_path:
        selected.append(record + "\nend_of_record\n")
        matched.add(target_by_path[filename[1]])
if matched != targets:
    raise SystemExit(f"missing measured source files: {targets - matched}")
text = "".join(selected)
(dest / "coverage.lcov.info").write_text(text)
if len(sys.argv) == 3:
    crapper = Path("target/coverage/rust/apps__desktop__src-tauri/lcov.info")
    crapper.parent.mkdir(parents=True, exist_ok=True)
    crapper.write_text(text)
with binary.open("rb") as executable:
    binary_sha256 = hashlib.file_digest(executable, "sha256").hexdigest()
(dest / "coverage-export.json").write_text(json.dumps({
    "binary": str(binary),
    "binarySha256": binary_sha256,
    "profiles": len(profiles),
    "merge": merge,
    "export": export,
    "archivedLcovSources": sorted(map(str, matched)),
}, indent=2) + "\n")
