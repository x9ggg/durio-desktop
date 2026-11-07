"""Finite evidence command for one actual mutator-generated Run-key site.

The CLI owns its overlay; only its input-copy helper materializes source files.
No installation, process enumeration, signal recovery or extra fixture cleanup.
"""
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys
import time

from mutator.workers import _copy_importer

OUT = Path(__file__).resolve().parent
OWNER = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
ROOT = Path.cwd().resolve()
RELATIVE = OUT.relative_to(OWNER)
CURRENT = ROOT / RELATIVE
SCOPE = OUT / "actual-mutator-cli-2"
SOURCE = "apps/desktop/src-tauri/src/run_manager.rs"
TARGET = Path("/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def source_inputs():
    data = json.loads((OUT / "mutator-inputs-2.json").read_text())
    assert all(sha(OWNER / name) == expected for name, expected in data["inputs"].items())
    if ROOT != OWNER:
        ROOT.relative_to(OWNER / "target/mutation-workers")
        assert ROOT.name.startswith("worker-") and ROOT.parent.name.startswith("run-")
        for name in [*data["inputs"], str(RELATIVE / "mutator-inputs-2.json")]:
            _copy_importer(ROOT, OWNER, name)
    entry = ROOT / "scripts/agent-checks/evidence.mjs"
    assert "scripts/agent-checks/evidence.mjs" in data["inputs"]
    assert entry.is_file() and not entry.is_symlink() and entry.resolve() == entry, "worker evidence entry must be materialized at its real argv path"
    changed = [name for name, expected in data["inputs"].items() if sha(ROOT / name) != expected]
    if ROOT == OWNER:
        assert not changed, changed
    else:
        assert changed == [SOURCE], changed
        original = (OWNER / SOURCE).read_bytes()
        before = b"self.record_gap(&key.0, &detail);"
        assert original.count(before) == 1
        assert (ROOT / SOURCE).read_bytes() == original.replace(before, b"self.record_gap(&key.1, &detail);", 1)
    return data


def configure_environment():
    # The CLI adds PYTHONPATH only for worker discovery; normalize it in every stage.
    os.environ.pop("PYTHONPATH", None)
    injections = ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTC_BOOTSTRAP", "RUSTC", "LLVM_PROFILE_FILE", "DYLD_INSERT_LIBRARIES", "DYLD_LIBRARY_PATH", "DYLD_FRAMEWORK_PATH", "LD_PRELOAD", "DURIO_TEST_SUPERVISOR"]
    assert not {name: os.environ[name] for name in injections if os.environ.get(name)}
    temporary = json.loads((CURRENT / "temporary-root.json").read_text())["path"]
    os.environ.update(CARGO_TARGET_DIR=str(TARGET), CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="1", TMPDIR=temporary + "/", PYTHONDONTWRITEBYTECODE="1", PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN="error")
    node = str(OWNER / "apps/desktop/sidecars/node/bin")
    os.environ["PATH"] = os.pathsep.join([node, *[entry for entry in os.environ["PATH"].split(os.pathsep) if entry != node]])


def verify_runtime():
    runpy.run_path(str(CURRENT / "command.py"), run_name="actual_mutator_runtime")["verify_runtime"]()
    tools = json.loads((CURRENT / "mutator-tool-runtime-1.json").read_text())
    assert all(sha(Path(name)) == expected for name, expected in tools["files"].items())
    assert all(str(Path(name).resolve()) == expected for name, expected in tools["links"].items())


def freeze_binary(path):
    digest = sha(path)
    archive = OUT / "binaries" / (digest + ".gz")
    archive.parent.mkdir(exist_ok=True)
    if not archive.exists():
        with path.open("rb") as source, archive.open("xb") as target:
            with gzip.GzipFile(fileobj=target, mode="wb", compresslevel=1, mtime=0) as compressed:
                shutil.copyfileobj(source, compressed)
    with gzip.open(archive, "rb") as saved:
        assert hashlib.file_digest(saved, "sha256").hexdigest() == digest
    return {"executable": str(path), "sha256": digest, "archive": str(archive), "archiveSha256": sha(archive)}


def cache_snapshot(directory):
    binaries = {}
    for path in sorted((TARGET / "debug/deps").glob("durio_desktop-*")):
        if re.fullmatch(r"durio_desktop-[0-9a-f]{16}", path.name) and path.is_file():
            binaries[path.name] = freeze_binary(path)
    fingerprints = {}
    for folder in sorted((TARGET / "debug/.fingerprint").glob("durio-desktop-*")):
        for path in sorted(folder.iterdir()):
            if path.is_file():
                relative = path.relative_to(TARGET)
                copied = directory / relative
                copied.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, copied)
                fingerprints[str(relative)] = sha(path)
    for path in sorted((TARGET / "debug/deps").glob("durio_desktop-*.d")):
        shutil.copyfile(path, directory / path.name)
    return {"binaries": binaries, "fingerprints": fingerprints}


