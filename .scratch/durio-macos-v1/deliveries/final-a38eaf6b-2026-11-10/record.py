#!/usr/bin/env python3
"""只读记录一个已签名 durio.app：逐对象 cdhash／DR／entitlements、verify 结果、与签名前绑定的哈希对应。

用法：record.py SIGNED_APP A_BINDING_JSON OUT_JSON
不启动 App，只调用 codesign -d／--verify。
"""
import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

SIGNED = [
    "Contents/Frameworks/durio/pi-tui/darwin-platform.node",
    "Contents/MacOS/durio-supervisor",
    "Contents/Helpers/node",
    "Contents/MacOS/durio-desktop",
]
PRESERVED = [
    "Contents/Helpers/codex/vendor/aarch64-apple-darwin/bin/codex",
    "Contents/Helpers/codex/vendor/aarch64-apple-darwin/bin/codex-code-mode-host",
    "Contents/Helpers/codex/vendor/aarch64-apple-darwin/codex-path/rg",
]


def run(*argv):
    p = subprocess.run(argv, capture_output=True, text=True)
    return {"exit": p.returncode, "out": p.stdout, "err": p.stderr}


def info(path):
    r = run("codesign", "-dvvv", "-r-", path)
    d = (r["err"] + r["out"]).splitlines()
    pick = lambda k: next((l.split("=", 1)[1] for l in d if l.startswith(k + "=")), None)
    return {
        "identifier": pick("Identifier"), "cdhash": pick("CDHash"), "teamIdentifier": pick("TeamIdentifier"),
        "authority": [l.split("=", 1)[1] for l in d if l.startswith("Authority=")],
        "codeDirectory": next((l for l in d if l.startswith("CodeDirectory")), None),
        "designatedRequirement": next((l.split("=> ", 1)[1] for l in d if l.startswith("designated =>")), None),
        "entitlements": run("codesign", "-d", "--entitlements", ":-", path)["out"],
        "verifyStrict": run("codesign", "--verify", "--strict", "-v", path),
    }


def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def main(app, binding, out):
    app = Path(app)
    before = json.loads(Path(binding).read_text())["files"]
    after = {str(p.relative_to(app)): sha(p) for p in sorted(app.rglob("*")) if p.is_file() and not p.is_symlink()}
    links = {str(p.relative_to(app)): os.readlink(p) for p in sorted(app.rglob("*")) if p.is_symlink()}
    changed = sorted(k for k in before if after.get(k) != before[k])
    added = sorted(set(after) - set(before))
    record = {
        "app": str(app),
        "objects": {rel: info(app / rel) for rel in SIGNED} | {".app": info(app)},
        "preservedCodex": {rel: info(app / rel) for rel in PRESERVED},
        "verifyDeepStrict": run("codesign", "--verify", "--deep", "--strict", "-v", str(app)),
        "hashMap": {
            "unchanged": sum(1 for k in before if after.get(k) == before[k]),
            "changed": {k: {"before": before[k], "after": after.get(k)} for k in changed},
            "added": {k: after[k] for k in added},
            "removed": sorted(set(before) - set(after)),
            "symlinks": links,
        },
    }
    record["hashMap"]["explained"] = (
        set(changed) == set(SIGNED) and added == ["Contents/_CodeSignature/CodeResources"] and not record["hashMap"]["removed"])
    Path(out).write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n")
    print(json.dumps({"explained": record["hashMap"]["explained"], "unchanged": record["hashMap"]["unchanged"],
                      "changed": changed, "added": added, "deepStrictExit": record["verifyDeepStrict"]["exit"]}))


if __name__ == "__main__":
    main(*sys.argv[1:])
