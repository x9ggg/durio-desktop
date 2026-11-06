"""只准备确切私有短 TMP 根与新 harness；不编译、不运行 baseline 或 mutant。"""
import ast
import datetime
import hashlib
import json
import os
from pathlib import Path
import runpy
import stat
import subprocess
import tempfile

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/ordinary-turn-pilot-65935"
F = json.loads((O / "source-manifest.json").read_text())
WORKER = Path(F["worker"])
LOCAL = WORKER / ".measurement-ordinary"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    assert not path.exists(), path
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def once(source, before, after):
    assert source.count(before) == 1, before
    return source.replace(before, after, 1)


assert subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == F["candidate"]
assert not (O / "ready-shorttmp.json").exists()
preserved = json.loads((O / "long-material-preservation.json").read_text())
assert all(sha((O / file).read_bytes()) == digest for file, digest in preserved["files"].items())
assert sha((LOCAL / "command.py").read_bytes()) == preserved["old_wrapper_in_worker_sha256"]
assert all(sha((W / file).read_bytes()) == digest for file, digest in F["root_files"].items())
assert all(sha((WORKER / file).read_bytes()) == digest for file, digest in F["worker_files"].items())
assert all(sha((WORKER / file).read_bytes()) == digest for file, digest in F["added_helper"].items())

identity_path = O / "short-tmp-identity.json"
assert not identity_path.exists(), "reuse the recorded exact root after any partial failure; never create a second root"
short = Path(tempfile.mkdtemp(prefix="d15-", dir="/private/tmp"))
info = short.lstat()
assert not stat.S_ISLNK(info.st_mode) and stat.S_ISDIR(info.st_mode)
assert info.st_uid == os.getuid() and stat.S_IMODE(info.st_mode) == 0o700
assert short.resolve(strict=True) == short
identity = {
    "actual_path": str(short), "owner_uid": info.st_uid, "owner_gid": info.st_gid,
    "device": info.st_dev, "inode": info.st_ino, "mode": stat.S_IMODE(info.st_mode),
    "is_symlink": False, "created_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "created_by_pid": os.getpid(), "ownership": "created uniquely by this preparation via tempfile.mkdtemp; not an alias or borrowed directory",
}
dump(identity_path, identity)
dump(LOCAL / "short-tmp-identity.json", identity)

# 固定锁中的 tempfile 3.27.0：默认 .tmp + 六个 Rust char + 空后缀。
# 每个 char 最多四个 UTF-8 字节，采用比实际 alphanumeric ASCII 更保守的上界。
registry = Path("/Users/nineofour/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tempfile-3.27.0/src")
lib = (registry / "lib.rs").read_text()
util = (registry / "util.rs").read_text()
assert 'const NUM_RAND_CHARS: usize = 6;' in lib
assert 'prefix: OsStr::new(".tmp")' in lib and 'suffix: OsStr::new("")' in lib
assert 'let mut char_buf = [0u8; 4];' in util
assert 'c.encode_utf8(&mut char_buf)' in util
assert 'self.tempdir_in(env::temp_dir())' in lib
data_area = (WORKER / "apps/desktop/src-tauri/src/data_area.rs").read_text()
gateway = (WORKER / "apps/desktop/src-tauri/src/gateway.rs").read_text()
supervisor = (WORKER / "apps/desktop/src-tauri/src/supervisor.rs").read_text()
fixture = (WORKER / "apps/desktop/src-tauri/src/run_manager/tests.rs").read_text()
assert 'self.root.join("run")' in data_area
assert 'run_dir.join("gateway.sock")' in gateway
assert 'run_dir.join("supervisor.sock")' in supervisor
assert 'let data = tempfile::tempdir().unwrap();' in fixture
name_bound = len(".tmp".encode()) + 6 * 4
lengths = []
for component in ["supervisor.sock", "gateway.sock"]:
    suffix = "/run/" + component
    worst = len(str(short).encode()) + 1 + name_bound + len(suffix.encode())
    assert worst < 104, (component, worst)
    lengths.append({
        "socket": component, "actual_join": "AppDataArea.root / run / " + component,
        "private_root_utf8_bytes": len(str(short).encode()), "tempfile_component_max_utf8_bytes": name_bound,
        "worst_utf8_bytes": worst, "strict_required_bound": 104,
        "ascii_example": str(short / ".tmpXXXXXX" / "run" / component),
        "ascii_example_utf8_bytes": len(str(short / ".tmpXXXXXX" / "run" / component).encode()),
    })
