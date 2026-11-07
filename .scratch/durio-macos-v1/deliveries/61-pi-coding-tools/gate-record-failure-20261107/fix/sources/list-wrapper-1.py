"""Run only this ticket's finite exact tests; no external cleanup or signal recovery."""
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import stat
import subprocess
import sys

OUT = Path(__file__).resolve().parent
ROOT = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
TARGET = Path("/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target")
TESTS = {
    "run_manager::tests::files::gate_record_failures::when_the_unsaved_buffer_gate_cannot_be_recorded_the_run_stops_and_nothing_is_written",
    "run_manager::tests::files::gate_record_failures::a_failed_file_gate_with_unwritable_result_and_gap_preserves_the_original_failure",
    "run_manager::tests::files::a_write_over_an_unsaved_buffer_waits_for_the_users_choice_and_the_file_shows_busy_meanwhile",
}

def verify_runtime():
    manifest = json.loads((OUT / "private-runtime-1/binding.json").read_text())
    for relative, expected in manifest["files"].items():
        assert hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() == expected, relative
    for relative, expected in manifest["links"].items():
        assert str((ROOT / relative).resolve()) == expected, relative
    for relative, expected in manifest["metadata"].items():
        assert hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() == expected, relative
    assert os.environ.get("PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN") == "error"
    spec = json.loads((OUT / "temporary-root.json").read_text())
    temporary = Path(spec["path"]); observed = temporary.lstat()
    assert temporary.resolve() == temporary and not stat.S_ISLNK(observed.st_mode)
    assert (observed.st_uid, observed.st_gid, observed.st_dev, observed.st_ino, stat.S_IMODE(observed.st_mode)) == (
        spec["uid"], spec["gid"], spec["device"], spec["inode"], spec["mode"])
    assert spec["uid"] == os.getuid() and spec["mode"] == 0o700
    assert os.environ.get("TMPDIR") == str(temporary) + "/"
    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)
    assert "DURIO_TEST_SUPERVISOR" not in os.environ
    assert "DYLD_INSERT_LIBRARIES" not in os.environ
    return temporary

def main():
    args = sys.argv[1:]
    assert len(args) in {11, 14} and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] in [["--", "--list", "--exact"], ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]]
    assert Path.cwd().resolve() == ROOT
    verify_runtime()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    free = shutil.disk_usage(TARGET).free
    print(json.dumps({"fix61_build_gate": {"freeBytes": free, "minimumBytes": 4 * 1024**3}}), flush=True)
    assert free >= 4 * 1024**3, "command_invalid: coordinator disk gate below4GiB before Cargo"
    process = subprocess.Popen(args, cwd=ROOT)
    print(json.dumps({"fix61_command": "started", "pid": process.pid}), flush=True)
    code = process.wait()
    verify_runtime()
    print(json.dumps({"fix61_command": "complete", "exit_code": code, "external_signals_sent": 0}), flush=True)
    return code

if __name__ == "__main__":
    raise SystemExit(main())
