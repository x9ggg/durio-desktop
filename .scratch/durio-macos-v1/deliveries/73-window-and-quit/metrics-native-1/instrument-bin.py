#!/usr/bin/env python3
"""Instrument only the q3 App binary. The normal target and sidecar are unaffected."""
import json
import os
from pathlib import Path
import sys

args = sys.argv[1:]
if "--crate-name" in args and args[args.index("--crate-name") + 1] == "durio_desktop_native73_cov":
    assert "--test" not in args
    args += ["-C", "instrument-coverage", "-C", "debuginfo=line-tables-only"]
    with Path(os.environ["P173_NATIVE_RUSTC_LOG"]).open("x") as log:
        json.dump({"crate": "durio_desktop_native73_cov", "compiler": args[0],
                   "manifest": os.environ.get("CARGO_MANIFEST_DIR"), "instrumentCoverage": True,
                   "argv": args}, log, indent=2)
        log.write("\n")
os.execv(args[0], args)
