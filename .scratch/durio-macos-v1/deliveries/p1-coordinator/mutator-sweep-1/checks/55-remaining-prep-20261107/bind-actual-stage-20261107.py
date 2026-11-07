"""Bind a completed exact stage to v2 audit and actual Cargo test artifact.

Read-only for source, runtime and shared target. APFS-preserve the chosen executable,
dep-info and small compiler fingerprints under the supplied private evidence directory.
This helper never launches Cargo, fixture, signals or cleanup and makes no K conclusion.
"""
import hashlib
import json
from pathlib import Path
import stat
import subprocess
import sys
import time


def sha(path):
    result = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def dump(path, value):
    with path.open("x") as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def main():
    bound, case, stage, group = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3], Path(sys.argv[4]).resolve()
    row = next(item for item in json.loads((bound / "commands.json").read_text())["checks"]
        if item["case"] == case and item["stage"] == stage)
    worker = Path(row["cwd"])
    meta = worker / ".measurement55"
    binding = json.loads((meta / "binding.json").read_text())
    out = group / "artifacts" / (case + "-" + stage)
    out.mkdir(parents=True, exist_ok=False)
    receipt_path = Path(row["output"]) / "receipt.json"
    receipt = json.loads(receipt_path.read_text())
    failures = []
    def require(value, reason):
        if not value:
            failures.append(reason)
    with (out / "audit.stdout").open("xb") as stdout, (out / "audit.stderr").open("xb") as stderr:
        audit = subprocess.run(row["audit"], cwd=worker, stdout=stdout, stderr=stderr)
    audit_path = Path(row["audit"][-1])
    proof = json.loads(audit_path.read_text())
    require(audit.returncode == 0 and proof.get("state") == "RESOURCE_ARTIFACT_VALID", "v2 resource/controller audit is INVALID")
    stdout_path = receipt_path.parent / "stdout.txt"
    records = []
    for line in stdout_path.read_text().splitlines():
        if line.startswith("{"):
            try:
                value = json.loads(line)
            except ValueError:
                continue
            if value.get("reason") == "compiler-artifact" and value.get("target", {}).get("name") == "durio-desktop" and value.get("profile", {}).get("test"):
                records.append(value)
    require(len(records) == 1, "missing or ambiguous actual desktop test compiler artifact")
    executable = None
    preserved = []
    descriptor = records[0] if len(records) == 1 else None
    if descriptor:
        require(descriptor.get("manifest_path") == str(worker / "apps/desktop/src-tauri/Cargo.toml"), "Cargo manifest is not this worker")
        require(descriptor.get("target", {}).get("src_path") == str(worker / "apps/desktop/src-tauri/src/main.rs"), "Cargo source is not this worker")
        require(descriptor.get("target", {}).get("kind") == ["bin"] and descriptor.get("features") == [], "artifact target/features differ from normal finite scope")
        executable = Path(descriptor["executable"])
        require(executable.is_file() and not executable.is_symlink() and executable.resolve() == executable, "actual executable is not a regular bound target path")
        if executable.is_file() and not executable.is_symlink():
            raw = executable.read_bytes()
            for marker in [b"measurement55_fixture_complete: ", b"measurement55_fixture_invalid:"]:
                require(marker in raw, "actual executable lacks fixture marker " + marker.decode())
            for fqn in binding["exact_fqns"].values():
                require(fqn.encode() in raw, "actual executable lacks exact fixture FQN " + fqn)
            require(executable.is_relative_to(Path(binding["target_dir"])), "actual executable is outside the sole target")
            suffix = executable.name.removeprefix("durio_desktop-")
            fingerprint = Path(binding["target_dir"]) / "debug/.fingerprint" / ("durio-desktop-" + suffix)
            dep_info = executable.with_suffix(".d")
            require(dep_info.is_file() and "run_manager/tests/measurement55.rs" in dep_info.read_text(), "compiler dep-info lacks actual measurement fixture")
            for path in [executable, dep_info, *sorted(item for item in fingerprint.iterdir() if item.is_file())]:
                relative = path.relative_to(Path(binding["target_dir"]))
                saved = out / "preserved" / relative
                saved.parent.mkdir(parents=True, exist_ok=True)
                copied = subprocess.run(["/bin/cp", "-c", "-p", str(path), str(saved)], capture_output=True, text=True)
                require(copied.returncode == 0, "APFS preservation failed: " + str(path))
                if copied.returncode == 0:
                    require(sha(path) == sha(saved) and path.stat().st_ino != saved.stat().st_ino, "preserved artifact identity differs")
                    preserved.append({"original": str(path), "saved": str(saved), "sha256": sha(path),
                        "size": path.stat().st_size, "mode": stat.S_IMODE(path.stat().st_mode), "method": "cp -c -p; no fallback"})
    source = json.loads((meta / "source-manifest.json").read_text())
    fixture = "apps/desktop/src-tauri/src/run_manager/tests/measurement55.rs"
    require(receipt["inputs"].get(fixture) == source["after"][fixture]["sha256"] == binding["fixture_module_sha256"], "actual receipt fixture bytes differ from the import-only binding")
    result = {"state": "ACTUAL_STAGE_ARTIFACT_RESOURCE_VALID" if not failures else "INVALID",
        "time": time.time(), "case": case, "stage": stage, "variant": row["variant"],
        "receipt": str(receipt_path), "receipt_sha256": sha(receipt_path), "verdict": receipt["verdict"],
        "resource_audit": str(audit_path), "resource_audit_sha256": sha(audit_path),
        "baseline_usable": proof.get("baseline_usable"), "classification": proof.get("classification"),
        "actual_compiler_artifact": descriptor, "actual_executable_sha256": sha(executable) if executable and executable.is_file() else None,
        "source_pin": binding["source_pin"], "source_manifest_sha256": binding["source_manifest_sha256"],
        "fixture_module_sha256": binding["fixture_module_sha256"], "runtime_manifest_sha256": binding["runtime_manifest_sha256"],
        "binding_sha256": sha(meta / "binding.json"), "authorization_sha256": sha(meta / "runtime-authorization.json"),
        "preserved_artifacts": preserved, "failures": failures, "no_K_conclusion": True}
    dump(out / "stage-binding.json", result)
    print(json.dumps({key: result[key] for key in ["state", "case", "stage", "verdict", "baseline_usable", "classification", "actual_executable_sha256", "failures"]}))
    return 0 if not failures else 1


if __name__ == "__main__":
    sys.exit(main())
