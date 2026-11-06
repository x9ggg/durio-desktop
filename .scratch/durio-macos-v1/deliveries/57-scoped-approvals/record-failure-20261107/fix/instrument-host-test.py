#!/usr/bin/env python3
"""只给真正 durio_desktop 测试 harness 插桩；普通依赖复用。"""
import os
import sys

args = sys.argv[1:]
if "--test" in args and "--crate-name" in args and args[args.index("--crate-name") + 1] == "durio_desktop":
    args += ["-C", "instrument-coverage"]
os.execv(args[0], args)
