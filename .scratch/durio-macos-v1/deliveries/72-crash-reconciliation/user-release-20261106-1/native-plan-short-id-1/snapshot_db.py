#!/usr/bin/env python3
"""Read and back up only the pinned short-ID synthetic database."""
import hashlib
import json
from pathlib import Path
import sqlite3
import sys

HERE = Path(__file__).resolve().parent
D = HERE.parent
BASE = Path("/private/tmp/durio-t72-user-release-20261106-1")
DB = BASE / "home/Library/Application Support/app.durio.t72a1106/core.db"
assert len(sys.argv) == 2 and sys.argv[1] in {"seed", "before-confirm", "after-cancel", "after-confirm", "reopen-2", "reopen-3", "final"}
label = sys.argv[1]
OUT = D / "checks/native72a-short-id-observation-1"
OUT.mkdir(exist_ok=True)
result = OUT / f"database-{label}.json"
backup = OUT / f"database-{label}.db"
assert not result.exists() and not backup.exists()
for path in [DB, *DB.parents]:
    if path == BASE:
        break
    assert not path.is_symlink(), str(path)
assert DB.is_file()
conn = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
conn.row_factory = sqlite3.Row
conn.execute("BEGIN")
tables = [r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")]
quote = lambda name: '"' + name.replace('"', '""') + '"'
counts = {name: conn.execute(f"SELECT count(*) FROM {quote(name)}").fetchone()[0] for name in tables}
facts = {name: [dict(row) for row in conn.execute(f"SELECT * FROM {quote(name)} ORDER BY rowid")] for name in ["run", "tool_call", "process_recovery", "change_batch_result"]}
destination = sqlite3.connect(backup)
conn.backup(destination)
destination.close()
conn.close()
record = {"database": str(DB), "label": label, "userVersion": sqlite3.connect(f"file:{backup}?mode=ro", uri=True).execute("PRAGMA user_version").fetchone()[0], "counts": counts, "facts": facts, "backupSha256": hashlib.sha256(backup.read_bytes()).hexdigest(), "scope": "only fresh short-ID synthetic database; no default data or credentials"}
result.write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"snapshot": str(result), "counts": {name: count for name, count in counts.items() if name in {"run", "tool_call", "model_request", "change_batch_result", "process_recovery"} or "approval" in name}}, ensure_ascii=False))
