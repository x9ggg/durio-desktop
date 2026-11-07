"""Build and bind the test shell, never launches it. Requires the coordinated Rust window."""
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import tempfile

from prepare import HERE, ROOT, BASE, SNAP, APP, BINARY, IDENT, SHARED, bind, owned_clone, sha

mode, attempt = sys.argv[1:]
assert mode in {"guard", "bundle"} and attempt.isascii() and attempt.isdigit()
OUT = HERE / f"build-{mode}-{attempt}"
NODE = SNAP / "apps/desktop/sidecars/node/bin/node"
plan = json.loads((HERE / "source-binding.json").read_text())
runtime = json.loads((HERE / "runtime-binding.json").read_text())
assert runtime["sourceBindingSha256"] == sha(HERE / "source-binding.json")
assert runtime["node"]["sha256"] == plan["nodeSha256"]
OUT.mkdir()

def verify_source():
    for path, digest in plan["sourceSha256"].items():
        assert sha(SNAP / path) == plan["overlaySha256"].get(path, digest), path
    assert sha(SNAP / "apps/desktop/src-tauri/src/native51_guard.rs") == plan["guardSha256"]
    assert sha(NODE) == plan["nodeSha256"]

def guard(label):
    free = os.statvfs(SHARED).f_frsize * os.statvfs(SHARED).f_bavail
    ps = subprocess.check_output(["ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in ps.splitlines()
              if (name := Path(line.strip().split(None, 1)[-1]).name) in {"cargo", "rustc", "clippy-driver", "durio-supervisor"}
              or name.startswith("durio-desktop")]
    lsof = subprocess.run(["/usr/sbin/lsof", "-nP", "-Fpcfn"], capture_output=True, text=True, check=True)
    handles = [line for line in lsof.stdout.splitlines()
               if any(line.startswith("n" + path) for path in (str(SHARED), str(BASE), scratch))]
    result = {"freeBytes": free, "compilerProcesses": active, "targetHandles": handles, "lsofStderr": lsof.stderr}
    bind(OUT / (label + ".guard.json"), result)
    assert free >= 4 * 2**30 and not active and not handles and not lsof.stderr

scratch = tempfile.mkdtemp(prefix="d51n.", dir="/private/tmp")
env = {k: os.environ[k] for k in ("HOME", "USER", "LOGNAME", "PATH", "LANG") if k in os.environ}
env.update(PATH=str(NODE.parent) + ":" + env["PATH"], TMPDIR=scratch, CARGO_TARGET_DIR=str(SHARED),
           CARGO_BUILD_JOBS="2", CARGO_INCREMENTAL="0", CARGO_NET_OFFLINE="true", PYTHONDONTWRITEBYTECODE="1")

def run(label, argv, cwd, build=False):
    verify_source()
    if build:
        guard(label)
    bind(OUT / f"{label}.plan.json", {"argv": [str(arg) for arg in argv], "cwd": str(cwd), "target": str(SHARED), "tmpdir": scratch})
    with (OUT / f"{label}.stdout.txt").open("xb") as stdout, (OUT / f"{label}.stderr.txt").open("xb") as stderr:
        proc = subprocess.run(argv, cwd=cwd, env=env, stdout=stdout, stderr=stderr)
    bind(OUT / f"{label}.result.json", {"exit": proc.returncode,
        "stdoutSha256": sha(OUT / f"{label}.stdout.txt"), "stderrSha256": sha(OUT / f"{label}.stderr.txt")})
    verify_source()
    if proc.returncode:
        print((OUT / f"{label}.stderr.txt").read_text()[-4000:], file=sys.stderr)
        raise SystemExit(proc.returncode)

def frontend_assets():
    return {str(p.relative_to(SNAP)): sha(p)
            for p in (SNAP / "apps/desktop/dist").rglob("*") if p.is_file()}

guard_proof_path = HERE / "guard-binding.json"
if mode == "guard":
    run("launcher", [sys.executable, HERE / "test_launcher.py"], ROOT)
    run("typecheck", [NODE, SNAP / "node_modules/typescript/bin/tsc", "-p", SNAP / "apps/desktop"], SNAP)
    run("frontend", [NODE, SNAP / "apps/desktop/node_modules/vite/bin/vite.js", "build"], SNAP / "apps/desktop")
    run("host-guard", ["cargo", "test", "--locked", "-p", BINARY, "native51_guard::tests", "--", "--test-threads=1"], SNAP, build=True)
    raw = (OUT / "host-guard.stderr.txt").read_text()
    binary = Path(re.search(r"Running unittests[^\n]*\((/[^)]+)\)", raw).group(1))
    assert binary.is_relative_to(SHARED)
    assert "4 passed; 0 failed" in (OUT / "host-guard.stdout.txt").read_text()
    bind(guard_proof_path, {
        "binary": str(binary), "binarySha256": sha(binary),
        "sourceBindingSha256": sha(HERE / "source-binding.json"),
        "runtimeBindingSha256": sha(HERE / "runtime-binding.json"),
        "frontendAssets": frontend_assets(), "raw": str(OUT),
        "rawSha256": {p.name: sha(p) for p in OUT.iterdir() if p.is_file()},
    })
    raise SystemExit(0)

proof = json.loads(guard_proof_path.read_text())
assert proof["sourceBindingSha256"] == sha(HERE / "source-binding.json")
assert proof["runtimeBindingSha256"] == sha(HERE / "runtime-binding.json")
assert proof["frontendAssets"] == frontend_assets()
assert proof["binarySha256"] == sha(Path(proof["binary"]))
assert all(sha(Path(proof["raw"]) / name) == digest for name, digest in proof["rawSha256"].items())
# The shared top-level name can be replaced by later builds. The retained alias
# is byte-identical to the executable the ordinary product hook actually used.
hook_path = HERE.parent / "late-write-boundary-1/normal-hook-3/binding.json"
hook = json.loads(hook_path.read_text())
assert (hook["productHead"], hook["productTree"]) == (plan["productHead"], plan["productTree"])
historical_worker = SHARED / "debug/durio-supervisor"
worker_source = SHARED / "debug/deps/durio_supervisor-95be9194dfcfffcc"
worker_sha = hook["artifactSha256"][str(historical_worker)]
assert worker_source.resolve(strict=True) == worker_source and sha(worker_source) == worker_sha
worker_binding = {"path": str(worker_source), "sha256": worker_sha,
                  "ordinaryHookBinding": str(hook_path), "ordinaryHookBindingSha256": sha(hook_path),
                  "ordinaryHookArtifactPath": str(historical_worker),
                  "productHead": hook["productHead"], "productTree": hook["productTree"]}
bind(OUT / "worker-source.json", worker_binding)
run("bundle", [SNAP / "apps/desktop/node_modules/.bin/tauri", "build", "--debug", "--bundles", "app",
               "--no-sign", "--config", '{"build":{"beforeBuildCommand":""}}'], SNAP / "apps/desktop", build=True)
built = SHARED / "debug/bundle/macos" / (APP + ".app")
bundle = BASE / (APP + ".app")
owned_clone(built, bundle)
binary = bundle / "Contents/MacOS" / BINARY
worker = bundle / "Contents/MacOS/durio-supervisor"
assert sha(worker_source) == worker_sha
owned_clone(worker_source, worker)
assert sha(worker) == worker_sha
plist = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
assert plist["CFBundleIdentifier"] == IDENT and plist["CFBundleExecutable"] == BINARY
files = {str(p.relative_to(bundle)): sha(p) for p in bundle.rglob("*") if p.is_file()}
marker = BASE / "native51-marker.json"
config = json.loads(marker.read_text())
assert config["enabled"] is False
temp = marker.with_suffix(".tmp")
bind(temp, config | {"appSha256": sha(binary), "supervisorSha256": sha(worker)})
temp.replace(marker)
rejected = subprocess.run([sys.executable, HERE / "fail_closed_launcher.py"], cwd=ROOT,
                          env={"PATH": "/usr/bin:/bin"}, capture_output=True, check=False)
assert rejected.returncode == 64 and b"disabled" in rejected.stderr, rejected
(OUT / "disabled-launcher.stderr.txt").write_bytes(rejected.stderr)
bind(HERE / "built-binding.json", {
    "bundle": str(bundle), "appSha256": sha(binary), "supervisorSha256": sha(worker),
    "supervisorSource": worker_binding,
    "nodeSha256": sha(NODE), "bundleFiles": files, "sourceBindingSha256": sha(HERE / "source-binding.json"),
    "runtimeBindingSha256": sha(HERE / "runtime-binding.json"),
    "frontendAssets": frontend_assets(), "guardBindingSha256": sha(guard_proof_path),
    "noSign": True, "disabledLauncherRefused": True, "appWasNotLaunched": True,
})
