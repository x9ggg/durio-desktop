#!/usr/bin/env python3
"""仅测试 launcher：没有固定 marker、路径或构建身份时，在执行原生 app 前拒绝。"""
import hashlib, json, os, sys
from pathlib import Path
BASE = Path("/private/tmp/durio-t72-native-20261106-1")
SHORT = Path("/private/tmp/t72n1")
MARKER = "durio-p1-t72-native-20261106-1-v2"
IDENTIFIER = "app.durio.desktop.dev.native72"

def inside(root, relative):
    target = root / relative
    for part in [target, *target.parents]:
        if part == root:
            break
        if part.is_symlink():
            raise ValueError(f"symlink refused: {part}")
    if target.resolve().is_relative_to(root) is False:
        raise ValueError(f"path escaped isolated base: {target}")
    return target

def prepare(base, short):
    if base.resolve(strict=True) != base:
        raise ValueError("base must be the fixed canonical directory")
    if not short.is_symlink() or short.resolve(strict=True) != base:
        raise ValueError("short HOME alias must point to this isolated base")
    marker_path = inside(base, "native72-marker.json")
    marker = json.loads(marker_path.read_text())
    if marker.get("testMarker") != MARKER or marker.get("enabled") is not True:
        raise ValueError("required test marker absent or disabled")
    home = inside(base, "home")
    data = inside(base, f"home/Library/Application Support/{IDENTIFIER}")
    cache = inside(base, f"home/Library/Caches/{IDENTIFIER}")
    assert (short / "home").resolve() == home
    assert (short / "home/Library/Application Support" / IDENTIFIER).resolve() == data
    assert (short / "home/Library/Caches" / IDENTIFIER).resolve() == cache
    upstream = json.loads(inside(base, "upstream.json").read_text())
    port = upstream["port"]
    if not isinstance(port, int) or isinstance(port, bool) or not 1 <= port <= 65535:
        raise ValueError("invalid local fake-upstream port")
    binary = inside(base, "Durio72.app/Contents/MacOS/durio-desktop")
    supervisor = inside(base, "Durio72.app/Contents/MacOS/durio-supervisor")
    for path, name in [(binary, "appSha256"), (supervisor, "supervisorSha256")]:
        if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != marker.get(name):
            raise ValueError(f"pinned test binary mismatch: {path}")
    env = {
        "HOME": str(short / "home"), "PATH": "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
        "DURIO_MODEL_BASE_URL": f"http://127.0.0.1:{port}/v1",
        "DURIO_MODEL_ID": "fake-model", "DURIO_MODEL_SERVICE": "Synthetic crash 72",
        "DURIO_MODEL_CREDENTIAL_ENV": "DURIO_SYNTHETIC_72", "DURIO_SYNTHETIC_72": "synthetic-72-no-real-provider",
    }
    return binary, env, {"home":str(home), "data":str(data), "cache":str(cache)}

def main():
    if len(sys.argv) != 1:
        raise ValueError("launcher accepts no overrides")
    binary, env, paths = prepare(BASE, SHORT)
    # 不继承调用者 HOME、模型变量、DYLD_*、凭证或其他环境；bundle 自动重开也只执行这个入口。
    os.execve(binary, [str(binary)], env)

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, AssertionError) as failure:
        print(f"native72 launcher refused before exec: {failure}", file=sys.stderr)
        raise SystemExit(64)
