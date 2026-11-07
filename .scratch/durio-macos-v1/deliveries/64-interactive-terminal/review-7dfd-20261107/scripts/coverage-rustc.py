#!/usr/bin/env python3
"""Instrument only the desktop crate; reuse the regular cached dependencies."""
import os
import sys

compiler, *arguments = sys.argv[1:]
if "--crate-name" in arguments:
    if arguments[arguments.index("--crate-name") + 1] == "durio_desktop":
        arguments.extend(["-C", "instrument-coverage"])
os.execv(compiler, [compiler, *arguments])