dump(O / "socket-length-shorttmp.json", {
    "method": "static string concatenation from actual socket sources; no socket bind or child process",
    "tempfile_version": "3.27.0", "bound": "default prefix 4 bytes + 6 chars * at most 4 UTF-8 bytes + empty suffix",
    "sources_sha256": {str(path): sha(path.read_bytes()) for path in [registry / "lib.rs", registry / "util.rs", WORKER / "apps/desktop/src-tauri/src/data_area.rs", WORKER / "apps/desktop/src-tauri/src/gateway.rs", WORKER / "apps/desktop/src-tauri/src/supervisor.rs"]},
    "lengths": lengths,
})

command = (O / "command.py").read_text()
command = once(command, "import signal\n", "import signal\nimport stat\n")
command = once(command, 'TARGET = ROOT.parents[1] / "mutator-target"\n', 'TARGET = ROOT.parents[1] / "mutator-target"\nSHORT_TMP = Path(' + repr(str(short)) + ')\n')
old_allowed = "    return p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents\n"
new_allowed = """    if p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents:
        return True
    if p == SHORT_TMP or SHORT_TMP in p.parents:
        return private_tmp_matches()
    return False
"""
command = once(command, old_allowed, new_allowed)
identity_check = '''def private_tmp_matches():
    spec = json.loads((ROOT / ".measurement-ordinary/short-tmp-identity.json").read_text())
    try:
        current = SHORT_TMP.lstat()
        valid = (
            spec["actual_path"] == str(SHORT_TMP)
            and str(SHORT_TMP.resolve(strict=True)) == str(SHORT_TMP)
            and not stat.S_ISLNK(current.st_mode)
            and stat.S_ISDIR(current.st_mode)
            and current.st_uid == os.getuid() == spec["owner_uid"]
            and current.st_gid == spec["owner_gid"]
            and current.st_dev == spec["device"]
            and current.st_ino == spec["inode"]
            and stat.S_IMODE(current.st_mode) == 0o700 == spec["mode"]
        )
    except OSError as error:
        emit("private_tmp_invalid", path=str(SHORT_TMP), error=str(error))
        return False
    if not valid:
        emit("private_tmp_invalid", path=str(SHORT_TMP), reason="owner/inode/device/mode/path changed")
    return valid


'''
command = once(command, "def runtime_matches():\n", identity_check + "def runtime_matches():\n    if not private_tmp_matches():\n        return False\n")
command = once(command, '    assert os.environ.get("TMPDIR") == str(ROOT / ".measurement-ordinary/tmp") + "/"\n', '    assert os.environ.get("TMPDIR") == str(SHORT_TMP) + "/"\n')
ast.parse(command)
assert "SIGKILL" not in command and "killpg(" not in command
assert command.count("os.kill(") == 1 and "os.kill(prior[\"pid\"], signal.SIGTERM)" in command
(O / "command-shorttmp.py").write_text(command)
(LOCAL / "command-shorttmp.py").write_text(command)

environment = json.loads((O / "environment.json").read_text())
environment["TMPDIR"] = str(short) + "/"
dump(O / "environment-shorttmp.json", environment)
for phase, file in [("green", "baseline-shorttmp.plan.json"), ("mutant", "mutant-shorttmp.plan.json")]:
    plan = json.loads((O / ("baseline.plan.json" if phase == "green" else "mutant.plan.json")).read_text())
    plan["argv"][1] = str(LOCAL / "command-shorttmp.py")
    plan["inputs"] = [".measurement-ordinary/command-shorttmp.py" if path == ".measurement-ordinary/command.py" else path for path in plan["inputs"]]
    plan["inputs"].append(".measurement-ordinary/short-tmp-identity.json")
    plan["environment"] = plan["environment"].replace("TMPDIR固定本worker", "TMPDIR固定本次唯一0700私有短根" + str(short))
    dump(O / file, plan)

