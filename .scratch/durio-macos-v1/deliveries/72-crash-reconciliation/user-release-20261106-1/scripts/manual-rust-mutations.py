#!/usr/bin/env python3
"""Five safe behavior mutations in regular copies, with raw evidence comparison."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
D = ROOT / ".scratch/durio-macos-v1/deliveries/72-crash-reconciliation/user-release-20261106-1"
OUT = D / "checks/manual-rust-mutations-ee478-1"
COPY = ROOT / "target/user-release-rust-mutants-ee478-1"
assert not OUT.exists() and not COPY.exists()
OUT.mkdir()
COPY.mkdir()
for name in ["Cargo.toml", "Cargo.lock"]:
    shutil.copy2(ROOT / name, COPY / name)
shutil.copytree(ROOT / "crates", COPY / "crates")
account = COPY / "account-home"
(account / "Library/Keychains").mkdir(parents=True)
platform = COPY / "crates/platform/src/macos.rs"
platform_original = platform.read_text()
needle = 'account_field(|entry| entry.pw_dir, "主目录")'
assert platform_original.count(needle) == 1
platform.write_text(platform_original.replace(needle, 'Ok(PathBuf::from(' + json.dumps(str(account)) + '))', 1))
(COPY / "apps/desktop").mkdir(parents=True)
shutil.copytree(ROOT / "apps/desktop/src-tauri", COPY / "apps/desktop/src-tauri", ignore=shutil.ignore_patterns("target"))
for name in ["packages", "scripts"]:
    (COPY / name).symlink_to(ROOT / name, target_is_directory=True)
(COPY / "apps/desktop/sidecars").symlink_to(ROOT / "apps/desktop/sidecars", target_is_directory=True)
node = ROOT / "apps/desktop/sidecars/node/bin/node"
names = [
    "run_manager::tests::recovery::user_release::an_unchecked_or_empty_explanation_wrong_run_and_wrong_instance_never_release_the_writer",
    "store::process_release::tests::the_store_transaction_rechecks_run_and_target_and_rolls_back_a_capture_failure",
    "run_manager::tests::recovery::user_release::double_clicks_are_idempotent_and_releasing_one_of_two_objects_keeps_the_other_write_hold",
    "review::tests::a_batch_keeps_its_first_result",
    "run_manager::tests::recovery::user_release::confirmation_is_unavailable_until_its_real_lease_is_acquired_and_an_event_announces_readiness",
]
source_names = ["apps/desktop/src-tauri/src/store/process_release.rs", "apps/desktop/src-tauri/src/run_manager/recovery.rs", "apps/desktop/src-tauri/src/review.rs"]
originals = {name: (ROOT / name).read_bytes() for name in source_names}
plan = {"argv": ["python3", str(D.relative_to(ROOT) / "scripts/rust-mutation-exact.py")], "parser": "cargo", "phase": "green", "inputs": [str(COPY.relative_to(ROOT) / "apps/desktop/src-tauri/src"), str(COPY.relative_to(ROOT) / "crates"), str(COPY.relative_to(ROOT) / "Cargo.toml"), str(COPY.relative_to(ROOT) / "Cargo.lock"), "apps/desktop/src-tauri/src", "crates", "packages/gateway/src", "packages/protocol/src/index.ts", "scripts/fake-upstream", str(D.relative_to(ROOT) / "scripts/rust-mutation-exact.py")], "expectedTests": names, "timeoutMs": 240000, "environment": "regular source copies, safe confirmation/result/readiness conditions only; ordinary dependencies reused 4/0/2; full-name actual --list then --exact per test, actual set equals plan; no actual commands/model/credentials/default data/GUI"}
def evidence(label, phase):
    p = OUT / (label + ".plan.json")
    p.write_text(json.dumps({**plan, "phase": phase}, ensure_ascii=False, indent=2) + "\n")
    result = subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "run", str(p), str(OUT / label)], cwd=ROOT)
    assert result.returncode == 0, (label, result.returncode)
    receipt = OUT / label / "receipt.json"
    recorded = json.loads(receipt.read_text())
    assert recorded["verdict"] == ("PASS" if phase == "green" else "TEST_FAILED"), (label, recorded["verdict"])
    assert set(recorded["tests"]) == set(names), recorded["tests"]
    return receipt
baseline = evidence("baseline", "green")
mutations = [
    ("explicit-stopped-action", source_names[0], "if !request.processes_stopped {", "if request.processes_stopped {", "assertion failed: host.runs.confirm_process_release(&request).is_err()", names[0]),
    ("run-and-target-binding", source_names[0], "item.run_id != request.run_id || item.target != request.target", "item.run_id != request.run_id && item.target != request.target", "called `Result::unwrap_err()` on an `Ok` value", names[1]),
    ("remaining-writer-gate", source_names[0], "if pending_writers(tx, run_id)? {", "if false && pending_writers(tx, run_id)? {", "left: 1", names[2]),
    ("durable-result-idempotence", source_names[2], "if !result_needed(store, batch_id)? {", "if false && !result_needed(store, batch_id)? {", "an already committed result must not be captured or inserted again", names[3]),
    ("real-lease-readiness", source_names[1], "item.can_confirm = item.can_confirm\n                && held", "item.can_confirm = item.can_confirm\n                || held", "a queued recovery without the actual lease must not advertise canConfirm", names[4]),
]
reports = []
try:
    for label, name, before, after, diagnostic, expected in mutations:
        text = originals[name].decode()
        assert text.count(before) == 1, label
        source = COPY / name
        assert not source.is_symlink()
        changed = text.replace(before, after, 1).encode()
        source.write_bytes(changed)
        (OUT / (label + ".rs.snapshot")).write_bytes(changed)
        receipt = evidence(label, "mutant")
        comparison = OUT / (label + ".compare-input.json")
        comparison.write_text(json.dumps({"baseline": str(baseline), "mutant": str(receipt), "changedInputs": [str(source.relative_to(ROOT))], "failureContains": [diagnostic]}, ensure_ascii=False, indent=2) + "\n")
        report = OUT / (label + ".comparison.json")
        compared = subprocess.run([str(node), "scripts/agent-checks/evidence.mjs", "compare", str(comparison), str(report)], cwd=ROOT)
        assert compared.returncode == 0
        result = json.loads(report.read_text())
        assert result["verdict"] == "KILLED" and expected in result["killedBy"], result
        reports.append({"mutation": label, "comparison": str(report), "killedBy": result["killedBy"]})
        source.write_bytes(originals[name])
finally:
    for name, original in originals.items():
        (COPY / name).write_bytes(original)
        assert (ROOT / name).read_bytes() == original
restored = evidence("restored", "green")
(OUT / "restoration.json").write_text(json.dumps({"reports": reports, "restoredReceipt": str(restored), "sourceSha256": {n: hashlib.sha256(b).hexdigest() for n, b in originals.items()}, "productAndCopyRestored": all((ROOT/n).read_bytes() == (COPY/n).read_bytes() == b for n,b in originals.items())}, indent=2) + "\n")
assert len(reports) == 5
