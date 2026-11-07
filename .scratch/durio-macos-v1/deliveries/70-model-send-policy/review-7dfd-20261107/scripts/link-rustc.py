#!/usr/bin/env python3
"""Record the platform inputs and selected externs while forwarding every compiler argument."""
import hashlib
import json
import mmap
import os
import sys
from pathlib import Path

Q1_ACCOUNT_HOME = b"/private/tmp/d51q1/account-home"
AFFECTED = {"durio_platform", "durio_supervisor", "durio_desktop", "workspace_roots"}

compiler, *arguments = sys.argv[1:]
crate = arguments[arguments.index("--crate-name") + 1] if "--crate-name" in arguments else None
if crate in AFFECTED:
    manifest = Path(os.environ["CARGO_MANIFEST_DIR"]).resolve()
    event = {
        "crate": crate,
        "manifest": str(manifest),
        "test": "--test" in arguments,
    }
    invalid = False
    if crate == "durio_platform":
        source = (manifest / "src/macos.rs").read_bytes()
        event["platformMacosSourceSha256"] = hashlib.sha256(source).hexdigest()
        invalid = Q1_ACCOUNT_HOME in source
    prefix = "durio_platform="
    externs = [
        arguments[index + 1]
        for index, value in enumerate(arguments[:-1])
        if value == "--extern" and arguments[index + 1].startswith(prefix)
    ]
    if externs:
        if len(externs) != 1:
            raise SystemExit("multiple linked artifacts for durio_platform")
        artifact = Path(externs[0][len(prefix):]).resolve()
        with artifact.open("rb") as linked:
            event["platformExtern"] = str(artifact)
            event["platformExternSha256"] = hashlib.file_digest(linked, "sha256").hexdigest()
            with mmap.mmap(linked.fileno(), 0, access=mmap.ACCESS_READ) as mapped:
                invalid |= mapped.find(Q1_ACCOUNT_HOME) >= 0
    event["knownQ1MarkerPresent"] = invalid
    with open(os.environ["DURIO_MODEL_LINK_RECEIPT"], "a", encoding="utf-8") as receipt:
        receipt.write(json.dumps(event) + "\n")
    if invalid:
        raise SystemExit("synthetic q1 platform marker in an ordinary model-boundary build")

os.execv(compiler, [compiler, *arguments])
