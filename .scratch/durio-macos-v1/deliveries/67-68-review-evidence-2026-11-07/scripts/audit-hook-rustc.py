"""Bind actual rustc inputs and platform artifacts to this verification run."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def options(args, key):
    for index, arg in enumerate(args):
        if arg == key:
            yield args[index + 1]
        elif arg.startswith(key + "="):
            yield arg.removeprefix(key + "=")


mode, compiler, *args = sys.argv[1:]
crate = next(options(args, "--crate-name"), None)
if crate not in {"durio_platform", "durio_supervisor", "durio_desktop"}:
    os.execv(compiler, [compiler, *args])
if mode == "coverage" and crate == "durio_desktop":
    args.extend(["-C", "instrument-coverage"])

root = Path(os.environ["DURIO67_RUST_AUDIT_ROOT"]).resolve()
source = Path(next(arg for arg in args if arg.endswith(".rs"))).resolve(strict=True)
assert source.is_relative_to(root), source
row = {
    "mode": mode,
    "crate": crate,
    "source": str(source),
    "sourceSha256": digest(source),
}
if crate == "durio_platform":
    src = root / "crates/platform/src"
    row["platformSources"] = {
        str(path.relative_to(root)): digest(path) for path in sorted(src.rglob("*.rs"))
    }
else:
    platform = next(
        (
            Path(value.split("=", 1)[1])
            for value in options(args, "--extern")
            if value.partition("=")[0].split(":")[-1] == "durio_platform" and "=" in value
        ),
        None,
    )
    if platform is not None:
        row["externPlatform"] = {"path": str(platform.resolve()), "sha256": digest(platform)}

process = subprocess.run([compiler, *args], check=False, close_fds=False)
row["exitCode"] = process.returncode
if process.returncode == 0:
    out = Path(next(options(args, "--out-dir"), "."))
    extra = next(
        (arg.removeprefix("extra-filename=") for arg in args if arg.startswith("extra-filename=")),
        "",
    )
    emit = next(options(args, "--emit"), "link").split(",")
    if crate == "durio_platform":
        row["platformArtifacts"] = {
            str(path.resolve()): digest(path)
            for kind, suffix in (("link", "rlib"), ("metadata", "rmeta"))
            if kind in emit and (path := out / f"libdurio_platform{extra}.{suffix}").is_file()
        }
    elif "link" in emit:
        row["binaries"] = {
            str(path.resolve()): digest(path)
            for stem in (crate, crate.replace("_", "-"))
            if (path := out / f"{stem}{extra}").is_file()
        }

with open(os.environ["DURIO67_RUST_AUDIT_LOG"], "ab", buffering=0) as log:
    log.write((json.dumps(row, sort_keys=True) + "\n").encode())
sys.exit(process.returncode)
