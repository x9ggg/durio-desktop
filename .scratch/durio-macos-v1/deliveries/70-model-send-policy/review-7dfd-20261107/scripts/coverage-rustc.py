#!/usr/bin/env python3
"""Instrument only the desktop crate to reuse the other cached dependencies."""
import os
import sys

compiler, *arguments = sys.argv[1:]
if "--crate-name" in arguments:
    crate = arguments[arguments.index("--crate-name") + 1]
    if crate == "durio_desktop":
        arguments.extend(["-C", "instrument-coverage"])
os.execv(compiler, [compiler, *arguments])