run_root = O / "runs/shorttmp"
run_root.mkdir()
driver = json.loads((O / "baseline-command.json").read_text())
driver["argv"][3] = str(O / "baseline-shorttmp.plan.json")
driver["argv"][4] = str(run_root / "baseline")
driver["environment_file"] = str(O / "environment-shorttmp.json")
driver["required_run_parent"] = str(run_root)
driver["private_tmp_identity_file"] = str(identity_path)
driver["runtime_authorized"] = False
dump(O / "baseline-command-shorttmp.json", driver)
comparison_dir = O / "comparisons-shorttmp"
comparison_dir.mkdir()
for path in (O / "comparisons").glob("*.json"):
    comparison = json.loads(path.read_text())
    comparison["baseline"] = str(run_root / "baseline/receipt.json")
    comparison["mutant"] = str(run_root / path.stem / "receipt.json")
    dump(comparison_dir / path.name, comparison)

# 只校验 Python 路径谓词和本次目录身份；不调用 main、snapshot、cargo、ps 或任何 signal。
module = runpy.run_path(str(LOCAL / "command-shorttmp.py"), run_name="short_tmp_path_validation")
assert module["private_tmp_matches"]()
allow = module["inside_allowed"]
cases = {
    str(short): True,
    str(short / "child"): True,
    str(short) + "-sibling/child": False,
    "/private/tmp": False,
    "/private/tmp/unrelated-pilot/child": False,
    str(WORKER): True,
    str(W / "target/mutator-target"): True,
}
for path, expected in cases.items():
    assert allow(path) is expected, (path, expected)
assert all(sha((O / file).read_bytes()) == digest for file, digest in preserved["files"].items())
assert sha((LOCAL / "command.py").read_bytes()) == preserved["old_wrapper_in_worker_sha256"]
assert all(sha((W / file).read_bytes()) == digest for file, digest in F["root_files"].items())
assert all(sha((WORKER / file).read_bytes()) == digest for file, digest in F["worker_files"].items())
assert all(sha((WORKER / file).read_bytes()) == digest for file, digest in F["added_helper"].items())
assert all(sha(Path(path).read_bytes()) == digest for path, digest in json.loads((O / "runtime-manifest.json").read_text())["files"].items())
dump(O / "ready-shorttmp.json", {
    "head": F["candidate"], "private_root_identity": identity, "path_boundary_cases": cases,
    "socket_lengths": lengths, "old_material_file_count_preserved": len(preserved["files"]),
    "old_source_fixture_runtime_unchanged": True, "old_long_baseline_preserved_as_INVALID": True,
    "new_wrapper_sha256": sha(command.encode()), "new_identity_sha256": sha(identity_path.read_bytes()),
    "new_environment_sha256": sha((O / "environment-shorttmp.json").read_bytes()),
    "new_baseline_plan_sha256": sha((O / "baseline-shorttmp.plan.json").read_bytes()),
    "new_driver_sha256": sha((O / "baseline-command-shorttmp.json").read_bytes()),
    "python_AST": "PASS", "python_path_validation_only": True, "new_baseline_authorized": False,
    "rust_compiles": 0, "new_runtime_tests": 0, "new_baselines": 0, "mutants_run": 0,
})
print(json.dumps({"private_root": str(short), "owner_uid": info.st_uid, "inode": info.st_ino, "mode": oct(stat.S_IMODE(info.st_mode)), "worst_socket_utf8_bytes": {item["socket"]: item["worst_utf8_bytes"] for item in lengths}, "new_wrapper_sha256": sha(command.encode()), "old_files_preserved": len(preserved["files"]), "new_baselines": 0}, ensure_ascii=False))
