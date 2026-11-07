#!/usr/bin/env python3
"""native73 唯一受管入口；无参数覆盖，拒绝在固定新根之外 exec。"""
import hashlib
import json
import os
import stat
from pathlib import Path
import sys

BASE = Path("/private/tmp/d73q3")
ID = "app.durio.t73q3"
MARKER = "durio-73-native-261107-q3"

def inside(base, relative):
    path = base / relative
    for parent in path.parents:
        if parent == base:
            break
        if parent.is_symlink():
            raise ValueError("native73 symlink ancestor refused")
    if path.is_symlink() or not path.resolve().is_relative_to(base):
        raise ValueError("native73 path escaped its fixed base")
    return path

def owned_dir(path):
    info = path.lstat()
    if not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid():
        raise ValueError("native73 directory must be owned and not a symlink")

def prepare(base=BASE):
    owned_dir(base)
    if base.resolve(strict=True) != base:
        raise ValueError("native73 base is not canonical")
    marker_path = inside(base, "native73-marker.json")
    if marker_path.lstat().st_uid != os.getuid() or not marker_path.is_file():
        raise ValueError("native73 marker must be owned")
    marker = json.loads(marker_path.read_text())
    data = inside(base, f"home/Library/Application Support/{ID}")
    cache = inside(base, f"home/Library/Caches/{ID}")
    account = inside(base, "account-home")
    if marker.get("enabled") is not True or marker.get("testMarker") != MARKER:
        raise ValueError("native73 marker absent, disabled, or wrong")
    if (marker.get("appData"), marker.get("appCache"), marker.get("accountHome")) != (str(data), str(cache), str(account)):
        raise ValueError("native73 marker data/cache/account binding mismatch")
    for path in [data, cache, account, account / "Library", account / "Library/Keychains"]:
        owned_dir(path)
    for name in ["supervisor.sock", "gateway.sock"]:
        if len(os.fsencode(data / "run" / name)) >= 104:
            raise ValueError("native73 socket UTF-8 budget exceeded")
    binary = inside(base, "Durio73Coverage.app/Contents/MacOS/durio-desktop-native73-cov")
    supervisor = inside(base, "Durio73Coverage.app/Contents/MacOS/durio-supervisor")
    for path, key in [(binary, "appSha256"), (supervisor, "supervisorSha256")]:
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != marker.get(key):
            raise ValueError("native73 pinned binary hash mismatch")
    return binary, {"HOME": str(base / "home"), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LLVM_PROFILE_FILE": str(base / "native-%p.profraw")}

def main():
    if len(sys.argv) != 1:
        raise ValueError("native73 launcher accepts no overrides")
    binary, env = prepare()
    os.execve(binary, [str(binary)], env)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as error:
        print(f"native73 refused before app exec: {error}", file=sys.stderr)
        raise SystemExit(64)
