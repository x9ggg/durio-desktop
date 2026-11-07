"""Export the changed Rust modules from the actual tested desktop artifact."""
from pathlib import Path
import hashlib
import json
import re
import subprocess

root = Path.cwd().resolve()
delivery = Path(__file__).resolve().parents[1]
case = "02-jobs-green"
binding = json.loads((delivery / f"checks/{case}-platform-binding.json").read_text())
receipt = json.loads((delivery / f"checks/{case}/receipt.json").read_text())
assert receipt["verdict"] == "PASS"
binary = Path(binding["desktop"]["path"])
with binary.open("rb") as source:
    assert hashlib.file_digest(source, "sha256").hexdigest() == binding["desktop"]["sha256"]
profiles = root / "target/coverage" / case
raw = sorted(profiles.glob("*.profraw"))
assert raw
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
llvm = sysroot / "lib/rustlib/aarch64-apple-darwin/bin"
merged = profiles / "desktop.profdata"
merge = [str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, raw), "-o", str(merged)]
export = [str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile", str(merged), str(binary)]
with (delivery / "quality/llvm-export.stderr.txt").open("xb") as stderr:
    subprocess.run(merge, check=True, stderr=stderr)
    lcov = subprocess.check_output(export, text=True, stderr=stderr)
sources = {root / "apps/desktop/src-tauri/src" / part for part in ("run_manager.rs", "run_manager/services.rs")}
selected = []
observed = set()
for record in lcov.split("end_of_record"):
    match = re.search(r"^SF:(.+)$", record, re.MULTILINE)
    if match and (path := Path(match[1])) in sources:
        selected.append(record.strip() + "\nend_of_record\n")
        observed.add(path)
assert observed == sources, (observed, sources)
report = "".join(selected)
(delivery / "quality/host-lcov.info").write_text(report)
local = root / "target/coverage/rust/apps__desktop__src-tauri/lcov.info"
local.parent.mkdir(parents=True, exist_ok=True)
local.write_text(report)
print(json.dumps({
    "desktop": binding["desktop"],
    "profiles": len(raw),
    "merge": merge,
    "export": export,
    "sources": sorted(str(path.relative_to(root)) for path in observed),
}, indent=2))
