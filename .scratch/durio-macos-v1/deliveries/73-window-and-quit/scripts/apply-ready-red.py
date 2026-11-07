#!/usr/bin/env python3
"""Apply the reviewed next test only after both first-stop GREEN receipts pass."""
import datetime
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file())
BASE = Path(__file__).resolve().parents[1]
PREP = BASE / "host-ready-preparation-1"
PRIOR = BASE / "host-first-stop-green-1"
OUT = BASE / "host-ready-red-1"
assert not OUT.exists()
binding = json.loads((PRIOR / "binding.json").read_text())
assert len(sys.argv) == 3, "pass the actual first-stop GREEN and original review-control receipt paths"
expected_tests = {
    "run_manager::tests::recovery::quit::confirming_quit_stops_only_the_old_workspace_instances_and_cancel_keeps_the_host_usable",
    "run_manager::tests::recovery::quit::a_quit_review_covers_real_terminals_in_all_workspaces_and_cancel_does_not_stop_them",
}
observed = set()
for argument in sys.argv[1:]:
    path = Path(argument).resolve()
    receipt = json.loads(path.read_text())
    assert receipt["verdict"] == "PASS" and receipt["process"]["exitCode"] == 0
    assert receipt["inputs"] == receipt["inputsAfter"]
    observed.update(name for name, state in receipt["tests"].items() if state == "passed" and name in expected_tests)
    assert all(receipt["inputs"][name] == entry["sha256"] for name, entry in binding["files"].items())
    for name, expected_sha in receipt["artifacts"].items():
        assert hashlib.sha256((path.parent / name).read_bytes()).hexdigest() == expected_sha

assert observed == expected_tests, "both actual named behavior tests must have passed"

for name, entry in binding["files"].items():
    assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == entry["sha256"], name
prep = json.loads((PREP / "binding.json").read_text())
test = ROOT / prep["baseTestFile"]
assert hashlib.sha256(test.read_bytes()).hexdigest() == prep["baseTestSha256"]
proposed = (PREP / "proposed-test.rs").read_bytes()
assert hashlib.sha256(proposed).hexdigest() == prep["proposedTestSha256"]
OUT.mkdir()
shutil.copy2(test, OUT / "before-test.rs")
test.write_bytes(proposed)
subprocess.run(["/Users/nineofour/.cargo/bin/rustfmt", "--edition", "2024", "--config", "skip_children=true", str(test)], check=True)
files = {}
for name in binding["files"]:
    source = ROOT / name
    destination = OUT / "source" / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, destination)
    assert source.read_bytes() == destination.read_bytes()
    files[name] = {"sha256": hashlib.sha256(source.read_bytes()).hexdigest(), "bytes": source.stat().st_size, "mode": source.stat().st_mode & 0o777}
(OUT / "plans").mkdir()
plan = json.loads((PRIOR / "plans/first-stop-green.json").read_text())
old_test = plan["expectedTests"][0]
plan["argv"][plan["argv"].index(old_test)] = prep["test"]
plan["expectedTests"] = [prep["test"]]
plan["phase"] = "red"
plan["environment"] = "normal platform, same fixed Node/error/jobs2/incremental0/threads1; actual Host+self_check+Gateway+finite Pipes with explicit own TempDir account-home/Keychains/tools/workspace; approved in-memory localhost TLS client only, no real credentials/defaults/provider/signing/TCC. First-stop minimum has passed, Ready production still unimplemented. At confirm return require actual ended+Collected and Ready, keep admission closed and same control plane/nonempty marker. Normal go/collection/Host.shutdown and captured pid+started_micros absence precede business assertions; expiry91 is fixture invalid, no Fx backstop/PID group cleanup/helper override."
(OUT / "plans/ready-red.json").write_text(json.dumps(plan, indent=2) + "\n")
listing = {**plan, "argv": list(plan["argv"]), "phase": "check", "parser": "command"}
listing.pop("expectedTests")
listing["argv"].insert(listing["argv"].index("--exact") + 1, "--list")
listing["argv"].insert(listing["argv"].index("durio-desktop") + 1, "--message-format=json")
(OUT / "plans/ready-list.json").write_text(json.dumps(listing, indent=2) + "\n")
(OUT / "binding.json").write_text(json.dumps({"at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "files": files, "fixedNode": binding["fixedNode"], "previousGreenReceipts": sys.argv[1:], "newTest": prep["test"], "changedFromFirstStopGreen": [name for name, entry in files.items() if entry["sha256"] != binding["files"][name]["sha256"]], "qualification": "only reviewed next real test applied after both prior GREEN; new169 inputs frozen before new RED; no Ready implementation/Cargo/test/native run by this preparation"}, indent=2) + "\n")
print(json.dumps({"sourceFiles": len(files), "bindingSha256": hashlib.sha256((OUT / "binding.json").read_bytes()).hexdigest(), "test": prep["test"]}, indent=2))
