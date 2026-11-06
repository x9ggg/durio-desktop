"""Run only this ticket's finite exact tests; no external cleanup or signal recovery."""
import hashlib
import json
import os
from pathlib import Path
import resource
import stat
import subprocess
import sys

OUT = Path(__file__).resolve().parent
ROOT = next(p for p in OUT.parents if (p / "Cargo.toml").is_file())
TARGET = Path("/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop/target")
TESTS = {
    'run_manager::tests::approvals::an_approval_registration_failure_records_its_tool_as_not_started',
    'run_manager::tests::approvals::an_effective_access_read_failure_records_its_tool_as_not_started',
    'run_manager::tests::approvals::a_failed_gap_write_still_records_the_unstarted_approval_call',
    'run_manager::tests::approvals::a_failed_unstarted_result_write_does_not_claim_a_saved_result',
    'run_manager::tests::approvals::when_the_unstarted_result_and_gap_cannot_be_recorded_the_original_approval_failure_remains_visible',
    "run_manager::tests::approvals::measurement_a_stale_approval_record_failure_stops_its_own_run_without_dispatch",
    "run_manager::tests::approvals::measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch",
}

def verify_runtime():
    manifest = json.loads((OUT / "runtime-manifest-20261107-3.json").read_text())
    for relative, expected in manifest["files"].items():
        assert hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() == expected, relative
    for relative, expected in manifest["links"].items():
        assert str((ROOT / relative).resolve()) == expected, relative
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
    assert len(args) == 14 and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] == ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]
    assert Path.cwd().resolve() == ROOT
    verify_runtime()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    process = subprocess.Popen(args, cwd=ROOT)
    print(json.dumps({"fix57_command": "started", "pid": process.pid}), flush=True)
    code = process.wait()
    verify_runtime()
    print(json.dumps({"fix57_command": "complete", "exit_code": code, "external_signals_sent": 0}), flush=True)
    return code

if __name__ == "__main__":
    raise SystemExit(main())
