"""Record rustc's actual source and platform linkage in the assigned checkout."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def values(args, option):
    for i, arg in enumerate(args):
        if arg == option:
            yield args[i + 1]
        elif arg.startswith(option + "="):
            yield arg.removeprefix(option + "=")


mode, compiler, *args = sys.argv[1:]
crate = next(values(args, "--crate-name"), None)
packages = {
    "durio_platform": "crates/platform",
    "durio_protocol": "crates/protocol",
    "durio_supervisor": "crates/supervisor",
    "durio_desktop": "apps/desktop/src-tauri",
}
if crate not in packages:
    os.execvp(compiler, [compiler, *args])
instrumentation = ["-C", "instrument-coverage"] if mode == "coverage" and crate == "durio_desktop" and "--test" in args else []
args.extend(instrumentation)

root = Path(os.environ["DURIO74_AUDIT_ROOT"]).resolve(strict=True)
package = root / packages[crate]
source = Path(next(arg for arg in args if arg.endswith(".rs"))).resolve(strict=True)
assert source.is_relative_to(package / "src"), source
row = {
    "mode": mode,
    "instrumentationFlags": instrumentation,
    "crate": crate,
    "source": str(source),
    "sources": {
        str(path.relative_to(root)): sha(path)
        for path in sorted((package / "src").rglob("*.rs"))
    },
}
platform = next(
    (
        Path(file).resolve(strict=True)
        for value in values(args, "--extern")
        for name, sep, file in [value.partition("=")]
        if sep and name.split(":")[-1] == "durio_platform"
    ),
    None,
)
if platform is not None:
    row["externPlatform"] = {"path": str(platform), "sha256": sha(platform)}

out = Path(next(values(args, "--out-dir"), "."))
extra = next(
    (v.removeprefix("extra-filename=") for v in args if v.startswith("extra-filename=")),
    "",
)
emits = next(values(args, "--emit"), "link").split(",")
temporary = f"{crate}{extra}.*.rcgu.o"
previous = set(out.glob(temporary)) if "link" in emits else set()
process = subprocess.run([compiler, *args], check=False, close_fds=False)
row["exitCode"] = process.returncode
if process.returncode == 0:
    if crate == "durio_platform":
        row["platformArtifacts"] = {
            str(path.resolve()): sha(path)
            for kind, suffix in (("link", "rlib"), ("metadata", "rmeta"))
            if kind in emits and (path := out / f"libdurio_platform{extra}.{suffix}").is_file()
        }
    elif "link" in emits:
        row["binaries"] = {
            str(path.resolve()): sha(path)
            for stem in (crate, crate.replace("_", "-"))
            if (path := out / f"{stem}{extra}").is_file()
        }
        if row["binaries"]:
            row["newLinkedTemporaries"] = {}
            for path in sorted(set(out.glob(temporary)) - previous):
                info = path.lstat()
                row["newLinkedTemporaries"][str(path.resolve())] = [
                    info.st_dev, info.st_ino, info.st_mtime_ns, info.st_size, info.st_blocks
                ]

with open(os.environ["DURIO74_RUSTC_LOG"], "ab", buffering=0) as log:
    log.write((json.dumps(row, sort_keys=True) + "\n").encode())
sys.exit(process.returncode)
