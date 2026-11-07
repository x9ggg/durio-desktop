"""Bind only Q2's private Node and actual Pi SDK files, without launching any App."""
import hashlib
import json
from pathlib import Path
import subprocess

from prepare import HERE, ROOT, SNAP, NODE_SHA, bind, sha


def tree(path):
    digest, items = hashlib.sha256(), 0
    for file in sorted(path.rglob("*")):
        if file.is_file():
            assert file.resolve().is_relative_to(path), file
            digest.update(str(file.relative_to(path)).encode() + b"\0" + sha(file).encode() + b"\n")
            items += 1
    return {"fileCount": items, "treeSha256": digest.hexdigest()}


packages = {}
for name in ("pi-ai", "pi-coding-agent"):
    relative = f"packages/gateway/node_modules/@earendil-works/{name}"
    installed = (ROOT / relative).resolve(strict=True)
    clone = (SNAP / relative).resolve(strict=True)
    assert installed.is_relative_to(ROOT) and clone.is_relative_to(SNAP)
    assert json.loads((clone / "package.json").read_text())["version"] == "1.4.0"
    metadata = tree(clone)
    assert metadata == tree(installed)
    packages[name] = {"location": str(clone), "version": "1.4.0", **metadata}

node = SNAP / "apps/desktop/sidecars/node/bin/node"
assert sha(node) == NODE_SHA
version = subprocess.check_output([node, "--version"], env={"PATH":"/usr/bin:/bin"}, text=True).strip()
assert version == "v26.13.0"
bind(HERE / "runtime-binding.json", {
    "node": {"file": str(node), "version": version, "sha256": NODE_SHA},
    "packages": packages, "pnpmLockSha256": sha(SNAP / "pnpm-lock.yaml"),
    "sourceBindingSha256": sha(HERE / "source-binding.json"),
})
