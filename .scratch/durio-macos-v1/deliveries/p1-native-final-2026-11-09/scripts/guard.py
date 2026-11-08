#!/usr/bin/env python3
"""宿主侧 guard：绑定参数、构建前／认领前核对、限时 marker。不构建、不启动 App。

用法：
  guard.py bind PARAMS.json
  guard.py preflight PARAMS.json LABEL          # Builder 前与每次真实实例启动前各跑一次
  guard.py marker PARAMS.json enable PROFILE     # 只由 controller 在启动前调用
  guard.py marker PARAMS.json disable
"""
import hashlib
import json
import os
import secrets
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nf_common as c


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def product_tree(repo, commit):
    """去掉 .scratch/ 后的完整 ls-tree（模式、类型、对象、路径）。"""
    rows = git(repo, "-c", "core.quotepath=off", "ls-tree", "-r", "--full-tree", commit).splitlines()
    return [row for row in rows if not row.split("\t", 1)[1].startswith(".scratch/")]


def values(node):
    if isinstance(node, dict):
        for v in node.values():
            yield from values(v)
    elif isinstance(node, list):
        for v in node:
            yield from values(v)
    else:
        yield node


def bind_params(path):
    path = Path(path)
    raw = c.check_params(json.loads(path.read_text()))
    repo = Path(raw["intRepo"])
    for commit, tree in ((raw["candidateCommit"], raw["candidateTree"]), (raw["hookCommit"], raw["hookTree"])):
        if git(repo, "rev-parse", f"{commit}^{{tree}}") != tree:
            raise ValueError(f"tree mismatch for {commit}")
    hook_rows, candidate_rows = product_tree(repo, raw["hookCommit"]), product_tree(repo, raw["candidateCommit"])
    if hook_rows != candidate_rows:
        raise ValueError("hook commit and candidate differ outside .scratch/ (bytes or mode)")
    binding = Path(raw["hookBinding"])
    if binding.is_symlink() or c.sha(binding) != raw["hookBindingSha256"]:
        raise ValueError("hook binding file hash mismatch")
    recorded = set(values(json.loads(binding.read_text())))
    for need in (raw["hookCommit"], raw["supervisor"]["sha256"], raw["desktopTestBinary"]["sha256"]):
        if need not in recorded:
            raise ValueError(f"hook binding does not record {need}")
    for key in ("supervisor", "desktopTestBinary"):
        artifact = Path(raw[key]["path"])
        c.owned_file(artifact)
        if not os.access(artifact, os.X_OK) or c.sha(artifact) != raw[key]["sha256"]:
            raise ValueError(f"{key} is not the executable recorded by the ordinary hook")
    base = Path(raw["base"])
    base.mkdir(mode=0o700)  # 必须尚不存在：base 整体归本轮所有。
    c.bind(base / "params.lock.json", {
        "paramsPath": str(path), "paramsSha256": c.sha(path), "params": raw,
        "productTreeRows": len(candidate_rows),
        "productTreeSha256": hashlib.sha256("\n".join(candidate_rows).encode()).hexdigest(),
        "boundAt": time.time_ns(),
    })
    print(json.dumps({"bound": str(base / "params.lock.json")}))


def preflight(params_path, label):
    params = c.load_params(params_path)
    lay = c.layout(params)
    repo = Path(params["intRepo"])
    base = lay["base"]
    c.owned_dir(base)
    if os.path.realpath(base) != str(base) or base.lstat().st_mode & 0o077:
        raise ValueError("base must be canonical and 0700")
    head = git(repo, "rev-parse", "HEAD")
    dirty = git(repo, "status", "--porcelain")
    free = shutil.disk_usage("/").free
    budgets = {name: c.socket_budget(p["data"]) for name, p in lay["profiles"].items()}
    forbidden = [str(p) for p in [base, *[v for prof in lay["profiles"].values() for v in prof.values()]]
                 if any(c.lexically_inside(p, root) for root in c.forbidden_roots())]
    ps = subprocess.check_output(["/bin/ps", "-axo", "pid=,comm="], text=True).splitlines()
    ours = [row.strip() for row in ps if str(base) in row]
    marker = json.loads(lay["marker"].read_text()) if lay["marker"].exists() else None
    result = {
        "label": label, "at": time.time_ns(), "head": head, "dirty": dirty, "freeBytes": free,
        "socketUtf8Bytes": budgets, "forbiddenHits": forbidden, "processesUnderBase": ours,
        "markerEnabled": bool(marker and marker.get("enabled")),
    }
    evidence = Path(params["evidenceRoot"]) / "guard"
    evidence.mkdir(parents=True, exist_ok=True)
    c.bind(evidence / f"{label}.json", result)
    problems = []
    if head != params["candidateCommit"] or dirty:
        problems.append("INT HEAD is not the clean bound candidate")
    if free < 4 * 2**30:
        problems.append("less than 4 GiB free")
    if any(n >= c.SOCKET_BUDGET for b in budgets.values() for n in b.values()):
        problems.append("socket path budget exceeded")
    if forbidden or ours or result["markerEnabled"]:
        problems.append("forbidden path, leftover process under base, or marker still enabled")
    if problems:
        raise SystemExit("preflight refused: " + "; ".join(problems))
    print(json.dumps({"preflight": label, "ok": True}))


def write_marker(lay, value):
    pending = c.inside(lay["base"], lay["base"] / "marker.pending")
    c.bind(pending, value)
    pending.chmod(0o600)
    pending.replace(c.inside(lay["base"], lay["marker"]))


def marker(params_path, action, profile=None):
    params = c.load_params(params_path)
    lay = c.layout(params)
    built = json.loads((lay["base"] / "built-binding.json").read_text())
    common = {"testMarker": c.TEST_MARKER, "identifier": lay["id"],
              "appSha256": built["n"]["appSha256"], "supervisorSha256": built["n"]["supervisorSha256"]}
    if action == "disable":
        write_marker(lay, common | {"enabled": False})
        return
    if action != "enable" or profile not in c.PROFILES:
        raise ValueError("marker enable PROFILE | marker disable")
    prof = lay["profiles"][profile]
    paths = {k: str(prof[k]) for k in ("home", "account", "data", "config", "localData", "cache", "log")}
    write_marker(lay, common | {
        "enabled": True, "profile": profile, "paths": paths,
        "notAfter": int(time.time()) + params["markerTtlSeconds"], "nonce": secrets.token_hex(16),
    })


def main(argv):
    if len(argv) == 2 and argv[0] == "bind":
        bind_params(argv[1])
    elif len(argv) == 3 and argv[0] == "preflight":
        preflight(argv[1], argv[2])
    elif len(argv) in (3, 4) and argv[0] == "marker":
        marker(argv[1], *argv[2:])
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
