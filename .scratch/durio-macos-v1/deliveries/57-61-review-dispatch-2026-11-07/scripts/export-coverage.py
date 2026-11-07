"""Export the touched sources from the LLVM profiles of the bound desktop binary."""

import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys


root, profiles_dir, binding, receipt, dest = map(Path, sys.argv[1:])
root = root.resolve(strict=True)
facts = json.loads(binding.read_text())["desktop"]
assert json.loads(receipt.read_text())["verdict"] == "PASS"
binary = Path(facts["path"])
with binary.open("rb") as file:
    assert hashlib.file_digest(file, "sha256").hexdigest() == facts["sha256"]
profiles = sorted(profiles_dir.glob("*.profraw"))
assert profiles
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
llvm = sysroot / "lib/rustlib/aarch64-apple-darwin/bin"
merged = profiles_dir / "desktop.profdata"
merge = [str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles), "-o", str(merged)]
export = [str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile", str(merged), str(binary)]

dest.mkdir()
with (dest / "export.stderr.txt").open("wb") as errors:
    subprocess.run(merge, check=True, stderr=errors)
    lcov = subprocess.check_output(export, text=True, stderr=errors)
sources = {
    root / "apps/desktop/src-tauri/src/run_manager.rs",
    root / "apps/desktop/src-tauri/src/run_manager/files/write.rs",
    root / "apps/desktop/src-tauri/src/run_manager/services.rs",
}
selected = []
observed = set()
for record in lcov.split("end_of_record"):
    match = re.search(r"^SF:(.+)$", record, re.MULTILINE)
    if match and (source := Path(match[1])) in sources:
        selected.append(record.strip() + "\nend_of_record\n")
        observed.add(source)
assert observed == sources, observed
result = "".join(selected)
(dest / "lcov.info").write_text(result)
crapper = root / "target/coverage/rust/apps__desktop__src-tauri/lcov.info"
crapper.parent.mkdir(parents=True, exist_ok=True)
crapper.write_text(result)
print(json.dumps({
    "desktop": facts,
    "profiles": len(profiles),
    "merge": merge,
    "export": export,
    "sources": sorted(str(path.relative_to(root)) for path in observed),
}, indent=2))
