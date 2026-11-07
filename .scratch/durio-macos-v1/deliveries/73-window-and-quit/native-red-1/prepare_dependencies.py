#!/usr/bin/env python3
"""APFS-clone build inputs and preserve existing target bytes; never build or launch."""
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
SNAPSHOT = ROOT / "target/native73-source-red-1"
PRESERVED = ROOT / "target/native73-preserved-before-red-1"
OUT = HERE / "dependencies-binding.json"
assert not OUT.exists() and not PRESERVED.exists()
binding = json.loads((HERE / "source-binding.json").read_text())
for name, digest in binding["productInputSha256"].items():
    path = SNAPSHOT / name
    expected = binding["changedOverlaySha256"].get(name, digest)
    assert hashlib.sha256(path.read_bytes()).hexdigest() == expected, name
assert hashlib.sha256((SNAPSHOT / "apps/desktop/src-tauri/src/native73_guard.rs").read_bytes()).hexdigest() == binding["guardSha256"]
PRESERVED.mkdir()
subprocess.run(["/bin/cp", "-cR", str(ROOT / "target/debug"), str(PRESERVED / "debug")], check=True)
old = {}
for path in (PRESERVED / "debug").glob("durio-*"):
    if path.is_file() and not path.is_symlink() and path.suffix != ".d":
        old[str(path.relative_to(ROOT))] = hashlib.sha256(path.read_bytes()).hexdigest()
roots = []
for relative in ["node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules", "apps/desktop/sidecars"]:
    source, target = ROOT / relative, SNAPSHOT / relative
    assert source.is_dir() and not source.is_symlink() and not target.exists(), relative
    target.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/cp", "-cR", str(source), str(target)], check=True)
    roots.append(target)
rewritten = []
files, links = {}, {}
for folder in roots:
    for parent, dirs, names in os.walk(folder, followlinks=False):
        for name in dirs + names:
            path = Path(parent) / name
            relative = str(path.relative_to(SNAPSHOT))
            if path.is_symlink():
                resolved = path.resolve()
                if resolved.is_relative_to(ROOT) and not resolved.is_relative_to(SNAPSHOT):
                    replacement = SNAPSHOT / resolved.relative_to(ROOT)
                    assert replacement.exists(), (path, replacement)
                    path.unlink()
                    path.symlink_to(os.path.relpath(replacement, path.parent))
                    rewritten.append(relative)
                assert path.resolve().is_relative_to(SNAPSHOT), (path, path.resolve())
                links[relative] = os.readlink(path)
            elif path.is_file():
                files[relative] = hashlib.sha256(path.read_bytes()).hexdigest()
metadata = {"snapshot": str(SNAPSHOT), "preservedTarget": str(PRESERVED),
            "preservedExecutableSha256": old, "dependencyFileSha256": files,
            "dependencyLinks": links, "workspaceLinksReboundIntoSnapshot": rewritten,
            "scope": "frozen source/dependencies/sidecars only; no build/dist/bundle/app data or launch"}
OUT.write_text(json.dumps(metadata, indent=2) + "\n")
print(json.dumps({"dependencies": len(files), "links": len(links), "preservedExecutables": len(old), "binding": str(OUT)}))
