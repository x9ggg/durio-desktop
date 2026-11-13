"""Select every changed Rust/TypeScript function from crapper's own analysis."""
from dataclasses import asdict
from pathlib import Path
import json
import re
import subprocess
import sys

from crapper.analyze import analyze_files
from crapper.coverage import load_bundle
from crapper.discover import language_of
from crapper.languages import functions_in_file

root = next(parent for parent in Path(__file__).resolve().parents if (parent / "Cargo.toml").is_file())
diff = subprocess.check_output(["git", "diff", "101da0f85", "--unified=0"], cwd=root, text=True)
ranges = {}
path = None
for line in diff.splitlines():
    if line.startswith("+++ b/"):
        path = line[6:]
    elif path and line.startswith("@@"):
        match = re.search(r"\+(\d+)(?:,(\d+))?", line)
        start = int(match[1])
        count = int(match[2] or 1)
        ranges.setdefault(path, []).append((start, start + max(count, 1) - 1))
for path in subprocess.check_output(
    ["git", "ls-files", "--others", "--exclude-standard"], cwd=root, text=True
).splitlines():
    if (root / path).is_file():
        ranges[path] = [(1, len((root / path).read_bytes().splitlines()))]
ranges = {
    name: spans for name, spans in ranges.items()
    if name.startswith(("apps/", "packages/", "crates/")) and Path(name).suffix in (".rs", ".ts", ".tsx")
}
bundle = load_bundle(root)
entries = {
    (entry.path, entry.namespace, entry.name): entry
    for entry in analyze_files([root / path for path in ranges], root, bundle)
}
selected = []
non_function_changes = []
for path, spans in ranges.items():
    functions = functions_in_file(language_of(root / path), (root / path).read_text(), path, str(root))
    changed = [
        function for function in functions
        if any(start <= function.end_line and end >= function.start_line for start, end in spans)
    ]
    if not changed:
        non_function_changes.append(path)
    for function in changed:
        row = asdict(entries[(path, function.namespace, function.name)])
        row.update(start_line=function.start_line, end_line=function.end_line)
        selected.append(row)
report = {
    "base": "101da0f85",
    "functions": selected,
    "files_without_changed_functions": non_function_changes,
    "all_below_10": all(row["crap"] is not None and row["crap"] < 10 for row in selected),
}
Path(sys.argv[1]).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
for row in sorted(selected, key=lambda row: row["crap"] or 0, reverse=True):
    print(f'{row["crap"]:6.2f} CC={row["complexity"]} cov={row["coverage"]:5.1f}% {row["namespace"]}::{row["name"]}')
raise SystemExit(0 if report["all_below_10"] else 1)
