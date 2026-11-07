#!/opt/homebrew/bin/python3
import hashlib
import json
import mmap
import os
from pathlib import Path
import sys

compiler, *args = sys.argv[1:]
crate = args[args.index("--crate-name") + 1] if "--crate-name" in args else None
if crate in {"durio_platform", "durio_protocol", "durio_supervisor", "durio_desktop", "workspace_roots", "gen_ts"}:
    root = Path(os.environ["CARGO_MANIFEST_DIR"])
    row = {"manifest": str(root), "compiler": compiler, "argv": args, "externs": {}}
    for arg in args:
        name, sep, raw_path = arg.partition("=")
        if sep and name in {"durio_platform", "durio_protocol"}:
            path = Path(raw_path).resolve()
            with path.open("rb") as artifact:
                row["externs"][name] = {"path": str(path), "sha256": hashlib.file_digest(artifact, "sha256").hexdigest()}
                if name == "durio_platform":
                    with mmap.mmap(artifact.fileno(), 0, access=mmap.ACCESS_READ) as mapped:
                        if mapped.find(b"/private/tmp/d51q1/account-home") >= 0:
                            raise SystemExit("synthetic q1 platform marker in ordinary model-boundary build")
    if crate == "durio_platform":
        source = (root / "src/macos.rs").read_bytes()
        row["macos_sha256"] = hashlib.sha256(source).hexdigest()
        if b"/private/tmp/d51q1/account-home" in source:
            raise SystemExit("synthetic q1 platform marker in ordinary platform source")
    with open(os.environ["DURIO70_PURPOSE_RUSTC_AUDIT"], "a", encoding="utf-8") as log:
        log.write(json.dumps(row) + "\n")
    if os.getenv("DURIO70_PURPOSE_COVERAGE") and crate in {"durio_desktop", "durio_supervisor", "durio_protocol", "durio_platform"}:
        args.extend(("-Cinstrument-coverage",))
os.execv(compiler, [compiler, *args])