def prepare_host(stage, data):
    directory = SCOPE / stage / "cache"
    directory.mkdir()
    snapshot = cache_snapshot(directory)
    normal = data["normalArtifact"]
    owned = snapshot["binaries"].get(normal["executableName"], {}).get("sha256") == normal["sha256"]
    needs_fresh = ROOT != OWNER or stage == "restore" or not owned
    save(directory / "before.json", {"root": str(ROOT), "normalOwnedReferenceMatched": owned, "requiresFreshHost": needs_fresh, "reason": "CARGO_MANIFEST_DIR changes or no byte-identical proven owned normal host; preserve host/dep-info/fingerprints, invalidate only the ordinary test-host fingerprint hash", **snapshot})
    if needs_fresh: invalidate_host_fingerprint(directory)
    return needs_fresh


def invalidate_host_fingerprint(directory):
    spec = json.loads((CURRENT / "mutator-normal-fingerprint-1.json").read_text())
    fingerprint = TARGET / spec["relativeFingerprint"]
    candidates = []
    if fingerprint.exists():
        actual = json.loads(Path(str(fingerprint) + ".json").read_text())
        assert {name: actual[name] for name in spec["requiredFields"]} == spec["requiredFields"]
        candidates.append({"path": str(fingerprint), "sha256": sha(fingerprint), "bytes": fingerprint.stat().st_size})
    save(directory / "invalidation-dry-run.json", {"wouldUnlink": candidates, "preserves": "all executable/dep-info/JSON/object/library/profile/build-script files; no cargo clean"})
    for item in candidates:
        assert sha(Path(item["path"])) == item["sha256"]
        Path(item["path"]).unlink()
    save(directory / "invalidation-result.json", {"unlinked": candidates})


def host_artifacts(destination):
    artifacts = []
    local = []
    for line in (destination / "stdout.txt").read_text().splitlines():
        if not line.startswith("{"): continue
        try: item = json.loads(line)
        except json.JSONDecodeError: continue
        if item.get("reason") != "compiler-artifact": continue
        if item["package_id"].startswith("path+"):
            local.append(item)
        if item.get("executable") and item["target"]["name"] == "durio-desktop":
            artifacts.append(item)
    save(destination / "compiler-artifact.json", artifacts)
    local_artifacts(destination, local)
    return artifacts


def local_artifacts(destination, items):
    assert all(Path(item["manifest_path"]).is_relative_to(ROOT) for item in items)
    assert all(Path(item["target"]["src_path"]).resolve().is_relative_to(ROOT) for item in items)
    bindings = [{"artifact": item, "fileSha256": {name: sha(Path(name)) for name in item["filenames"]}} for item in items]
    save(destination / "local-compiler-artifacts.json", bindings)


def record_artifact(destination, require_fresh, previous):
    artifacts = host_artifacts(destination)
    assert len(artifacts) == 1
    host = artifacts[0]
    assert host["manifest_path"] == str(ROOT / "apps/desktop/src-tauri/Cargo.toml")
    assert host["target"]["src_path"] == str(ROOT / "apps/desktop/src-tauri/src/main.rs")
    assert host["package_id"].startswith("path+file://" + str(ROOT / "apps/desktop/src-tauri") + "#")
    assert host["profile"]["test"] and host["features"] == []
    assert not require_fresh or host["fresh"] is False
    binding = {**freeze_binary(Path(host["executable"])), "manifestDir": str(ROOT / "apps/desktop/src-tauri"), "srcPath": host["target"]["src_path"], "fresh": host["fresh"], "profile": host["profile"], "features": host["features"]}
    assert previous is None or previous["sha256"] == binding["sha256"]
    save(destination / "binary-binding.json", binding)
    return binding


