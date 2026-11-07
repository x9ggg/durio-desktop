#!/usr/bin/env python3
"""Instrument the actual protocol generator and its library only."""
import os,sys
args=sys.argv[1:]
if "--crate-name" in args and args[args.index("--crate-name")+1] in {"durio_protocol","gen_ts"}:
    args+=["-C","instrument-coverage","-C","debuginfo=line-tables-only"]
os.execv(args[0],args)
