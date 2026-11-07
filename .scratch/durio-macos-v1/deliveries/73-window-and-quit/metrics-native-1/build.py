#!/usr/bin/env python3
"""Compile/check only native73 isolated sources and target. Does not execute any App."""
import json
import os
from pathlib import Path
import subprocess
import sys
from prepare import HERE, ROOT, SNAP, TARGET, APP, PKG, NODE_SHA, sha, write

OUT = HERE / "build-1"
NODE = SNAP / "apps/desktop/sidecars/node/bin/node"
source = json.loads((HERE / "source-binding.json").read_text())
runtime = json.loads((HERE / "runtime-binding.json").read_text())
depfile = HERE.parent / "checks/private-inputs-1/after.json"
deps = json.loads(depfile.read_text())
assert sha(depfile) == runtime["depBindingSha256"]
assert not OUT.exists()
OUT.mkdir()

def verify():
    assert TARGET != ROOT / "target" and sha(NODE) == NODE_SHA
    for relative, digest in source["productInputSha256"].items():
        assert sha(SNAP / relative) == source["changedOverlaySha256"].get(relative, digest), relative
    assert sha(SNAP / "apps/desktop/src-tauri/src/native73_guard.rs") == source["addedGuardSha256"]
    for relative, digest in runtime["assetsSha256"].items():
        assert sha(SNAP / relative) == digest, relative
    for relative, data in deps["files"].items():
        assert sha(SNAP / relative) == data["sha256"], relative
    for relative, value in deps["links"].items():
        path = SNAP / relative
        assert os.readlink(path) == value and path.resolve().is_relative_to(SNAP), relative

injected = tuple(["DURIO_", "DYLD_", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
                  "RUSTC_WORKSPACE_WRAPPER", "CARGO_TARGET_DIR", "CARGO_PROFILE_", "TAURI_CONFIG"])
assert not [k for k in os.environ if k.startswith(injected)]
env = {k: v for k, v in os.environ.items() if not k.startswith(("APPLE_", "TAURI_SIGNING_", "CSC_"))}
env.update(CARGO_TARGET_DIR=str(TARGET), CARGO_BUILD_JOBS="2", CARGO_INCREMENTAL="0",
           RUST_TEST_THREADS="1", CARGO_NET_OFFLINE="true", PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN="error")
env["PATH"] = str(NODE.parent) + ":" + env["PATH"]

def run(label, argv, cwd, build=False):
    verify()
    record = {"argv": argv, "cwd": str(cwd), "nativeTarget": str(TARGET)}
    if build:
        free = os.statvfs(ROOT).f_frsize * os.statvfs(ROOT).f_bavail
        ps = subprocess.check_output(["ps", "-axo", "pid=,comm="], text=True)
        active = [line for line in ps.splitlines() if Path(line.strip().split(None, 1)[-1]).name in {"cargo", "rustc", "rustdoc"}]
        handles = subprocess.run(["lsof", "-nP", "+D", str(ROOT / "target")], capture_output=True, text=True)
        record.update(freeBytes=free, activeCompiler=active, targetHandles={"status": handles.returncode, "stdout": handles.stdout, "stderr": handles.stderr})
    write(OUT / (label + ".plan.json"), record)
    if build:
        assert free >= 4 * 2**30 and not active and handles.returncode == 1 and not handles.stdout and not handles.stderr, record
    with (OUT / (label + ".stdout.txt")).open("xb") as stdout, (OUT / (label + ".stderr.txt")).open("xb") as stderr:
        p = subprocess.run(argv, cwd=cwd, env=env, stdout=stdout, stderr=stderr)
    verify()
    write(OUT / (label + ".result.json"), {"returncode": p.returncode, "sourceRuntimeUnchanged": True,
          "raw": {key: sha(OUT / f"{label}.{key}.txt") for key in ("stdout", "stderr")}})
    print(json.dumps({"check": label, "returncode": p.returncode}), flush=True)
    if p.returncode:
        sys.stderr.write((OUT / (label + ".stderr.txt")).read_text()[-5500:])
        sys.exit(p.returncode)

run("launcher", [sys.executable, str(HERE / "test_launcher.py"), "-v"], ROOT)
previous = HERE.parent / "native-green-2"
fixed = json.loads((previous / "built-binding.json").read_text())
q2 = Path(fixed["bundle"])
supervisor = Path(fixed["supervisor"])
proof = {q2 / rel: sha(q2 / rel) for rel in fixed["fileSha256"]}
assert all(proof[q2 / rel] == digest for rel, digest in fixed["fileSha256"].items())
proof[supervisor] = sha(supervisor)
assert proof[supervisor] == fixed["supervisorSha256"]
guard_worker = TARGET / "debug/deps/durio_desktop_native73-52a35b2a75994c06"
assert guard_worker.is_file()
proof[guard_worker] = sha(guard_worker)
env["RUSTC_WORKSPACE_WRAPPER"] = str(HERE / "instrument-bin.py")
env["P173_NATIVE_RUSTC_LOG"] = str(OUT / "actual-compiler.json")
run("bundle", [str(SNAP / "apps/desktop/node_modules/.bin/tauri"), "build", "--debug", "--bundles", "app",
    "--no-sign", "--config", '{"build":{"beforeBuildCommand":""}}'], SNAP / "apps/desktop", build=True)
bundle = TARGET / "debug/bundle/macos" / (APP + ".app")
app = bundle / "Contents/MacOS" / PKG
actual = json.loads((OUT / "actual-compiler.json").read_text())
assert actual["instrumentCoverage"] and actual["crate"] == "durio_desktop_native73_cov"
assert Path(actual["manifest"]).is_relative_to(SNAP)
assert {path: sha(path) for path in proof} == proof
write(HERE / "built-binding.json", {"bundle": str(bundle), "appSha256": sha(app), "supervisor": str(supervisor),
      "supervisorSha256": sha(supervisor), "sourceBindingSha256": sha(HERE / "source-binding.json"),
      "runtimeBindingSha256": sha(HERE / "runtime-binding.json"), "noSign": True,
      "instrumentedAppOnly": True, "originalNativeArtifactsPreserved": {str(p): digest for p, digest in proof.items()},
      "fileSha256": {str(p.relative_to(bundle)): sha(p) for p in bundle.rglob("*") if p.is_file()}})
