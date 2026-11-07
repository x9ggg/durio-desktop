"""Audit actual receipt bytes and captured target/resource facts; do not accept constant-only proof."""
import hashlib
import json
from pathlib import Path
import re
import sys

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def review(folder, expected, failure):
    receipt = json.loads((folder / "receipt.json").read_text())
    stdout = (folder / "stdout.txt").read_text()
    stderr = (folder / "stderr.txt").read_text()
    test, = receipt["plan"]["expectedTests"]
    sections = []
    lines = stdout.splitlines()
    for i, line in enumerate(lines):
        if line != f"---- {test} stdout ----": continue
        end = i + 1
        while end < len(lines) and not re.match(r"^(?:---- .+ stdout ----|failures:|successes:|test result:)", lines[end]): end += 1
        sections.append(lines[i + 1:end])
    captured = sections[0] if len(sections) == 1 else []
    def entries(prefix): return [line[len(prefix):] for line in captured if line.startswith(prefix)]
    complete = entries("file_gate_fixture_complete: ")
    snapshots = [json.loads(line) for line in entries("file_gate_business_snapshot: ")]
    raw = [snap["persisted"] for snap in snapshots]
    visible = [snap["visible"] for snap in snapshots]
    registrations = {}
    for line in entries("measurement_approval_owned_registration: "):
        match = re.fullmatch(r"role=(\w+) pid=(\d+) started_micros=(\d+) group=(\d+)", line)
        if match:
            registrations[(match[1], int(match[2]), int(match[3]))] = int(match[4])
    for line in entries("file_gate_supervisor_registration: "):
        match = re.fullmatch(r"pid=(\d+) started_micros=(\d+) group=(\d+)", line)
        if match:
            registrations[("Supervisor", int(match[1]), int(match[2]))] = int(match[3])
    observations = entries("measurement_approval_owned_observation: ")
    exits = {}
    for role, pid, started in registrations:
        identity = f"role={role} identity=ProcessIdentity {{ pid: {pid}, started_micros: {started} }}"
        matching = [line for line in observations if line.startswith(identity)]
        exits[f"{role}/{pid}/{started}"] = bool(matching) and matching[-1].endswith("process=None")
    roles = {key[0] for key in registrations}
    markers = [json.loads(line) for line in stdout.splitlines() if line.startswith('{"fix61_command":')]
    checks = {
        "artifact_bytes_match": all(sha(folder / name) == value for name, value in receipt["artifacts"].items()),
        "stable_inputs": receipt["inputs"] == receipt["inputsAfter"] and receipt["snapshotError"] is None,
        "one_exact_target": len(sections) == 1 and receipt["tests"] == {test: "failed" if expected == "TEST_FAILED" else "passed"},
        "natural_exit": receipt["process"]["signal"] is None and not receipt["process"]["timedOut"] and receipt["process"]["error"] is None,
        "receipt_verdict": receipt["verdict"] == expected,
        "natural_exit_code": receipt["process"]["exitCode"] == (101 if expected == "TEST_FAILED" else 0),
        "wrapper_complete_without_signals": len(markers) == 2 and markers[0]["fix61_command"] == "started" and markers[-1] == {"fix61_command": "complete", "exit_code": receipt["process"]["exitCode"], "external_signals_sent": 0},
        "actual_terminal_run": len(raw) == 1 and raw[0]["run"]["status"]["state"] not in {"accepted", "running"},
        "actual_owned_identities": roles == {"Gateway", "FakeUpstream", "Supervisor"} and all(pid > 0 and started > 0 and group > 0 for (_, pid, started), group in registrations.items()),
        "actual_owned_exits": bool(exits) and all(exits.values()),
        "one_final_persistent_run": len(raw) == len(visible) == 1 and raw[0]["run"]["id"] == visible[0]["run"]["id"],
        "independent_zero_dispatch": len(raw) == 1 and bool(raw[0]["toolCalls"]) and snapshots[0]["dispatches"] == 0 and all(all(tool.get(key) is None for key in ["supervisorPid", "grant", "processLeader", "collection"]) for tool in raw[0]["toolCalls"]),
        "no_workspace_side_effect": len(snapshots) == 1 and snapshots[0]["disk"] == "DURIO_WORKSPACE_MARKER\n",
        "no_inflight_attempts": len(raw) == 1 and all(attempt["state"] != "inFlight" for request in raw[0]["modelRequests"] for attempt in request["attempts"]),
        "finite_requests": len(snapshots) == 1 and snapshots[0]["requests"] in ([1, 2] if receipt["plan"]["phase"] == "mutant" else [1]),
        "compiled_source_saved": len(entries("file_gate_compiled_manifest_dir: ")) == 1,
        "proof_complete": len(complete) == 1 and all(part in complete[0] for part in ["after_fx_shutdown=true", "all_runs_terminal=true", "no_inflight_attempts=true", "no_terminals=true", "dispatches=0", "extra_pid_cleanup=false"]),
        "proof_precedes_business": len(complete) == len(snapshots) == 1 and next(i for i, line in enumerate(captured) if line.startswith("file_gate_fixture_complete: ")) < next(i for i, line in enumerate(captured) if line.startswith("file_gate_business_snapshot: ")),
        "no_invalid": not any(marker in stdout + stderr for marker in ["fixture_invalid:", "run did not finish:", "command_invalid", "timed_out"]),
    }
    if expected == "TEST_FAILED":
        panic_at = next((i for i, line in enumerate(captured) if line.startswith("thread ") and " panicked at " in line), len(captured))
        checks["same_target_diagnostic"] = bool(failure) and failure in "\n".join(captured[panic_at:])
    state = raw[0]["toolCalls"][0]["state"] if len(raw) == 1 and raw[0]["toolCalls"] else None
    accepted = "PASS" if expected == "PASS" else ("VALID_RED" if receipt["plan"]["phase"] == "red" else "VALID_TEST_FAILURE")
    result = {"decision": accepted if all(checks.values()) else "INVALID", "checks": checks, "receipt_sha256": sha(folder / "receipt.json"), "git": receipt["git"], "test": test, "raw_tool_state": state, "actual_request_counts": [snap["requests"] for snap in snapshots], "owned_registrations": [{"role": role, "pid": pid, "started_micros": started, "group": group} for (role, pid, started), group in registrations.items()], "owned_exits": exits, "complete": complete}
    destination = folder / "review.json"
    assert not destination.exists(), "preserve prior audit"
    destination.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    return result

if __name__ == "__main__":
    result = review(Path(sys.argv[1]), sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    print(json.dumps({k: v for k, v in result.items() if k != "complete"}, ensure_ascii=False))
    raise SystemExit(0 if result["decision"] != "INVALID" else 1)
