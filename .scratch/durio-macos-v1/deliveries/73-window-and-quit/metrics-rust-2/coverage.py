#!/usr/bin/env python3
"""Actual host-only LLVM coverage for changed quit owners and their direct sources."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
D = HERE.parent
ROOT = next(p for p in HERE.parents if (p / "Cargo.toml").is_file() and (p / "AGENTS.md").is_file())
TARGET = ROOT / "target"
NODE = ROOT / "apps/desktop/sidecars/node/bin/node"
OUT = HERE / sys.argv[1]
COVER = OUT / "coverage"
PROFILES = OUT / "profiles"
PATHS = json.loads((D / "host-final-verified-1/binding.json").read_text())["files"]
RUNTIME = json.loads((D / "checks/private-inputs-1/after.json").read_text())
PLAN_SCOPES = {
    "quit-resources": "run_manager::tests::recovery::quit::",
    "admission": "run_manager::tests::quit::",
    "terminal-admission": "terminal::tests::quit::",
    "supervisor-launch": "supervisor::tests::quit::",
    "supervisor-probe": "supervisor::tests::probe::",
    "gateway-results": "gateway::tests::",
    "relay-results": "relay::tests::",
    "host-launch": "host::tests::",
}
def sha(p):
    with p.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()
def write(path, obj):
    with path.open("x") as f:
        json.dump(obj, f, indent=2, sort_keys=True)
        f.write("\n")

assert re.fullmatch(r"coverage-[1-9][0-9]*", sys.argv[1])
assert sha(NODE) == "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
OUT.mkdir()
COVER.mkdir()
PROFILES.mkdir()
ENV = dict(os.environ, CARGO_TARGET_DIR=str(TARGET), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2",
           CARGO_NET_OFFLINE="true", RUST_TEST_THREADS="1", PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN="error",
           LLVM_PROFILE_FILE=str(PROFILES / "%p-%m.profraw"))
ENV["PATH"] = str(NODE.parent) + ":" + ENV["PATH"]
sources = {path: sha(ROOT / path) for path in PATHS}
def verify():
    assert all(sha(ROOT / path) == digest for path, digest in sources.items())
    for path, entry in RUNTIME["files"].items():
        assert sha(ROOT / path) == entry["sha256"], path
    for path, target in RUNTIME["links"].items():
        assert os.readlink(ROOT / path) == target and (ROOT / path).resolve().is_relative_to(ROOT), path

def guard():
    v = os.statvfs(ROOT)
    free = v.f_bavail * v.f_frsize
    keys = [key for key in os.environ if key.startswith(("DURIO_", "DYLD_", "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_TARGET_DIR", "CARGO_PROFILE_", "LLVM_PROFILE_FILE"))]
    ps = subprocess.check_output(["ps", "-axo", "pid=,comm="], text=True)
    active = [line for line in ps.splitlines() if Path(line.strip().split(None, 1)[-1]).name in {"cargo", "rustc", "rustdoc"}]
    handles = subprocess.run(["lsof", "-nP", "+D", str(TARGET)], capture_output=True, text=True)
    record = {"at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "freeBytes": free, "active": active,
              "injectionKeys": keys, "targetHandles": {"status": handles.returncode, "stdout": handles.stdout, "stderr": handles.stderr}}
    write(OUT / "guard.json", record)
    assert free >= 4 * 2**30 and not keys and not active and handles.returncode == 1 and not handles.stdout and not handles.stderr

def receipt(label, argv, env, tests=()):
    plan = OUT / f"{label}.plan.json"
    write(plan, {"argv": argv, "parser": "cargo" if tests else "command",
                 "phase": "check", "inputs": list(sources), "timeoutMs": 240000,
                 "expectedTests": list(tests),
                 "environment": "Pinned Node, private dependency graph, host-only LLVM wrapper for compile, normal Platform; synthetic owned lifecycle sources"})
    dest = OUT / label
    result = subprocess.run([str(NODE), "scripts/agent-checks/evidence.mjs", "run", str(plan), str(dest)], cwd=ROOT, env=env)
    actual = json.loads((dest / "receipt.json").read_text())
    assert actual["inputs"] == actual["inputsAfter"] == sources
    assert all(sha(dest / key) == digest for key, digest in actual["artifacts"].items())
    if result.returncode or actual["verdict"] != "PASS":
        print((dest / "stderr.txt").read_text()[-4500:], file=sys.stderr)
        print((dest / "stdout.txt").read_text()[-4500:])
        raise SystemExit(1)
    return dest, actual

verify()
guard()
write(OUT / "binding.json", {"sourceBytes": sources, "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
    "nodeSha256": sha(NODE), "privateRuntimeSha256": sha(D / "checks/private-inputs-1/after.json"),
    "wrapperSha256": sha(HERE / "instrument-host-test.py"), "scopes": PLAN_SCOPES})
compile_args = ["cargo", "test", "--locked", "--offline", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
dest, built = receipt("build", compile_args, {**ENV, "RUSTC_WORKSPACE_WRAPPER": str(HERE / "instrument-host-test.py")})
artifacts = [a for a in (json.loads(line) for line in (dest / "stdout.txt").read_text().splitlines())
             if a.get("reason") == "compiler-artifact" and a.get("profile", {}).get("test") and a["target"]["name"] == "durio-desktop"]
assert len(artifacts) == 1 and Path(artifacts[0]["manifest_path"]).is_relative_to(ROOT)
worker = Path(artifacts[0]["executable"])
worker_sha = sha(worker)
write(OUT / "worker-binding.json", {"worker": str(worker), "sha256": worker_sha, "cargoArtifact": artifacts[0]})
list_argv = [str(worker), "--list", "--color", "never"]
list_path, _ = receipt("list", list_argv, ENV)
available = [line.removesuffix(": test") for line in (list_path / "stdout.txt").read_text().splitlines() if line.endswith(": test")]
checks = []
for label, prefix in PLAN_SCOPES.items():
    tests = [test for test in available if test.startswith(prefix)]
    assert tests, prefix
    args = [str(worker), prefix, "--color", "never"]
    dest, result = receipt(label, args, ENV, tests)
    checks.append({"filter": prefix, "tests": len(tests), "receiptSha256": sha(dest / "receipt.json")})
    assert sha(worker) == worker_sha
verify()
raw = sorted(PROFILES.glob("*.profraw"))
assert raw
info = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, text=True)
host = next(line.removeprefix("host: ") for line in info.splitlines() if line.startswith("host: "))
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], cwd=ROOT, text=True).strip())
llvm = sysroot / "lib/rustlib" / host / "bin"
profdata = OUT / "harness.profdata"
subprocess.run([str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, raw), "-o", str(profdata)], check=True)
lcov = COVER / "lcov.info"
with lcov.open("xb") as dest:
    subprocess.run([str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile=" + str(profdata), str(worker)], stdout=dest, check=True)
write(OUT / "coverage-result.json", {"checks": checks, "actualHostTestCount": sum(c["tests"] for c in checks),
    "harnessSha256": worker_sha, "profileFiles": {p.name: sha(p) for p in raw}, "profileDataSha256": sha(profdata), "lcovSha256": sha(lcov),
    "rustc": info, "llvm": str(llvm), "note": "Host test-only LLVM coverage. Native Cocoa callbacks were observed separately, not executed by this harness."})
print(json.dumps({"coverage": str(lcov), "tests": sum(c["tests"] for c in checks)}))
