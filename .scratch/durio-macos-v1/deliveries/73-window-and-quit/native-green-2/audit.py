#!/usr/bin/env python3
"""Audit fixed native73 observations. No App, default data, or UI is queried."""
import json
from pathlib import Path
from prepare import HERE, sha, write

CHECKS = HERE.parent / "checks"
CLEAN, ACTIVE, REOPEN = [CHECKS / f"native-green-{name}-1" for name in ("clean", "active", "reopen")]
def read(root, name):
    return json.loads((root / name).read_text())
def requests(result):
    assert result["fake"]["status"] == 200
    return json.loads(result["fake"]["body"])
def shutdown(root):
    return [item for item in (json.loads(line) for line in (root / "logs/host.log").read_text().splitlines())
            if item.get("event") == "shutdown"][-1]
def by_id(result, table):
    return {row["id"]: row for row in result["store"][table]}

pid = {}
for root in (CLEAN, ACTIVE, REOPEN):
    exit = read(root, "exit.json")
    controller = read(root, "controller.json")
    pid[root.name] = exit["pid"]
    assert exit["status"] == 0 and exit["naturalWaitReap"] and exit["appSignalsSentByController"] == []
    assert exit["pid"] == controller["pid"] and controller["identifier"] == "app.durio.t73q2"
    assert read(root, "marker.after.json")["enabled"] is False
    assert "refused before app exec" in (root / "disabled-entry.stderr.txt").read_text()
    assert read(root, "upstream-exit.json")["status"] == 0
    assert not any(p["image"] for p in read(root, "observed-owned.json")["afterExit"])

latest = read(CLEAN, "cmdq-latest-live.json")
menu = read(CLEAN, "native-menu-keeps-owned-app.json")
clean = read(CLEAN, "post-state-before-fixture-close.json")
assert latest["owner"]["pid"] == menu["owner"]["pid"] == pid[CLEAN.name]
assert latest["files"]["exit-first.txt"] == "native73 disk-first baseline\n"
assert len(latest["store"]["buffer_draft"]) == 2
assert clean["files"] == {"exit-first.txt": "NATIVE73-LATEST-quick-save", "exit-discard.txt": "native73 disk-discard baseline\n"}
assert clean["exitMarker"] == "" and shutdown(CLEAN)["problems"] == [] and not shutdown(CLEAN)["forced"]

live = read(ACTIVE, "active-before-hide.json")
holding = [read(ACTIVE, x + ".json") for x in ("cmdw-still-same-live-activities", "active-review-before-cancel", "active-after-review-cancel")]
pending = read(ACTIVE, "active-after-confirm-kept-live.json")
forced = read(ACTIVE, "post-state-before-fixture-close.json")
tables = ("run", "terminal_instance", "background_job", "attempt", "tool_call")
for current in (live, *holding):
    assert current["owner"] == live["owner"]
    assert current["service"] == {"status": 200, "body": "ok"}
    assert len(requests(current)) == 2 and all(r["authOk"] for r in requests(current))
    assert all(by_id(current, name).keys() == by_id(live, name).keys() for name in tables)
    assert current["store"]["run"][0]["status"] == "running"
    assert current["store"]["run"][0]["stop_requested_at"] is None
    assert all(x["stop_requested_at"] is None and x["ended_at"] is None for x in current["store"]["terminal_instance"])
assert pending["owner"] == live["owner"] and pending["store"]["run"][0]["status"] == "aborted"
assert pending["store"]["run"][0]["stop_requested_at"] is not None
assert {x["exit_code"] for x in pending["store"]["terminal_instance"]} == {7, 8}
assert all(x["stop_requested_at"] and json.loads(x["collection"]) == {"state": "collected", "forced": False}
           for x in pending["store"]["terminal_instance"])
assert "failure" in pending["service"]
assert len(requests(forced)) == 2 and forced["exitMarker"] == str(pid[ACTIVE.name])
outcome = shutdown(ACTIVE)
assert outcome["forced"] and outcome["problems"]
held = next(a for a in pending["store"]["attempt"] if a["state"] == "inFlight")
assert held["sent_at"] is not None and held["response_blob"] is None
assert len(pending["store"]["buffer_draft"]) == 0
assert "workspace/terminal-said" in read(ACTIVE, "post-snapshot.json")
assert any(resource["id"] == held["id"] for resource in outcome["quit"]["resources"])

new = read(REOPEN, "reopened-abnormal-no-replay.json")
finder = read(REOPEN, "after-finder-reopen.json")
assert new["owner"] == finder["owner"] and new["owner"]["pid"] != live["owner"]["pid"]
assert all(by_id(new, name).keys() == by_id(pending, name).keys() for name in tables)
assert not requests(new) and not requests(finder) and "failure" in new["service"]
same = by_id(new, "attempt")[held["id"]]
assert same["state"] == "inFlight" and same["abandoned_at"] and same["response_blob"] is None
assert same["sent_at"] == held["sent_at"] and same["request_blob"] == held["request_blob"]
assert shutdown(REOPEN)["forced"]
# Use the live read-only WAL view for the DB assertions. The immutable post-exit snapshot can omit WAL tables.
files = {str(p.relative_to(HERE.parent)): sha(p) for root in (CLEAN, ACTIVE, REOPEN) for p in root.rglob("*") if p.is_file()}
write(HERE / "observation-audit.json", {"appPids": pid, "boundRun": live["store"]["run"][0]["id"], "heldAttempt": held["id"],
      "backgroundJob": live["store"]["background_job"][0]["id"],
      "terminalInstances": list(by_id(live, "terminal_instance")), "nativeControllerChecksPassed": True,
      "noDockClaim": "Finder exact-bundle Open kept same PID; no proven Dock selection or Dock Quit.",
      "firstObservationInvalid": "cmdq-keeps-owned-app.json partial SQLite BLOB encoding error; kept, not read as JSON.",
      "dbView": "live read-only WAL-aware SQLite only for DB assertions; post-exit immutable view not used for row verdict",
      "rawSha256": files})
print("native controller audit: clean, active force, same-area restart, actual retained records verified")
