#!/usr/bin/env python3
"""One actual Rust Mutator site, evaluated on a real sent/held model request and its owned cleanup."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import shlex
import stat
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
D = HERE.parent
ROOT = next(p for p in HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
NODE = ROOT / "apps/desktop/sidecars/node/bin/node"
EVIDENCE = ROOT / "scripts/agent-checks/evidence.mjs"
SRC = ROOT / "apps/desktop/src-tauri/src"
SCOPE = ROOT / "target"
STAGE = Path("/private/tmp/d73-mr1")
OUT = HERE / "run-1"
COVERAGE = D / "metrics-rust-2/coverage-1"
FQN = "run_manager::tests::recovery::quit::resources::force_held::explicit_force_exits_while_a_sent_model_response_is_held_and_reopen_keeps_the_unknown_result"
EXPECTED = "explicit force must exit before the held response is released"
ORIGINAL = "if force || problems.is_empty()"
MUTATED = "if force && problems.is_empty()"
MUTATOR = "/Users/nineofour/.local/bin/mutator"
BINDING = json.loads((COVERAGE / "binding.json").read_text())
BASE_WORKER = json.loads((COVERAGE / "worker-binding.json").read_text())
SOURCE = SRC / "lifecycle.rs"

def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def write(path, value):
    with path.open("x") as f:
        json.dump(value, f, indent=2, sort_keys=True)
        f.write("\n")

def space():
    v = os.statvfs(ROOT)
    return v.f_bavail * v.f_frsize

def base_env(case):
    return {**os.environ, "PATH": str(NODE.parent) + ":" + os.environ["PATH"], "CARGO_TARGET_DIR": str(SCOPE),
            "PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN": "error", "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "2",
            "CARGO_NET_OFFLINE": "true", "RUST_TEST_THREADS": "1", "LLVM_PROFILE_FILE": str(case / "%p-%m.profraw")}

def compiler_guard(case):
    ps = subprocess.check_output(["ps", "-axo", "pid=,comm="], text=True)
    compilers = [line for line in ps.splitlines() if Path(line.strip().split(None, 1)[-1]).name in {"cargo", "rustc", "rustdoc"}]
    h = subprocess.run(["lsof", "-nP", "+D", str(SCOPE)], capture_output=True, text=True)
    record = {"at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "available": space(),
              "compilers": compilers, "targetHandles": {"rc": h.returncode, "stdout": h.stdout, "stderr": h.stderr}}
    write(case / "compiler-guard.json", record)
    assert record["available"] >= 4 * 2**30 and not compilers and h.returncode == 1 and not h.stdout and not h.stderr
    return datetime.datetime.fromisoformat(record["at"]).timestamp()

def compile_mutant(case, original, mutated):
    tree = SCOPE / "native73-mutation-source-1"
    assert not tree.exists()
    shutil.copytree(SRC, tree)
    (tree / SOURCE.name).write_bytes(mutated)
    before = {str(path.relative_to(tree)): sha(path) for path in tree.rglob("*.rs")}
    assert all(sha(SRC / name) == value for name, value in before.items() if name != SOURCE.name)
    assert (tree / SOURCE.name).read_bytes() == mutated and SOURCE.read_bytes() == original
    write(case / "source-tree.json", before)
    began = compiler_guard(case)
    argv = ["cargo", "test", "--locked", "--offline", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
    write(case / "compile.argv.json", argv)
    env = {**base_env(case), "RUSTC_WORKSPACE_WRAPPER": str(HERE / "rustc-overlay.py"),
           "P173_MUT_SOURCE": str(tree), "P173_MUT_COMPILER": str(case / "actual-rustc.json")}
    with (case / "compiler.stdout.txt").open("xb") as out, (case / "compiler.stderr.txt").open("xb") as err:
        result = subprocess.run(argv, cwd=ROOT, env=env, stdout=out, stderr=err)
    assert not result.returncode, result.returncode
    actual = json.loads((case / "actual-rustc.json").read_text())
    assert actual["crateRootUsed"] == str(tree / "main.rs") and actual["manifestDir"] == str(SRC.parent)
    artifacts = [j for j in (json.loads(line) for line in (case / "compiler.stdout.txt").read_text().splitlines())
                 if j.get("reason") == "compiler-artifact" and j.get("profile", {}).get("test") and j["target"]["name"] == "durio-desktop"]
    assert len(artifacts) == 1 and not artifacts[0]["fresh"]
    artifact = artifacts[0]
    worker = Path(artifact["executable"])
    assert worker.parent == SCOPE / "debug/deps" and worker != Path(BASE_WORKER["worker"]) and sha(worker) != BASE_WORKER["sha256"]
    assert {str(path.relative_to(tree)): sha(path) for path in tree.rglob("*.rs")} == before
    write(case / "artifact.json", artifact)
    return worker, began

def reclaim_objects(case, worker, earliest):
    # Only the link intermediates created by this very invocation; the actual binary and raw output stay.
    found = sorted(worker.parent.glob(worker.name + ".*.rcgu.o"))
    assert len(found) == 16
    h = subprocess.run(["lsof", "-nP", "+D", str(SCOPE)], capture_output=True, text=True)
    assert h.returncode == 1 and not h.stdout and not h.stderr
    verified = {}
    for path in found:
        s = path.lstat()
        assert stat.S_ISREG(s.st_mode) and s.st_nlink == 1 and s.st_uid == os.getuid() and s.st_birthtime >= earliest and s.st_mtime >= earliest
        with path.open("rb") as f:
            data = f.read(16)
        assert data[:4] == b"\xcf\xfa\xed\xfe" and struct.unpack("<I", data[12:16])[0] == 1
        verified[str(path)] = {"sha256": sha(path), "bytes": s.st_size}
    protected = {str(p): sha(p) for p in [worker, Path(BASE_WORKER["worker"]), SCOPE / "debug/durio-supervisor"]}
    write(case / "objects-before.json", {"files": verified, "protected": protected, "free": space()})
    for path in found:
        path.unlink()
    assert {p: sha(Path(p)) for p in protected} == protected
    write(case / "objects-after.json", {"protectedIdentical": True, "free": space(), "removed": len(found)})

def run_worker():
    cwd = Path.cwd()
    path = Path((cwd / "selected-worker.txt").read_text().strip())
    assert path.parent == SCOPE / "debug/deps" and path.is_file()
    os.execv(str(path), [str(path), FQN, "--exact", "--nocapture", "--color", "never"])

def adapter():
    cwd = Path.cwd().resolve()
    assert cwd == STAGE or cwd.is_relative_to(STAGE / "target/mutation-workers"), cwd
    idx = len(list(OUT.glob("case-*"))) + 1
    case = OUT / f"case-{idx}"
    case.mkdir()
    original = SOURCE.read_bytes()
    data = (cwd / "lifecycle.rs").read_bytes()
    assert original.count(ORIGINAL.encode()) == 1
    is_mutated = original != data
    if is_mutated:
        assert data == original.replace(ORIGINAL.encode(), MUTATED.encode())
    for name, digest in BINDING["sourceBytes"].items():
        assert sha(ROOT / name) == digest, name
    if is_mutated:
        worker, began = compile_mutant(case, original, data)
    else:
        worker, began = Path(BASE_WORKER["worker"]), None
        assert sha(worker) == BASE_WORKER["sha256"]
    execution = case / "execution"
    execution.mkdir()
    (execution / "lifecycle.rs").write_bytes(data)
    (execution / "selected-worker.txt").write_text(str(worker) + "\n")
    write(case / "worker.json", {"actualWorker": str(worker), "sha256": sha(worker), "isMutation": is_mutated,
          "actualMutatorCwd": str(cwd), "selectedSourceSha256": sha(execution / "lifecycle.rs"), "normalPlatform": True})
    plan = case / "plan.json"
    write(plan, {"argv": [sys.executable, str(HERE / "actual-mutator.py"), "run-worker"], "parser": "cargo",
          "phase": "mutant" if is_mutated else "green", "inputs": ["lifecycle.rs"], "expectedTests": [FQN],
          "timeoutMs": 60000, "environment": "Real same-flag instrumented Host and exact synthetic held model test. Worker identity is bound separately; alternate regular module tree changes only lifecycle.rs. Normal Platform, fixed Node and private runtime."})
    result = subprocess.run([str(NODE), str(EVIDENCE), "run", str(plan), str(case / "evidence")], cwd=execution, env=base_env(case))
    got = json.loads((case / "evidence/receipt.json").read_text())
    assert got["inputs"] == got["inputsAfter"] == {"lifecycle.rs": sha(execution / "lifecycle.rs")}
    if began is not None:
        reclaim_objects(case, worker, began)
    assert SOURCE.read_bytes() == original
    return {"PASS": 0, "TEST_FAILED": 1}.get(got["verdict"], 126)

if sys.argv[1:] == ["run-worker"]:
    run_worker()
if sys.argv[1:] == ["adapter"]:
    sys.exit(adapter())

assert not STAGE.exists()
STAGE.mkdir()
OUT.mkdir()
shutil.copy2(SOURCE, STAGE / "lifecycle.rs")
original = sha(SOURCE)
scan = subprocess.check_output([MUTATOR, "--scan", "--root", str(STAGE), "--lines", "210", str(STAGE / "lifecycle.rs")], cwd=STAGE, text=True)
(OUT / "scope.txt").write_text(scan)
assert "Scan: 1 mutation sites" in scan and "|| -> &&" in scan
argv = [MUTATOR, "--root", str(STAGE), "--lines", "210", "--no-coverage", "--mutate-all", "--max-workers", "1",
        "--timeout-factor", "100", "--verbose", "--test-command", shlex.join([sys.executable, str(HERE / "actual-mutator.py"), "adapter"]),
        str(STAGE / "lifecycle.rs")]
write(OUT / "cli.argv.json", argv)
with (OUT / "cli.stdout.txt").open("xb") as out, (OUT / "cli.stderr.txt").open("xb") as err:
    code = subprocess.run(argv, cwd=STAGE, stdout=out, stderr=err).returncode
write(OUT / "cli-exit.json", {"status": code})
assert sha(SOURCE) == sha(STAGE / "lifecycle.rs") == original
comparison = OUT / "compare.plan.json"
write(comparison, {"baseline": str(OUT / "case-1/evidence/receipt.json"), "mutant": str(OUT / "case-2/evidence/receipt.json"),
                   "changedInputs": ["lifecycle.rs"], "failureContains": [EXPECTED]})
subprocess.run([str(NODE), str(EVIDENCE), "compare", str(comparison), str(OUT / "compare.json")], cwd=STAGE)
restored = subprocess.run([sys.executable, str(HERE / "actual-mutator.py"), "adapter"], cwd=STAGE)
result = json.loads((OUT / "compare.json").read_text())
write(OUT / "summary.json", {"verdict": result["verdict"], "cliStatus": code, "restoredStatus": restored.returncode,
      "originalPreserved": sha(SOURCE) == original, "available": space()})
print(json.dumps({"verdict": result["verdict"], "cli": code, "restored": restored.returncode, "available": space()}))
assert code == 0 and result["verdict"] == "KILLED" and restored.returncode == 0
