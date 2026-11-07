"""Score this exact coverage with the installed Crapper; isolate changed function bodies."""
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from crapper.analyze import analyze_files
from crapper.coverage import CoverageBundle, parse_lcov
from crapper.languages import functions_in_file
from crapper.report import format_report


def forms(raw, relative, root):
    out = {}
    for function in functions_in_file("rust", raw.decode(), relative, str(root)):
        if function.start_byte >= 0:
            body = raw[function.start_byte:function.end_byte]
        else:
            body = b"".join(raw.splitlines(keepends=True)[function.start_line-1:function.end_line])
        key = (function.namespace, function.name)
        out.setdefault(key, []).append(hashlib.sha256(body).hexdigest())
    return out


def main(args):
    base = "HEAD"
    if args and args[0].startswith("--base="):
        base = args.pop(0).split("=", 1)[1]
    output, report, *paths = args
    root = Path.cwd()
    folder = Path(output)
    folder.mkdir()
    bundle = CoverageBundle(lcov=parse_lcov(Path(report).read_text()))
    entries = analyze_files([root / path for path in paths], root, bundle)
    (folder / "crapper.txt").write_text(format_report(entries))
    before, now = {}, {}
    for path in paths:
        old = subprocess.run(["git", "show", f"{base}:{path}"], capture_output=True, check=False)
        assert old.returncode in (0, 128)
        before[path] = forms(old.stdout, path, root)
        now[path] = forms((root / path).read_bytes(), path, root)
    changed = []
    for entry in entries:
        key = (entry.namespace, entry.name)
        if before[entry.path].get(key) != now[entry.path].get(key):
            changed.append(asdict(entry) | {"sourceBodiesSha256": now[entry.path][key]})
    assert changed
    (folder / "changed.json").write_text(json.dumps(changed, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps({"changedFunctions": len(changed), "maxCRAP": max(e["crap"] for e in changed),
                      "atOrAboveTen": [e["name"] for e in changed if e["crap"] >= 10]}))
    return 2 if any(e["crap"] >= 10 for e in changed) else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
