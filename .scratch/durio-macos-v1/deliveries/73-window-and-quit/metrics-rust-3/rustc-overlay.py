#!/usr/bin/env python3
"""Use one regular copy of the real Host module tree for the selected Rust mutation."""
import json
import os
from pathlib import Path
import sys
args = sys.argv[1:]
if "--test" in args and "--crate-name" in args and args[args.index("--crate-name") + 1] == "durio_desktop":
    source = Path(os.environ["P173_MUT_SOURCE"])
    indices = [i for i, v in enumerate(args) if v.endswith("apps/desktop/src-tauri/src/main.rs")]
    assert len(indices) == 1, indices
    original = args[indices[0]]
    args[indices[0]] = str(source / "main.rs")
    args += ["-C", "instrument-coverage"]
    with Path(os.environ["P173_MUT_COMPILER"]).open("x") as log:
        json.dump({"crateRootFrom": original, "crateRootUsed": args[indices[0]],
                   "compiler": args[0], "manifestDir": os.environ.get("CARGO_MANIFEST_DIR"),
                   "coverageFlag": True}, log, indent=2)
        log.write("\n")
os.execv(args[0], args)
