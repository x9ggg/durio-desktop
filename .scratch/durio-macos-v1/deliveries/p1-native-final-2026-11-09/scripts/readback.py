#!/usr/bin/env python3
"""只读回读：N 私有数据区、Workspace、导出文件、哨兵与私有 HOME 残留。不读取默认 App 数据区或任何凭证。

用法：readback.py PARAMS.json state|export|residue PROFILE OUT.json
SQLite 一律以 mode=ro 打开，只查本轮 profile 的 core.db。
"""
import fcntl
import hashlib
import json
import sqlite3
import sys
import time
from pathlib import Path

import nf_common as c
from holder import SENTINELS

SEED_BASELINE = b"line 1\nline 2\nline 3\n"
SEED_RESULT = b"line 1\nline 2 changed by the batch\nline 3\nline 4 added\n"
COUNTS = {
    "activeRuns": "SELECT count(*) FROM run WHERE status IN ('accepted', 'running')",
    "runs": "SELECT count(*) FROM run",
    "modelSettings": "SELECT count(*) FROM model_settings",
    "modelRequests": "SELECT count(*) FROM model_request",
    "attempts": "SELECT count(*) FROM attempt",
    "toolCalls": "SELECT count(*) FROM tool_call",
    "commandReceipts": "SELECT count(*) FROM command_receipt",
    "backgroundJobs": "SELECT count(*) FROM background_job",
    "terminals": "SELECT count(*) FROM terminal_instance",
}
ROWS = ("buffer_draft", "buffer_decision", "checkpoint_restore", "restore_item", "quit_completion")


def listing(root):
    root = Path(root)
    return {str(p.relative_to(root)): {"size": p.lstat().st_size, "mode": oct(p.lstat().st_mode), "symlink": p.is_symlink()}
            for p in sorted(root.rglob("*"))} if root.exists() else None


def database(db):
    if not db.is_file():
        return {"present": False}
    result = {"present": True, "counts": {}, "rows": {}}
    with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, timeout=2) as conn:
        tables = {r[0] for r in conn.execute("SELECT name FROM sqlite_schema WHERE type='table'")}
        result["userVersion"] = conn.execute("PRAGMA user_version").fetchone()[0]
        for key, query in COUNTS.items():
            table = query.split(" FROM ")[1].split()[0]
            result["counts"][key] = conn.execute(query).fetchone()[0] if table in tables else "absent"
        for table in ROWS:
            if table not in tables:
                result["rows"][table] = "absent"
                continue
            cursor = conn.execute(f"SELECT * FROM {table}")  # 表名来自固定常量
            names = [d[0] for d in cursor.description]
            result["rows"][table] = [{n: (v.hex() if isinstance(v, bytes) else v) for n, v in zip(names, row)}
                                     for row in cursor.fetchall()]
    return result


def lock_state(path):
    if not path.exists():
        return "absent"
    with path.open("rb") as f:
        try:
            fcntl.flock(f, fcntl.LOCK_SH | fcntl.LOCK_NB)
        except BlockingIOError:
            return "held"
        fcntl.flock(f, fcntl.LOCK_UN)
    return "free"


def state(lay, profile):
    prof = lay["profiles"][profile]
    data = c.inside(lay["base"], prof["data"])
    snapshot = {"at": time.time_ns(), "profile": profile, "dataListing": listing(data),
                "marker": json.loads(lay["marker"].read_text()) if lay["marker"].exists() else None,
                "webview": json.loads(prof["webview"].read_text()) if prof["webview"].exists() else None}
    if profile == "normal":
        ws = c.inside(lay["base"], lay["workspace"])
        files = {p.name: p.read_bytes() for p in sorted(ws.iterdir()) if p.is_file()}
        snapshot["workspace"] = {name: {"sha256": hashlib.sha256(b).hexdigest(), "text": b.decode(errors="replace")}
                                 for name, b in files.items()}
        edit = files.get("edit.txt")
        snapshot["editTxt"] = {"isSeedBaseline": edit == SEED_BASELINE, "isSeedBatchResult": edit == SEED_RESULT}
        snapshot["db"] = database(data / "core.db")
        marker = data / "exit.marker"
        snapshot["exitMarker"] = marker.read_text() if marker.exists() else None
    else:
        snapshot["sentinels"] = {k: {"sha256": c.sha(data / k) if (data / k).exists() else None,
                                     "unchanged": (data / k).exists() and (data / k).read_bytes() == v}
                                 for k, v in SENTINELS.items()}
        snapshot["lock"] = lock_state(data / "durio.lock")
        receipts = lay["holder"] / "receipts.jsonl"
        snapshot["holderReceipts"] = receipts.read_text().splitlines() if receipts.exists() else []
    return snapshot


def export(lay, profile):
    prof = lay["profiles"][profile]
    out = c.inside(lay["base"], prof["out"])
    files = sorted(p for p in out.iterdir() if p.is_file())
    report = {"at": time.time_ns(), "profile": profile, "files": []}
    for path in files:
        if c.lexically_inside(path, prof["data"]):
            raise ValueError("export landed inside the data area")
        lines = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
        flags = [v for line in lines for k, v in _walk(line) if k == "logsAvailable"]
        report["files"].append({"path": str(path), "sha256": c.sha(path), "lines": len(lines),
                                "topLevelKeys": [sorted(line) if isinstance(line, dict) else type(line).__name__ for line in lines],
                                "logsAvailable": flags})
    return report


def _walk(node):
    if isinstance(node, dict):
        for k, v in node.items():
            yield k, v
            yield from _walk(v)
    elif isinstance(node, list):
        for v in node:
            yield from _walk(v)


def residue(lay, profile):
    prof = lay["profiles"][profile]
    return {key: listing(prof[key]) for key in ("home", "account", "config", "localData", "cache", "log", "tmp")}


def main(argv):
    if len(argv) != 4 or argv[1] not in ("state", "export", "residue") or argv[2] not in c.PROFILES:
        raise SystemExit(__doc__)
    params = c.load_params(argv[0])
    lay = c.layout(params)
    result = {"state": state, "export": export, "residue": residue}[argv[1]](lay, argv[2])
    c.bind(argv[3], result)
    print(json.dumps(result, ensure_ascii=False)[:4000])


if __name__ == "__main__":
    main(sys.argv[1:])
