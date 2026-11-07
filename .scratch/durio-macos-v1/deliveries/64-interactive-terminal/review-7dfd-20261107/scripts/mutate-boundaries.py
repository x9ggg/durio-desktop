#!/usr/bin/env python3
"""Run semantic mutations one at a time in the assigned isolated worktree."""
import difflib
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
from pathlib import Path

delivery = Path(__file__).resolve().parent.parent
repo = Path.cwd().resolve()
raw = delivery / "raw"
terminal = Path("apps/desktop/src-tauri/src/terminal.rs")
terminals = Path("apps/desktop/src-tauri/src/store/terminals.rs")
services = Path("apps/desktop/src-tauri/src/run_manager/services.rs")


def replace(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected a single mutation anchor: {old!r}")
    return text.replace(old, new)


def stale_rules(text):
    prepared = "let mut prepared = self.prepare(workspace_id, &instance_id)?;"
    text = replace(text, f"            {prepared}\n", "")
    return replace(
        text,
        "        #[cfg(test)]\n        if let Some(reached) = self.before_user_dispatch.get() {",
        f"        {prepared}\n        #[cfg(test)]\n        if let Some(reached) = self.before_user_dispatch.get() {{",
    )


mutants = {
    "stale-rule-snapshot": (terminal, stale_rules, "a terminal handed over a removed grant"),
    "stdin-after-revocation": (
        terminal,
        lambda text: replace(text, "            .filter(|entry| entry.stopping.is_none())\n", ""),
        "new stdin crossed a terminal rule revocation",
    ),
    "current-workspace-at-launch": (
        terminal,
        lambda text: replace(
            text,
            "            let mut prepared = self.prepare(workspace_id, &instance_id)?;",
            "            let workspace_id = &self.current_workspace_id()?;\n"
            "            let mut prepared = self.prepare(workspace_id, &instance_id)?;",
        ),
        "terminal dispatch switched away from its original Workspace",
    ),
    "no-restart-cas": (
        terminals,
        lambda text: replace(
            text,
            "WHERE ?7 IS NULL OR ?7 = (SELECT id FROM terminal_instance WHERE session_id = ?2\n"
            "                                  ORDER BY seq DESC LIMIT 1)",
            "WHERE ?7 IS NULL OR ?7 IS NOT NULL",
        ),
        "two restarts of the same old instance launched more than one replacement",
    ),
    "stop-ignores-owner": (
        terminal,
        lambda text: replace(
            text,
            "            self.run_record(instance_id, run_id).map(|_| ())",
            "            let _ = self.run_record(instance_id, run_id);\n            Ok(())",
        ),
        "old Agent Stop controlled the already kept Job",
    ),
    "exit-is-enough-to-stop": (
        services,
        lambda text: replace(text, "Some(ProcessCollection::Collected { .. })", "_"),
        "Stop falsely reported success for a reported exit with pending collection",
    ),
}


def record_binary(evidence_dir):
    stderr = (evidence_dir / "stderr.txt").read_text()
    executable = re.search(r"Running unittests src/main.rs \((.+)\)", stderr)
    if executable:
        paths = [Path(executable[1]), Path(os.environ["CARGO_TARGET_DIR"]) / "debug/durio-supervisor"]
        with (evidence_dir.parent / "binaries.sha256").open("w") as report:
            for path in paths:
                with path.open("rb") as binary:
                    digest = hashlib.file_digest(binary, "sha256").hexdigest()
                report.write(f"{digest}  {path}\n")


def one(name):
    if shutil.disk_usage(repo).free < 4 * 1024**3:
        raise SystemExit("less than 4 GiB free: no further Rust build started")
    source, modify, message = mutants[name]
    previous = source.read_bytes()
    mutant = modify(previous.decode()).encode()
    target = raw / "mutations" / name
    target.mkdir(parents=True)
    (target / "source.diff").write_text(
        "".join(difflib.unified_diff(previous.decode().splitlines(True), mutant.decode().splitlines(True),
                                     fromfile=f"a/{source}", tofile=f"b/{source}"))
    )
    evidence = target / "evidence"
    try:
        source.write_bytes(mutant)
        with (target / "runner.txt").open("wb") as log:
            run = subprocess.run(["pnpm", "check:evidence", "run", str(delivery / "mutant-plan.json"), str(evidence)],
                                 stdout=log, stderr=subprocess.STDOUT, check=False)
        record_binary(evidence)
    finally:
        source.write_bytes(previous)
    (target / "restored.sha256").write_text(f"{hashlib.sha256(source.read_bytes()).hexdigest()}  {source}\n")
    comparison = target / "comparison.json"
    comparison.write_text(json.dumps({
        "baseline": str(raw / "green/receipt.json"),
        "mutant": str(evidence / "receipt.json"),
        "changedInputs": [str(source)],
        "failureContains": [message],
    }, indent=2) + "\n")
    with (target / "compare.runner.txt").open("wb") as log:
        result = subprocess.run(["pnpm", "check:evidence", "compare", str(comparison), str(target / "report.json")],
                                stdout=log, stderr=subprocess.STDOUT, check=False)
    verdict = json.loads((target / "report.json").read_text())["verdict"]
    print(f"{name}: {verdict} (check exit {run.returncode}; compare exit {result.returncode})", flush=True)
    return result.returncode


if __name__ == "__main__":
    if repo not in delivery.parents or subprocess.check_output(["git", "branch", "--show-current"], text=True).strip() != "codex/p1-review-fix64":
        raise SystemExit("run only in the assigned branch at its worktree root")
    if json.loads((raw / "green/receipt.json").read_text())["verdict"] != "PASS":
        raise SystemExit("a passing exact-source baseline is required")
    if not Path(os.environ["CARGO_TARGET_DIR"]).is_dir():
        raise SystemExit("reuse the assigned existing Rust target")
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    outcomes = [one(name) for name in (sys.argv[1:] or mutants)]
    raise SystemExit(1 if any(outcomes) else 0)
