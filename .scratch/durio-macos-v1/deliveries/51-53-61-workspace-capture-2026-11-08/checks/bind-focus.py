"""Bind a focused receipt to the actual product-linked desktop and supervisor."""
import hashlib
import json
from pathlib import Path
import re
import sys


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def bind(path, row, rows, sources):
    path = str(path)
    assert digest(path) == row["binaries"][path], path
    assert all(sources[source] == sha for source, sha in row["sources"].items())
    links = {}
    for field, kind in (("externPlatform", "durio_platform"), ("externProtocol", "durio_protocol")):
        link = row[field]
        linked = next(candidate for candidate in reversed(rows) if candidate["crate"] == kind
                      and candidate.get("libraryArtifacts", {}).get(link["path"]) == link["sha256"])
        assert digest(link["path"]) == link["sha256"], link
        assert all(sources[source] == sha for source, sha in linked["sources"].items())
        links[kind] = link | {"source": linked["source"]}
    return {"path": path, "sha256": digest(path), "source": row["source"], **links}


out = Path(sys.argv[1])
phase = sys.argv[2]
compiler_files = [out / name for name in sys.argv[3:]]
rows = [json.loads(line) for file in compiler_files for line in file.read_text().splitlines()]
receipt_file = out / phase / "receipt.json"
receipt = json.loads(receipt_file.read_text())
expected = ("TEST_FAILED", "failed") if phase.endswith("red") else ("PASS", "passed")
assert (receipt["verdict"], next(iter(receipt["tests"].values()))) == expected
assert set(receipt["tests"]) == set(receipt["plan"]["expectedTests"])
assert receipt["inputs"] == receipt["inputsAfter"]
root = Path(receipt["root"])
node = root / "apps/desktop/sidecars/node/bin/node"
assert digest(node) == "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
if phase == "02-red":
    assert "left: (Some([]), [])" in (receipt_file.parent / "stdout.txt").read_text()

stderr = (receipt_file.parent / "stderr.txt").read_text()
binary = Path(re.findall(r"Running unittests .*?\((/[^\n]*?/deps/durio_desktop-[a-f0-9]+)\)", stderr)[-1])
desktop = next(row for row in reversed(rows) if row["crate"] == "durio_desktop"
               and str(binary) in row.get("binaries", {}))
assert Path(desktop["source"]) == root / "apps/desktop/src-tauri/src/main.rs"
supervisor = binary.parent.parent / "durio-supervisor"
supervisor_row = next(row for row in reversed(rows) if row["crate"] == "durio_supervisor"
                      and row["source"].endswith("/main.rs") and digest(supervisor) in row.get("binaries", {}).values())
assert Path(supervisor_row["source"]) == root / "crates/supervisor/src/main.rs"
linked_binary = next(path for path, sha in supervisor_row["binaries"].items() if sha == digest(supervisor))

print(json.dumps({
    "git": receipt["git"],
    "verdict": receipt["verdict"],
    "receiptSha256": digest(receipt_file),
    "rustcAudit": {file.name: digest(file) for file in compiler_files},
    "node": {"path": str(node), "sha256": digest(node)},
    "desktop": bind(binary, desktop, rows, receipt["inputs"]),
    "supervisor": bind(linked_binary, supervisor_row, rows, receipt["inputs"])
                  | {"actual": str(supervisor), "actualSha256": digest(supervisor)},
}, indent=2))
