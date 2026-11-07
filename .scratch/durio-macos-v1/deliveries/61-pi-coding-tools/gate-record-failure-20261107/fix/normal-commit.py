"""Run one ordinary authorized code commit; its existing hook owns the only full pnpm check.

Do not wrap this command in check:evidence: the intended HEAD/index transition is success.
Use only after the coordinator grants the normal-hook Rust window.
"""
import hashlib
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import time

BASE = Path(__file__).resolve().parent
ROOT = next(path for path in BASE.parents if (path / "Cargo.toml").is_file())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def product(path):
    return not path.endswith(".md") and not path.startswith((".scratch/", "docs/", ".metrics/"))


def source_snapshot():
    paths = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
    return {path: sha(ROOT / path) for path in paths if path and product(path) and (ROOT / path).is_file()}


def identity():
    return {
        "head": git("rev-parse", "HEAD"),
        "indexTree": git("write-tree"),
        "status": git("status", "--short"),
        "staged": git("diff", "--cached", "--name-only").splitlines(),
        "source": source_snapshot(),
    }


def main():
    assert len(sys.argv) == 3
    destination = BASE / "checks" / sys.argv[1]
    assert destination.parent == BASE / "checks" and not destination.exists()
    message = Path(sys.argv[2]).resolve()
    assert message.is_file() and message.is_relative_to(BASE)
    assert Path.cwd().resolve() == ROOT
    assert os.environ.get("PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN") == "error"
    assert git("config", "--get", "core.hooksPath") == ".githooks"
    assert not [path for path in git("diff", "--name-only").splitlines() if product(path)]
    assert not [path for path in git("ls-files", "--others", "--exclude-standard").splitlines() if product(path)]
    runpy.run_path(str(BASE / "command.py"), run_name="normal_commit_runtime")["verify_runtime"]()
    before = identity()
    assert before["staged"] and all(product(path) for path in before["staged"])
    destination.mkdir()
    index = Path(git("rev-parse", "--git-path", "index"))
    (destination / "index-before").write_bytes(index.read_bytes())
    before["indexFileSha256"] = sha(destination / "index-before")
    (destination / "before.json").write_text(json.dumps(before, indent=2) + "\n")
    started = time.monotonic_ns()
    with (destination / "stdout.txt").open("xb") as stdout, (destination / "stderr.txt").open("xb") as stderr:
        child = subprocess.Popen(["git", "commit", "--file", str(message)], cwd=ROOT, stdout=stdout, stderr=stderr)
        code = child.wait()
    after = identity()
    (destination / "index-after").write_bytes(index.read_bytes())
    after["indexFileSha256"] = sha(destination / "index-after")
    record = {
        "argv": ["git", "commit", "--file", str(message)],
        "exitCode": code,
        "signal": -code if code < 0 else None,
        "naturalWaitWithoutTimeout": True,
        "elapsedNs": time.monotonic_ns() - started,
        "before": before,
        "after": after,
        "sourceUnchanged": before["source"] == after["source"],
        "stdoutSha256": sha(destination / "stdout.txt"),
        "stderrSha256": sha(destination / "stderr.txt"),
        "messageSha256": sha(message),
        "normalHookOwnsFullCheck": True,
        "manualPreFull": False,
    }
    (destination / "result.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps({key: record[key] for key in ["exitCode", "signal", "sourceUnchanged", "normalHookOwnsFullCheck"]}))
    if code == 0:
        assert before["head"] != after["head"]
        assert before["indexTree"] == git("rev-parse", "HEAD^{tree}")
        assert record["sourceUnchanged"]
        assert not after["staged"]
    return code


if __name__ == "__main__":
    raise SystemExit(main())