def exact_run(scope, phase, destination, data, require_fresh, previous):
    plan = json.loads((CURRENT / "plans" / (scope + ".green.json")).read_text())
    # This relative argv and every input name are identical across all three stages.
    plan["argv"][1] = str(RELATIVE / "command.py")
    plan["phase"] = phase
    plan["inputs"] = [*data["inputs"], str(RELATIVE / "mutator-inputs-2.json")]
    plan["environment"] = data["environment"]
    expected = CURRENT / "plans/actual-mutator-cases-2" / destination.parent.name / (scope + ".json")
    assert plan == json.loads(expected.read_text()), "planned exact argv/inputs/environment must remain identical"
    assert not destination.exists()
    spec = destination.parent / (destination.name + ".plan.json")
    save(spec, plan)
    source_inputs()
    verify_runtime()
    free = shutil.disk_usage(TARGET).free
    save(destination.parent / (scope + "-build-gate.json"), {"freeBytes": free, "minimumBytes": 4 * 1024**3, "target": str(TARGET)})
    assert free >= 4 * 1024**3, "coordinator disk gate: stop before a new build below4GiB"
    command = [str(OWNER / "apps/desktop/sidecars/node/bin/node"), str(ROOT / "scripts/agent-checks/evidence.mjs")]
    subprocess.run([*command, "run", str(spec), str(destination)], cwd=ROOT, check=False)
    verify_runtime()
    source_inputs()
    receipt = json.loads((destination / "receipt.json").read_text())
    expected = receipt["verdict"]
    if expected not in {"PASS", "TEST_FAILED"} or (phase != "mutant" and expected != "PASS"):
        return 125, previous
    binding = record_artifact(destination, require_fresh, previous)
    diagnostic = data["scopes"][scope]["failureContains"]
    audit = subprocess.run([sys.executable, str(CURRENT / "review.py"), str(destination), expected, diagnostic], cwd=ROOT)
    if audit.returncode: return 125, binding
    return (1 if expected == "TEST_FAILED" else 0), binding


def measurement_stage():
    restoration = len(sys.argv) == 2 and sys.argv[1] == "restore"
    assert sys.argv[1:] in [[], ["restore"]]
    assert not restoration or ROOT == OWNER
    phase = "mutant" if ROOT != OWNER else "green"
    stage = "restore" if restoration else ("mutant" if phase == "mutant" else "baseline")
    return phase, stage


def run_scopes(data, phase, directory, fresh, started):
    results, binding = [], None
    for scope in data["scopes"]:
        result, binding = exact_run(scope, phase, directory / scope, data, fresh and binding is None, binding)
        results.append(result)
        if result == 125: break
    completed = time.monotonic_ns()
    save(directory / "result.json", {"stage": directory.name, "results": results, "binary": binding, "sourceAndRuntimeVerifiedAfter": True, "controllerStartedNs": started, "controllerCompletedNs": completed, "controllerElapsedNs": completed - started, "controllerCompletedNormally": True})
    return 125 if 125 in results else (1 if any(results) else 0)


def observed_scope_processes(stage, data):
    scopes = []
    for scope in data["scopes"]:
        path = SCOPE / stage / scope / "receipt.json"
        if not path.exists(): continue
        receipt = json.loads(path.read_text())
        scopes.append({"scope": scope, "receiptSha256": sha(path), "process": receipt["process"], "tests": receipt["tests"], "verdict": receipt["verdict"]})
    return scopes


def observe_measurement(restoration):
    data = source_inputs()
    configure_environment()
    verify_runtime()
    stage = "restore" if restoration else ("baseline" if ROOT == OWNER else "mutant")
    argv = [sys.executable, str(OUT / "actual-mutator-check-2.py"), *(["restore"] if restoration else [])]
    child = subprocess.run(argv, cwd=ROOT)
    scopes = observed_scope_processes(stage, data)
    completed = SCOPE / stage / "result.json"
    path = SCOPE / (stage + "-process.json")
    assert not path.exists()
    save(path, {"argv": argv, "actualRoot": str(ROOT), "childExitCode": child.returncode, "childSignal": -child.returncode if child.returncode < 0 else None, "waitUsedTimeout": False, "observedChildExit": True, "completedControllerResultSha256": sha(completed) if completed.exists() else None, "scopeProcesses": scopes})
    verify_runtime()
    source_inputs()
    assert child.returncode in {0, 1} and len(scopes) == 1
    return child.returncode


