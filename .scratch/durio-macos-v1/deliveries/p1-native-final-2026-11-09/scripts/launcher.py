#!/usr/bin/env python3
"""N 的唯一受管入口：launcher.py PARAMS.json。不接受其他参数或环境覆盖。

拒绝时退出 64，且发生在 exec App 之前。通过时以固定白名单环境 execve 壳二进制（同一 PID）。
"""
import json
import os
import sys
import time

import nf_common as c


def prepare(params_path):
    params = c.load_params(params_path)
    lay = c.layout(params)
    base = lay["base"]
    c.owned_dir(base)
    if os.path.realpath(base) != str(base):
        raise ValueError("base is not canonical")
    marker_path = c.inside(base, lay["marker"])
    c.owned_file(marker_path)
    marker = json.loads(marker_path.read_text())
    if marker.get("testMarker") != c.TEST_MARKER or marker.get("enabled") is not True:
        raise ValueError("marker absent, disabled or wrong")
    if marker.get("identifier") != lay["id"] or not isinstance(marker.get("notAfter"), int) or marker["notAfter"] <= time.time():
        raise ValueError("marker identifier mismatch or expired")
    profile = marker.get("profile")
    if profile not in c.PROFILES:
        raise ValueError("unknown profile")
    prof = lay["profiles"][profile]
    expected = {k: str(prof[k]) for k in ("home", "account", "data", "config", "localData", "cache", "log")}
    if marker.get("paths") != expected:
        raise ValueError("marker paths differ from the fixed layout")
    for directory in [prof["root"], prof["home"], prof["account"], prof["account"] / "Library", prof["keychains"],
                      prof["data"], prof["config"], prof["localData"], prof["cache"], prof["log"], prof["tmp"], prof["profraw"]]:
        c.owned_dir(c.inside(base, directory))
    if any(n >= c.SOCKET_BUDGET for n in c.socket_budget(prof["data"]).values()):
        raise ValueError("socket budget exceeded")
    for path, key in ((lay["binaryN"], "appSha256"), (lay["supervisorN"], "supervisorSha256")):
        c.owned_file(c.inside(base, path))
        if c.sha(path) != marker.get(key):
            raise ValueError(f"pinned hash mismatch for {path.name}")
    env = {
        "HOME": expected["home"],
        "DURIO_NF_ACCOUNT_HOME": expected["account"],
        "DURIO_NF_NONCE": marker["nonce"],
        "TMPDIR": str(prof["tmp"]),
        "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
        # %p 让二次实例等多个进程各写一份 profile；只有插桩的 N 宿主会写。
        "LLVM_PROFILE_FILE": str(prof["profraw"] / "%p-%m.profraw"),
    }
    return lay["binaryN"], env


def main():
    if len(sys.argv) != 2:
        raise ValueError("launcher accepts exactly the params path")
    binary, env = prepare(sys.argv[1])
    os.execve(binary, [str(binary)], env)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError) as error:
        print(f"native-final refused before app exec: {error}", file=sys.stderr)
        raise SystemExit(64)
