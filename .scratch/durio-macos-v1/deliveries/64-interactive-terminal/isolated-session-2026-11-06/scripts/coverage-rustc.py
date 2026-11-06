#!/usr/bin/env python3
"""只给平台库和本轮三个测试 crate 加插桩，不重编全依赖。"""
import os
import sys

compiler, *arguments = sys.argv[1:]
if "--crate-name" in arguments:
    name = arguments[arguments.index("--crate-name") + 1]
    if name in {"durio_platform", "session_members", "signal_process"}:
        arguments.extend(["-C", "instrument-coverage"])
os.execv(compiler, [compiler, *arguments])
