"""Fix the single missing fixture import in a new bound; retain the failed group.

No Cargo, fixture, signal, cache cleanup or dependency copy is performed here.
Root explicitly authorized this finite adaptation after bound4 COMPILE_ERROR.
"""
import copy
import difflib
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import time

ARCHIVE = Path(__file__).resolve().parent
OLD = ARCHIVE / "bound-7511556b-4"
NEW = ARCHIVE / "bound-7511556b-5"
FIXTURE = "apps/desktop/src-tauri/src/run_manager/tests/measurement55.rs"
IMPORT = b"use crate::relay::SendSeam;\n"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x") as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def clone_file(source, target):
    assert source.is_file() and not source.is_symlink() and not target.exists()
    target.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/cp", "-c", "-p", str(source), str(target)], check=True)
    assert sha(source) == sha(target)


def controller(meta):
    spec = importlib.util.spec_from_file_location("measurement55_v2", meta / "command.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    previous = json.loads((OLD / "binding.pre-commit.json").read_text())
    worker = Path(previous["worker"])
    parent = worker.parents[2]
    group = parent / ".metrics/measurement55/execution-20261107-2"
    assert not NEW.exists() and not group.exists()
    group.mkdir()
    meta = worker / ".measurement55"
    active = json.loads((meta / "binding.json").read_text())
    assert active["bound"] == str(OLD) and active["runtime_authorized"] is True
    assert controller(meta).verify_static(active)[0] == "baseline"
    old_files = {str(path.relative_to(OLD)): sha(path) for path in OLD.rglob("*") if path.is_file()}
    saved = group / "previous-group1-metadata"
    saved.mkdir()
    for path in meta.iterdir():
        if path.is_file():
            clone_file(path, saved / path.name)
    NEW.mkdir()
    skip = {"binding.pre-commit.json", "runtime-authorization.default.json", "metadata-installation.json",
            "commands.json", "source-manifest.json", "fixture.diff"}
    for path in OLD.rglob("*"):
        relative = path.relative_to(OLD)
        if path.is_file() and relative.parts[0] not in {"runs", "plans", "comparisons"} and str(relative) not in skip:
            clone_file(path, NEW / relative)
    source = json.loads((OLD / "source-manifest.json").read_text())
    raw = (worker / FIXTURE).read_bytes()
    assert sha(worker / FIXTURE) == source["after"][FIXTURE]["sha256"]
    assert IMPORT not in raw and raw.count(b"use super::*;\n") == 1
    changed = raw.replace(b"use super::*;\n", IMPORT + b"use super::*;\n", 1)
    assert changed.replace(IMPORT, b"", 1) == raw
    # The only changed Rust bytes in this adaptation are the explicit import.
    (worker / FIXTURE).write_bytes(changed)
    (NEW / "sources/after" / FIXTURE).write_bytes(changed)
    source["after"][FIXTURE]["sha256"] = sha(worker / FIXTURE)
    dump(NEW / "source-manifest.json", source)
    delta = ""
    for name in source["changed_files"]:
        before = (NEW / "sources/before" / name).read_bytes() if name in source["before"] else b""
        after = (worker / name).read_bytes()
        delta += "".join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
            fromfile="a/" + name if name in source["before"] else "/dev/null", tofile="b/" + name))
    (NEW / "fixture.diff").write_text(delta)
    (NEW / "import-only.diff").write_text("".join(difflib.unified_diff(raw.decode().splitlines(True),
        changed.decode().splitlines(True), fromfile="bound4/" + FIXTURE, tofile="bound5/" + FIXTURE)))
    binding = copy.deepcopy(previous)
    binding.update({"bound": str(NEW), "receipt_head": active["receipt_head"], "inherited_bound": str(OLD),
        "source_manifest_sha256": sha(NEW / "source-manifest.json"), "fixture_sha256": sha(NEW / "fixture.diff"),
        "fixture_module_sha256": sha(worker / FIXTURE), "runtime_authorized": False,
        "sole_rust_lease": None, "compiler_cache_preflight": None,
        "adaptation_note": "Root-authorized missing SendSeam import only after bound4 first COMPILE_ERROR; no business assertion/controller/product/runtime change."})
    authorization = json.loads((OLD / "runtime-authorization.default.json").read_text())
    authorization["source_manifest_sha256"] = binding["source_manifest_sha256"]
    dump(NEW / "binding.pre-commit.json", binding)
    dump(NEW / "runtime-authorization.default.json", authorization)
    commands = json.loads((OLD / "commands.json").read_text())
    def rebind(value):
        if isinstance(value, str):
            return value.replace(str(OLD), str(NEW))
        if isinstance(value, list):
            return [rebind(item) for item in value]
        if isinstance(value, dict):
            return {key: rebind(item) for key, item in value.items()}
        return value
    commands = rebind(commands)
    for path in (OLD / "plans").rglob("*.json"):
        dump(NEW / path.relative_to(OLD), rebind(json.loads(path.read_text())))
    for path in (OLD / "comparisons").glob("*.json"):
        dump(NEW / path.relative_to(OLD), rebind(json.loads(path.read_text())))
    for entry in commands["checks"]:
        Path(entry["output"]).parent.mkdir(parents=True, exist_ok=True)
    dump(NEW / "commands.json", commands)
    updates = {"binding.json": (NEW / "binding.pre-commit.json").read_bytes(),
        "runtime-authorization.json": (NEW / "runtime-authorization.default.json").read_bytes(),
        "source-manifest.json": (NEW / "source-manifest.json").read_bytes()}
    for name, data in updates.items():
        temporary = meta / (name + ".import-new")
        assert not temporary.exists()
        temporary.write_bytes(data)
        os.replace(temporary, meta / name)
    assert controller(meta).verify_static(binding)[0] == "baseline"
    differences = [name for name, expected in source["after"].items()
        if expected != json.loads((OLD / "source-manifest.json").read_text())["after"][name]]
    assert differences == [FIXTURE]
    for name, expected in old_files.items():
        assert sha(OLD / name) == expected, ("old bound4 changed", name)
    dump(NEW / "metadata-installation.json", {"time": time.time(), "old_bound": str(OLD), "new_bound": str(NEW),
        "saved_prior_metadata": str(saved), "old_bound4_files_sha256": old_files,
        "source_files": len(source["after"]), "source_difference": differences,
        "import_only": IMPORT.decode().strip(), "fixture_before_sha256": hashlib.sha256(raw).hexdigest(),
        "fixture_after_sha256": sha(worker / FIXTURE), "source_manifest_sha256": binding["source_manifest_sha256"],
        "fixture_patch_sha256": binding["fixture_sha256"], "unchanged_controller_files": binding["runner_files"],
        "unchanged_runtime_manifest_sha256": binding["runtime_manifest_sha256"],
        "unchanged_target_tokens_and_variants": True, "new_runtime_clone": False,
        "rust_or_fixture_run": False, "shared_target_accessed_by_this_script": False,
        "runtime_authorized": False, "free": shutil.disk_usage(parent).free})
    print(json.dumps({"state": "NEW_IMPORT_ONLY_BOUND_DEFAULT_DENY", "bound": str(NEW),
        "source_manifest_sha256": binding["source_manifest_sha256"],
        "fixture_module_sha256": binding["fixture_module_sha256"], "fixture_patch_sha256": binding["fixture_sha256"]}))


if __name__ == "__main__":
    main()