def timeout_evidence(data, elapsed, clock_start, clock_end, baseline):
    contract = json.loads((OUT / "mutator-timeout-contract-2.json").read_text())
    factor = data["timeoutFactor"]
    assert factor == contract["factor"] == 100
    assert data["cliArgv"][data["cliArgv"].index("--timeout-factor") + 1] == contract["factorCliText"]
    clock = time.get_clock_info("monotonic")
    assert clock.monotonic and not clock.adjustable and clock.resolution < 1
    deadline_upper = clock_end + max(2.0, factor * (elapsed / 1_000_000_000 + 1)) + 1
    assert 0 <= clock_start <= clock_end
    assert max(math.ulp(clock_start), math.ulp(clock_end), math.ulp(deadline_upper)) < 1e-6
    seconds = max(0, baseline["controllerElapsedNs"] // 1_000_000_000 - 1)
    minimum = max(contract["minimumSeconds"], seconds * factor)
    assert minimum < 2**53
    lower_bound = max(0, minimum - 1) * 1_000_000_000
    return {"contractSha256": sha(OUT / "mutator-timeout-contract-2.json"), "unit": "integer nanoseconds", "totalCliElapsedNs": elapsed, "baselineControllerElapsedNs": baseline["controllerElapsedNs"], "baselineLowerWholeSecondsAfterSafety": seconds, "actualTimeoutValueLowerWholeSeconds": minimum, "minimumPossibleDeadlineElapsedNs": lower_bound, "mutatorTimeoutCouldNotTrigger": elapsed < lower_bound, "clock": {"implementation": clock.implementation, "resolutionSeconds": clock.resolution, "monotonic": clock.monotonic, "adjustable": clock.adjustable, "outerFloatStart": clock_start, "outerFloatEnd": clock_end, "deadlineFloatUpperBound": deadline_upper, "floatUlpStartSeconds": math.ulp(clock_start), "floatUlpEndSeconds": math.ulp(clock_end), "floatUlpDeadlineUpperSeconds": math.ulp(deadline_upper)}}


def launch_cli():
    assert ROOT == OWNER and not SCOPE.exists()
    data = source_inputs()
    configure_environment()
    verify_runtime()
    backup = OWNER / "target/mutator-backup"
    assert not backup.exists() or not any(path.is_file() for path in backup.rglob("*"))
    SCOPE.mkdir()
    save(SCOPE / "cli-start.json", {"argv": data["cliArgv"], "sourceManifestSha256": sha(OUT / "mutator-inputs-2.json")})
    clock_start = time.monotonic()
    started = time.monotonic_ns()
    result = subprocess.run(data["cliArgv"], cwd=OWNER)
    elapsed = time.monotonic_ns() - started
    clock_end = time.monotonic()
    save(SCOPE / "cli-exit.json", {"argv": data["cliArgv"], "exitCode": result.returncode, "signal": -result.returncode if result.returncode < 0 else None, "observedCliExit": True, "waitUsedTimeout": False, "totalCliElapsedNs": elapsed, "outerFloatStart": clock_start, "outerFloatEnd": clock_end})
    baseline = json.loads((SCOPE / "baseline/result.json").read_text())
    timing = timeout_evidence(data, elapsed, clock_start, clock_end, baseline)
    save(SCOPE / "cli-result.json", {"argv": data["cliArgv"], "exitCode": result.returncode, "signal": -result.returncode if result.returncode < 0 else None, "observedCliExit": True, "waitUsedTimeout": False, "naturalExit": result.returncode >= 0, "expectedStatusCode": result.returncode in {0, 3}, "timing": timing})
    verify_runtime()
    source_inputs()
    assert timing["mutatorTimeoutCouldNotTrigger"]
    worker = json.loads((SCOPE / "mutant/result.json").read_text())
    assert baseline["results"] == [0]
    assert len(worker["results"]) == 1 and set(worker["results"]).issubset({0, 1})
    return result.returncode


def main():
    if sys.argv[1:] == ["cli"]: return launch_cli()
    if sys.argv[1:] == ["observe"]: return observe_measurement(False)
    if sys.argv[1:] == ["observe-restore"]: return observe_measurement(True)
    started = time.monotonic_ns()
    data = source_inputs()
    configure_environment()
    verify_runtime()
    phase, stage = measurement_stage()
    SCOPE.mkdir(exist_ok=True)
    directory = SCOPE / stage
    directory.mkdir()
    save(directory / "source.json", {"actualRoot": str(ROOT), "owner": str(OWNER), "sourceInputs": {name: sha(ROOT / name) for name in data["inputs"]}, "mutatorInputsSha256": sha(CURRENT / "mutator-inputs-2.json")})
    (directory / "run_manager.rs").write_bytes((ROOT / SOURCE).read_bytes())
    return run_scopes(data, phase, directory, prepare_host(stage, data), started)


def failure_stage():
    argument = sys.argv[1] if len(sys.argv) > 1 else ""
    if ROOT != OWNER: return "worker-observer" if argument == "observe" else "worker"
    return {"cli": "cli", "restore": "restore", "observe": "baseline-observer", "observe-restore": "restore-observer"}.get(argument, "baseline")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        SCOPE.mkdir(exist_ok=True)
        path = SCOPE / ("invalid-" + failure_stage() + ".json")
        assert not path.exists(), "preserve prior INVALID"
        save(path, {"state": "INVALID", "root": str(ROOT), "type": type(error).__name__, "message": str(error)})
        raise SystemExit(125)
