"""Fresh host-only LLVM coverage for the two frozen finite real Pi file-gate failure tests."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys

BASE = Path(__file__).resolve().parent
ROOT = next(p for p in BASE.parents if (p / "Cargo.toml").is_file())
OUT = BASE / "checks" / sys.argv[1]
assert OUT.parent == BASE / "checks" and not OUT.exists()
OUT.mkdir()
PROFILES = OUT / "profiles"
PROFILES.mkdir()
WRAPPER = BASE / "instrument-host-test.py"
SCOPES = json.loads((BASE / "coverage-scopes.json").read_text())
assert list(SCOPES) == ["gate", "double"]
LCOV_CACHE = ROOT / "target/coverage/rust/lcov.info"
assert not LCOV_CACHE.exists(), "preserve previous coverage report"
ENV = dict(os.environ, CARGO_TARGET_DIR="/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target", CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="1", LLVM_PROFILE_FILE=str(PROFILES / "%p-%m.profraw"), RUSTC_WORKSPACE_WRAPPER=str(WRAPPER), PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN="error")
ENV["TMPDIR"] = json.loads((BASE / "temporary-root.json").read_text())["path"] + "/"
ENV["PATH"] = str(ROOT / "apps/desktop/sidecars/node/bin") + os.pathsep + ENV["PATH"]
os.environ.update(ENV)
VERIFY = runpy.run_path(str(BASE / "command.py"), run_name="fix61_coverage_runtime")["verify_runtime"]

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def save(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")

def compile_host():
    argv = ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop", "--no-run", "--message-format=json"]
    assert shutil.disk_usage(ENV["CARGO_TARGET_DIR"]).free >= 4 * 1024**3, "coordinator build gate before coverage compile"
    result = subprocess.run(argv, cwd=ROOT, env=ENV, capture_output=True)
    (OUT / "compile.jsonl").write_bytes(result.stdout)
    (OUT / "compile.stderr.txt").write_bytes(result.stderr)
    save("compile-result.json", {"argv": argv, "exitCode": result.returncode, "stdoutSha256": sha(OUT / "compile.jsonl"), "stderrSha256": sha(OUT / "compile.stderr.txt"), "wrapperSha256": sha(WRAPPER)})
    assert result.returncode == 0, result.stderr.decode()[-4000:]
    artifacts = [json.loads(line) for line in result.stdout.splitlines() if line.startswith(b"{")]
    hosts = [a for a in artifacts if a.get("reason") == "compiler-artifact" and a.get("executable") and a.get("profile", {}).get("test") and a["target"]["name"] == "durio-desktop"]
    assert len(hosts) == 1 and hosts[0]["target"]["src_path"] == str(ROOT / "apps/desktop/src-tauri/src/main.rs")
    assert hosts[0]["fresh"] is False, "fresh owned host-only variant required"
    executable = Path(hosts[0]["executable"])
    hosts[0]["actualBinarySha256"] = sha(executable)
    save("compiler-artifact.json", hosts)
    frozen = OUT / "bin/durio-desktop-host-only"
    frozen.parent.mkdir()
    subprocess.run(["/bin/cp", "-c", str(executable), str(frozen)], check=True)
    frozen.chmod(0o555)
    assert sha(frozen) == hosts[0]["actualBinarySha256"]
    binding = {"executable": str(executable), "frozenExecutable": str(frozen), "sha256": sha(executable), "frozenSha256": sha(frozen), "wrapperSha256": sha(WRAPPER), "actualSource": hosts[0]["target"]["src_path"], "note": "Tests execute the original target path because supervisor_program derives its normal target layout from current_exe; the identical frozen copy is kept for export/archive only."}
    save("binary-binding.json", binding)
    return binding

def exact_scope(binding, scope, test):
    executable = Path(binding["executable"])
    assert sha(executable) == binding["sha256"]
    plan = json.loads((BASE / "plans" / (scope + ".green.json")).read_text())
    assert plan["expectedTests"] == [test]
    # Keep the same finite exact Cargo/TERM wrapper and its natural completion markers.
    assert plan["argv"][9] == test
    extra = [Path(__file__), WRAPPER, BASE / "coverage-scopes.json", BASE / "review.py", BASE / "plans" / (scope + ".green.json"), OUT / "binary-binding.json"]
    plan["inputs"] += [str(path.relative_to(ROOT)) for path in extra]
    plan["environment"] += "; new host-only instrumented variant via unchanged 72 wrapper; fresh binary binding and source/config/review/scopes inputs captured; ordinary dependencies not instrumented; runtime verified before/after each exact finite scope"
    spec = OUT / (scope + ".plan.json")
    spec.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
    VERIFY()
    destination = OUT / scope
    result = subprocess.run([str(ROOT / "apps/desktop/sidecars/node/bin/node"), str(ROOT / "scripts/agent-checks/evidence.mjs"), "run", str(spec), str(destination)], cwd=ROOT, env=ENV)
    VERIFY()
    audit = subprocess.run([sys.executable, str(BASE / "review.py"), str(destination), "PASS"], cwd=ROOT, env=ENV)
    assert result.returncode == 0 and audit.returncode == 0, scope
    assert sha(executable) == binding["sha256"]
    return {"scope": scope, "test": test, "receiptSha256": sha(destination / "receipt.json"), "actualBinarySha256": sha(executable), "runtimeBeforeAfterVerified": True}

def export_profile(binding):
    assert sha(Path(binding["executable"])) == binding["sha256"]
    frozen = Path(binding["frozenExecutable"])
    assert sha(frozen) == binding["sha256"]
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split(": ", 1)[1] for line in version.splitlines() if line.startswith("host: "))
    llvm = Path(sysroot) / "lib/rustlib" / host / "bin"
    profiles = sorted(PROFILES.glob("*.profraw"))
    assert profiles, "fresh instrumented profiles required"
    profdata = OUT / "harness.profdata"
    subprocess.run([str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, profiles), "-o", str(profdata)], check=True)
    lcov = OUT / "harness.lcov"
    with lcov.open("wb") as output:
        subprocess.run([str(llvm / "llvm-cov"), "export", "--format=lcov", "--instr-profile=" + str(profdata), str(frozen)], stdout=output, check=True)
    LCOV_CACHE.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(lcov, LCOV_CACHE)
    return {"rustc": version, "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(), "profiles": {p.name: sha(p) for p in profiles}, "profdataSha256": sha(profdata), "lcovSha256": sha(lcov), "finalOriginalBinarySha256": sha(Path(binding["executable"])), "finalFrozenBinarySha256": sha(frozen)}

def main():
    metadata = {"state": "running", "stage": "preflight", "method": "fresh host-only durio_desktop --test using unchanged72 wrapper; normal mutator-sweep/mutator-target dependencies reused; no native/full/install/real Provider/Keychain/default dev data", "checks": [], "scopesReadFrom": "coverage-scopes.json", "wrapperSha256": sha(WRAPPER)}
    try:
        VERIFY()
        metadata["stage"] = "compile"
        save("metadata.json", metadata)
        binding = compile_host()
        metadata.update(binding)
        for scope, test in SCOPES.items():
            metadata["stage"] = "test:" + scope
            save("metadata.json", metadata)
            metadata["checks"].append(exact_scope(binding, scope, test))
        metadata["stage"] = "export"
        save("metadata.json", metadata)
        metadata.update(export_profile(binding))
        VERIFY()
        metadata.update(state="complete", stage="done")
        save("metadata.json", metadata)
        print(json.dumps({"coverage": "complete", "checks": len(metadata["checks"]), "binarySha256": binding["sha256"], "profileCount": len(metadata["profiles"])}))
    except BaseException as error:
        metadata.update(state="failed", failure={"type": type(error).__name__, "message": str(error)})
        save("metadata.json", metadata)
        raise

main()
