#!/usr/bin/env python3
"""Run one bounded native73 compile/check mode after verifying frozen inputs. Never launch an App."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
SNAPSHOT = ROOT / "target/native73-source-red-1"
GUARDS = [
    "native73_guard::tests::actual_paths_and_account_must_match_before_external_filesystem_access",
    "native73_guard::tests::missing_disabled_and_wrong_markers_refuse_before_host",
    "native73_guard::tests::owned_directories_cannot_be_redirected_through_symlinks",
    "native73_guard::tests::both_actual_socket_names_fit_and_overlong_utf8_is_refused",
]

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def verify():
    source = json.loads((HERE / "source-binding.json").read_text())
    for name, original in source["productInputSha256"].items():
        expected = source["changedOverlaySha256"].get(name, original)
        assert sha(SNAPSHOT / name) == expected, name
    assert sha(SNAPSHOT / "apps/desktop/src-tauri/src/native73_guard.rs") == source["guardSha256"]
    dependencies = json.loads((HERE / "dependencies-binding-v2.json").read_text())
    for name, expected in dependencies["dependencyFileSha256"].items():
        assert sha(SNAPSHOT / name) == expected, name
    for name, expected in dependencies["dependencyLinks"].items():
        assert os.readlink(SNAPSHOT / name) == expected, name
        assert (SNAPSHOT / name).resolve().is_relative_to(SNAPSHOT), name

def assets():
    folder = SNAPSHOT / "apps/desktop/dist"
    result = {str(p.relative_to(SNAPSHOT)): sha(p) for p in folder.rglob("*") if p.is_file()}
    assert result, "frontend assets must actually exist"
    return result

def main():
    mode = sys.argv[1]
    verify()
    if mode == "verify-assets":
        first = HERE.parent / "checks/native-frontend-1"
        assert "✓ built in" in (first / "stdout.txt").read_text()
        assert "node_modules/.pnpm-workspace-state-v1.json" in (first / "stderr.txt").read_text()
        before = assets()
        verify()
        assert assets() == before
        (HERE / "asset-binding.json").write_text(json.dumps(before, indent=2) + "\n")
        (HERE / "asset-verification.json").write_text(json.dumps({
            "firstCommand": str(first), "firstCommandVerdict": "COMMAND_FAILED",
            "reused": "Vite outputs verified independently; first command failure is retained",
            "firstReceiptSha256": sha(first / "receipt.json"),
            "immutableDependencyFiles": len(json.loads((HERE / "dependencies-binding-v2.json").read_text())["dependencyFileSha256"]),
            "assetFiles": len(before),
        }, indent=2) + "\n")
        print(json.dumps({"verifiedAssets": len(before), "firstCommandStillFailed": True}))
        return
    env = dict(os.environ)
    for key in list(env):
        if key.startswith("APPLE_") or key.startswith("DURIO_MODEL_"):
            del env[key]
    for key in ["RUSTC_WORKSPACE_WRAPPER", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"]:
        env.pop(key, None)
    env.update(CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_INCREMENTAL="0",
               CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="1", CARGO_NET_OFFLINE="true")
    env["PATH"] = str(SNAPSHOT / "apps/desktop/sidecars/node/bin") + ":" + env.get("PATH", "/usr/bin:/bin")
    cwd = SNAPSHOT
    if mode == "list-guards":
        argv = ["cargo", "test", "--offline", "-p", "durio-desktop-native73", "--bin", "durio-desktop-native73",
                "native73_guard::tests::", "--", "--list"]
    elif mode == "guard":
        name = sys.argv[2]
        assert name in GUARDS
        argv = ["cargo", "test", "--offline", "-p", "durio-desktop-native73", "--bin", "durio-desktop-native73",
                name, "--", "--exact", "--color", "never"]
    elif mode == "frontend":
        argv = ["pnpm", "--filter", "@durio/desktop", "build"]
    elif mode == "bundle":
        assert assets() == json.loads((HERE / "asset-binding.json").read_text())
        argv = [str(SNAPSHOT / "apps/desktop/node_modules/.bin/tauri"), "build", "--debug", "--bundles", "app",
                "--no-sign", "--config", '{"build":{"beforeBuildCommand":""}}']
        cwd = SNAPSHOT / "apps/desktop"
    elif mode == "supervisor":
        argv = ["cargo", "build", "--offline", "-p", "durio-supervisor"]
    else:
        raise ValueError("unknown native73 mode")
    result = subprocess.run(argv, cwd=cwd, env=env, check=False)
    verify()
    if result.returncode:
        raise SystemExit(result.returncode)
    if mode == "frontend":
        (HERE / "asset-binding.json").write_text(json.dumps(assets(), indent=2) + "\n")
    if mode == "bundle":
        assert assets() == json.loads((HERE / "asset-binding.json").read_text())
        bundle = ROOT / "target/debug/bundle/macos/Durio73.app"
        assert bundle.is_dir()
        hashes = {str(p.relative_to(ROOT)): sha(p) for p in bundle.rglob("*") if p.is_file()}
        (HERE / "built-bundle-binding.json").write_text(json.dumps(
            {"bundle": str(bundle), "fileSha256": hashes, "signing": "explicit --no-sign", "launched": False},
            indent=2) + "\n")
    if mode == "supervisor":
        binary = ROOT / "target/debug/durio-supervisor"
        (HERE / "built-supervisor-binding.json").write_text(json.dumps(
            {"path": str(binary), "sha256": sha(binary), "snapshot": str(SNAPSHOT), "launched": False},
            indent=2) + "\n")

if __name__ == "__main__":
    main()
