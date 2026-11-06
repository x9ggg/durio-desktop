import difflib
import hashlib
import json
import pathlib
import subprocess


ROOT = pathlib.Path.cwd()
OUT = pathlib.Path(__file__).resolve().parent
SWEEP = ROOT / ".scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06"
TICKET = "07414f612696400e2de56d7e529c9144fa6d4a7f"
INTEGRATION = "d49a88b35402f8fe55654873a58efb5885a90157"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git_bytes(ref, path):
    return subprocess.check_output(["git", "show", f"{ref}:{path}"])


initial = json.loads((OUT / "initial-audit.json").read_text())
preserved = {}
for label in ["prior63", "prior72"]:
    files = initial[label]["files"]
    changed = [entry["path"] for entry in files if sha((ROOT / entry["path"]).read_bytes()) != entry["sha256"]]
    preserved[label] = {"count": len(files), "changed": changed}

old_manifest = json.loads((SWEEP / "original-evidence-manifest.json").read_text())
preserved["original98"] = {
    "count": len(old_manifest),
    "changed": [entry["path"] for entry in old_manifest if sha((ROOT / entry["path"]).read_bytes()) != entry["sha256"]],
}

mapped = []
for entry in json.loads((SWEEP / "checks/site-map-after-probe.json").read_text()):
    old = git_bytes(TICKET, entry["file"]).decode().splitlines(keepends=True)
    new = (ROOT / entry["file"]).read_text().splitlines(keepends=True)
    line = entry["line"] - 1
    candidate = None
    for block in difflib.SequenceMatcher(None, old, new, autojunk=False).get_matching_blocks():
        if block.a <= line < block.a + block.size:
            candidate = block.b + line - block.a
            break
    mapped.append({
        **entry,
        "candidateLine": None if candidate is None else candidate + 1,
        "sameLineBytes": candidate is not None and old[line] == new[candidate],
    })

summary = json.loads((SWEEP / "checks/final-site-summary.json").read_text())
proofs = [row["proof"] for row in summary["rows"] if row["verdict"] == "CANONICAL_KILLED"]
proofs += summary["representativeExtraCanonicals"]
proofs += [str(SWEEP.relative_to(ROOT) / "checks/manual/supervision.jsonl.d/review-499-1.report-tie.json")]
reports = []
for filename in dict.fromkeys(proofs):
    report = json.loads((ROOT / filename).read_text())
    receipt_checks = {}
    receipts = {}
    for kind in ["baseline", "mutant"]:
        ref = report[kind]
        path = pathlib.Path(ref["file"])
        data = path.read_bytes()
        receipt = json.loads(data)
        receipts[kind] = receipt
        receipt_checks[kind] = {
            "receiptShaMatches": sha(data) == ref["sha256"],
            "verdict": receipt["verdict"],
            "artifactsMatch": all(sha((path.parent / artifact).read_bytes()) == expected for artifact, expected in receipt["artifacts"].items()),
        }
    reports.append({
        "report": filename,
        "verdict": report["verdict"],
        "killedBy": report["killedBy"],
        "testStatusMatches": all(receipts["baseline"]["tests"].get(name) == "passed" and receipts["mutant"]["tests"].get(name) == "failed" for name in report["killedBy"]),
        "receipts": receipt_checks,
    })

same_files = {}
for path in ["apps/desktop/src-tauri/src/restore/tests.rs", "apps/desktop/src-tauri/src/review/tests.rs", "apps/desktop/src-tauri/src/store/restore.rs", "apps/desktop/src-tauri/src/host.rs"]:
    same_files[path] = (ROOT / path).read_bytes() == git_bytes(TICKET, path)

integration_files = {}
for path in [".scratch/durio-macos-v1/README.md", ".scratch/durio-macos-v1/SYNC.md", "apps/desktop/src-tauri/src/review.rs", "apps/desktop/src-tauri/src/gateway.rs", "apps/desktop/src-tauri/src/store.rs", "apps/desktop/src-tauri/src/run_manager/tests/recovery.rs"]:
    integration_files[path] = (ROOT / path).read_bytes() == git_bytes(INTEGRATION, path)

source = (ROOT / "apps/desktop/src-tauri/src/store.rs").read_text()
sql = source.split("const MIGRATIONS: &[&str] = &[", 1)[1].split("];", 1)[0].split('", "')
migrations = {"count": len(sql), "ticket75Version": next(i + 1 for i, text in enumerate(sql) if "票 75" in text), "ticket72Version": next(i + 1 for i, text in enumerate(sql) if "票 72" in text)}

result = {
    "ticketReference": TICKET,
    "integrationReference": INTEGRATION,
    "preserved": preserved,
    "siteCount": len(mapped),
    "allMutatedLinesUnchanged": all(row["sameLineBytes"] for row in mapped),
    "sites": mapped,
    "unchangedTicketFiles": same_files,
    "unchangedIntegrationFiles": integration_files,
    "canonicalReports": reports,
    "migrations": migrations,
    "reuseScope": "Historical 67 actual-failure-covered sites and 4 compile INVALIDs retain their verdicts. Seven canonical boundary kills and extra representative comparisons retain original artifacts. Current candidate receives a new 46-test real-entry check and normal full hook; historical pass counts are not the candidate result.",
    "semanticApplicability": "Integration adds persistent unsettled-writer guards before batch result capture/selection; settled synthetic Review/Restore fixtures have no unsettled writer. Existing mutation lines and all relevant version/store fixtures are unchanged. The new Host regression checks Pending refusal and Collected re-admission separately. No original mutant is reapplied.",
}
(OUT / "reuse-audit.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
ok = all(not value["changed"] for value in preserved.values())
ok &= result["allMutatedLinesUnchanged"] and all(same_files.values()) and all(integration_files.values())
ok &= migrations == {"count": 34, "ticket75Version": 33, "ticket72Version": 34}
ok &= all(row["verdict"] == "KILLED" and row["testStatusMatches"] and all(value["receiptShaMatches"] and value["artifactsMatch"] for value in row["receipts"].values()) for row in reports)
print(json.dumps({"pass": ok, "preserved": preserved, "sites": len(mapped), "allMutatedLinesUnchanged": result["allMutatedLinesUnchanged"], "canonicalReports": len(reports), "migrations": migrations}, ensure_ascii=False, indent=2))
raise SystemExit(0 if ok else 1)
