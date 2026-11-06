"""Finite evidence command for one actual mutator-generated Run-key site.

The CLI owns its overlay; only its input-copy helper materializes source files.
No installation, process enumeration, signal recovery or extra fixture cleanup.
"""
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys

from mutator.workers import _copy_importer

OUT = Path(__file__).resolve().parent
OWNER = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
ROOT = Path.cwd().resolve()
RELATIVE = OUT.relative_to(OWNER)
CURRENT = ROOT / RELATIVE
SCOPE = OUT / "actual-mutator-cli-1"
SOURCE = "apps/desktop/src-tauri/src/run_manager.rs"
TARGET = Path("/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/target")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def source_inputs():
    data = json.loads((OUT / "mutator-inputs.json").read_text())
    assert all(sha(OWNER / name) == expected for name, expected in data["inputs"].items())
    if ROOT != OWNER:
        ROOT.relative_to(OWNER / "target/mutation-workers")
        assert ROOT.name.startswith("worker-") and ROOT.parent.name.startswith("run-")
        for name in [*data["inputs"], str(RELATIVE / "mutator-inputs.json")]:
            _copy_importer(ROOT, OWNER, name)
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
    os.environ["PATH"] = str(OWNER / "apps/desktop/sidecars/node/bin") + os.pathsep + os.environ["PATH"]


def verify_runtime():
    runpy.run_path(str(CURRENT / "command.py"), run_name="actual_mutator_runtime")["verify_runtime"]()
    tools = json.loads((CURRENT / "mutator-tool-runtime-1.json").read_text())
    assert all(sha(Path(name)) == expected for name, expected in tools["files"].items())
    assert all(str(Path(name).resolve()) == expected for name, expected in tools["links"].items())


def freeze_binary(path):
    digest = sha(path)
    archive = SCOPE / "binaries" / (digest + ".gz")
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
    needs_clean = ROOT != OWNER or stage == "restore" or not owned
    save(directory / "before.json", {"root": str(ROOT), "normalOwnedReferenceMatched": owned, "requiresFreshHost": needs_clean, "reason": "worker/restoration CARGO_MANIFEST_DIR changes, or no byte-identical proven owned normal host; invalidate only desktop and preserve every prior host/fingerprint first", **snapshot})
    if needs_clean:
        for name, argv in [("dry-run", ["cargo", "clean", "-p", "durio-desktop", "--dry-run"]), ("clean", ["cargo", "clean", "-p", "durio-desktop"])]:
            result = subprocess.run(argv, cwd=ROOT, capture_output=True)
            (directory / (name + ".stdout.txt")).write_bytes(result.stdout)
            (directory / (name + ".stderr.txt")).write_bytes(result.stderr)
            save(directory / (name + ".result.json"), {"argv": argv, "exitCode": result.returncode})
            assert result.returncode == 0
    return needs_clean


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
    plan["inputs"] = [*data["inputs"], str(RELATIVE / "mutator-inputs.json")]
    plan["environment"] = data["environment"]
    expected = CURRENT / "plans/actual-mutator-cases-1" / destination.parent.name / (scope + ".json")
    assert plan == json.loads(expected.read_text()), "planned exact argv/inputs/environment must remain identical"
    assert not destination.exists()
    spec = destination.parent / (destination.name + ".plan.json")
    save(spec, plan)
    source_inputs()
    verify_runtime()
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


def run_scopes(data, phase, directory, fresh):
    results, binding = [], None
    for scope in data["scopes"]:
        result, binding = exact_run(scope, phase, directory / scope, data, fresh and binding is None, binding)
        results.append(result)
        if result == 125: break
    save(directory / "result.json", {"stage": directory.name, "results": results, "binary": binding, "sourceAndRuntimeVerifiedAfter": True})
    return 125 if 125 in results else (1 if any(results) else 0)


def main():
    data = source_inputs()
    configure_environment()
    verify_runtime()
    phase, stage = measurement_stage()
    SCOPE.mkdir(exist_ok=True)
    directory = SCOPE / stage
    directory.mkdir()
    save(directory / "source.json", {"actualRoot": str(ROOT), "owner": str(OWNER), "sourceInputs": {name: sha(ROOT / name) for name in data["inputs"]}, "mutatorInputsSha256": sha(CURRENT / "mutator-inputs.json")})
    (directory / "run_manager.rs").write_bytes((ROOT / SOURCE).read_bytes())
    return run_scopes(data, phase, directory, prepare_host(stage, data))


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        SCOPE.mkdir(exist_ok=True)
        stage = "worker" if ROOT != OWNER else ("restore" if sys.argv[1:] == ["restore"] else "baseline")
        path = SCOPE / ("invalid-" + stage + ".json")
        assert not path.exists(), "preserve prior INVALID"
        save(path, {"state": "INVALID", "root": str(ROOT), "type": type(error).__name__, "message": str(error)})
        raise SystemExit(125)
