#!/usr/bin/env python3
"""Build the reviewed guarded app without signing or launching it."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
OVERLAY = ROOT / "target/native72a-source-short-id-1"
OUT = ROOT / sys.argv[1]
assert OUT.parent == D / "checks" and not OUT.exists()
OUT.mkdir()
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
binding = json.loads((D / "native-plan-short-id-1/source-binding.json").read_text())
receipt = json.loads((D / "checks/rust-coverage-receipt-integrated-1/receipt.json").read_text())
def verify():
    for name, digest in receipt["inputs"].items():
        assert sha(ROOT / name) == digest, name
    for name, digest in binding["overlayHashes"].items():
        assert sha(OVERLAY / name) == digest, name
    assert sha(OVERLAY / "apps/desktop/src-tauri/src/native72a_guard.rs") == binding["guardSha256"]
verify()
frontend = {str(p.relative_to(ROOT)): sha(p) for root in [ROOT / "apps/desktop/src", ROOT / "packages"] for p in root.rglob("*") if p.is_file() and "node_modules" not in p.parts and "dist" not in p.parts}
(OUT / "frontend-inputs.json").write_text(json.dumps(frontend, indent=2) + "\n")
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="4")
env.pop("RUSTC_WORKSPACE_WRAPPER", None)
for key in list(env):
    if key.startswith("APPLE_") or key.startswith("DURIO_MODEL_"):
        del env[key]
dist = OVERLAY / "apps/desktop/dist"
if not dist.exists():
    assert not dist.is_symlink()
    dist.symlink_to(ROOT / "apps/desktop/dist", target_is_directory=True)
assert dist.is_symlink() and dist.resolve() == ROOT / "apps/desktop/dist"
assets = {str(p.relative_to(ROOT)): sha(p) for p in (ROOT / "apps/desktop/dist").rglob("*") if p.is_file()}
assert assets
(OUT / "asset-inputs.json").write_text(json.dumps(assets, indent=2) + "\n")
commands = [
    (["pnpm", "--filter", "@durio/desktop", "build"], ROOT),
    ([str(ROOT / "apps/desktop/node_modules/.bin/tauri"), "build", "--debug", "--bundles", "app", "--no-sign", "--config", '{"build":{"beforeBuildCommand":""}}'], OVERLAY / "apps/desktop"),
]
if len(sys.argv) > 2 and sys.argv[2] == "--assets-ready":
    prior = D / "checks/native-build-ee478-1"
    assert json.loads((prior / "runs.json").read_text())[0]["returncode"] == 0
    for name, digest in json.loads((prior / "frontend-inputs.json").read_text()).items():
        assert sha(ROOT / name) == digest, name
    commands = commands[1:]
runs = []
for number, (argv, cwd) in enumerate(commands, 1):
    with (OUT / f"build-{number}.stdout.txt").open("wb") as out, (OUT / f"build-{number}.stderr.txt").open("wb") as err:
        result = subprocess.run(argv, cwd=cwd, env=env, stdout=out, stderr=err)
    runs.append({"argv": argv, "cwd": str(cwd), "returncode": result.returncode})
    (OUT / "runs.json").write_text(json.dumps(runs, indent=2) + "\n")
    if result.returncode:
        sys.stdout.buffer.write((OUT / f"build-{number}.stdout.txt").read_bytes())
        sys.stderr.buffer.write((OUT / f"build-{number}.stderr.txt").read_bytes())
        sys.exit(result.returncode)
verify()
for name, digest in frontend.items():
    assert sha(ROOT / name) == digest, name
for name, digest in assets.items():
    assert sha(ROOT / name) == digest, name
bundle = ROOT / "target/debug/bundle/macos/Durio72A.app"
assert bundle.is_dir()
artifacts = {str(p.relative_to(ROOT)): {"sha256": sha(p), "bytes": p.stat().st_size} for p in bundle.rglob("*") if p.is_file()}
(OUT / "metadata.json").write_text(json.dumps({"bundle": str(bundle), "runs": runs, "artifacts": artifacts, "guardSha256": binding["guardSha256"], "sourceInputsExact": len(receipt["inputs"]), "frontendInputsExact": len(frontend), "scope": "local no-sign build only; no seed, app launch, default app data, model or credentials"}, indent=2) + "\n")
print(json.dumps({"bundle": str(bundle), "artifacts": len(artifacts), "launched": False}))
