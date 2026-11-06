#!/usr/bin/env python3
"""72-A 专用新 bundle 入口；只有固定 marker、路径、二进制 hash 通过才执行宿主。"""
import hashlib
import json
import os
from pathlib import Path
import sys

BASE = Path("/private/tmp/durio-t72-user-release-20261106-1")
SHORT = Path("/private/tmp/t72a1")
IDENTIFIER = "app.durio.t72a1106"
MARKER = "durio-t72a-native-20261106-1-v3-short-id"

def inside(root, relative):
    target = root / relative
    for path in [target, *target.parents]:
        if path == root:
            break
        if path.is_symlink():
            raise ValueError(f"symlink refused before app exec: {path}")
    if not target.resolve().is_relative_to(root):
        raise ValueError("path escaped the new isolated base")
    return target

def prepare(base, short):
    if base.is_symlink() or base.resolve(strict=True) != base:
        raise ValueError("new base must be canonical")
    if not short.is_symlink() or short.resolve(strict=True) != base:
        raise ValueError("new short HOME does not identify the fixed base")
    marker = json.loads(inside(base, "native72a-marker.json").read_text())
    if marker.get("testMarker") != MARKER or marker.get("enabled") is not True:
        raise ValueError("new marker absent, wrong, or disabled")
    home = inside(base, "home")
    data = inside(base, f"home/Library/Application Support/{IDENTIFIER}")
    cache = inside(base, f"home/Library/Caches/{IDENTIFIER}")
    if marker.get("appData") != str(data) or marker.get("appCache") != str(cache):
        raise ValueError("marker must bind both new data and cache paths")
    for name in ["supervisor.sock", "gateway.sock"]:
        actual = short / f"home/Library/Application Support/{IDENTIFIER}/run" / name
        if len(os.fsencode(actual)) >= 104:
            raise ValueError("control socket path too long before app exec")
    account = inside(base, "account-home")
    if marker.get("accountHome") != str(account):
        raise ValueError("synthetic account-home binding mismatch")
    for suffix in ["account-home", "account-home/Library", "account-home/Library/Keychains"]:
        path = inside(base, suffix)
        if not path.is_dir() or path.stat().st_uid != os.getuid():
            raise ValueError("synthetic account path must be an owned directory")
    binary = inside(base, "Durio72A.app/Contents/MacOS/durio-desktop")
    supervisor = inside(base, "Durio72A.app/Contents/MacOS/durio-supervisor")
    for path, key in [(binary, "appSha256"), (supervisor, "supervisorSha256")]:
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != marker.get(key):
            raise ValueError(f"pinned binary mismatch: {path.name}")
    env = {"HOME": str(short / "home"), "PATH": "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"}
    return binary, env, {"home": str(home), "data": str(data), "cache": str(cache)}

def main():
    if len(sys.argv) != 1:
        raise ValueError("native72a launcher accepts no overrides")
    binary, env, _paths = prepare(BASE, SHORT)
    os.execve(binary, [str(binary)], env)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, AssertionError) as error:
        print(f"native72a refused before app exec: {error}", file=sys.stderr)
        raise SystemExit(64)
