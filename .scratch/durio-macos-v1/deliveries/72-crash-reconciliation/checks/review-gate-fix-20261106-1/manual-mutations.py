#!/usr/bin/env python3
"""Compare focused gate mutants in a private regular-file source copy."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[6]
OUT = Path(__file__).resolve().parent
COPY = ROOT / "target/review-gate-manual-copy"
ENGINE = ROOT / "scripts/agent-checks/evidence.mjs"
REVIEW = "apps/desktop/src-tauri/src/review.rs"
RESTORE = "apps/desktop/src-tauri/src/restore.rs"
IGNORED = {".git", "target", ".scratch", ".metrics", "node_modules", "sidecars", "dist", "build", "coverage", ".DS_Store"}


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(name, phase):
    plan = json.loads((OUT / "prior-contracts-green.plan.json").read_text())
    plan["phase"] = phase
    plan["timeoutMs"] = 300000
    plan["environment"] += "; private regular-file source copy; shared ticket target/mutator-target; timeout is not a kill"
    plan_path = OUT / f"{name}.plan.json"
    write_json(plan_path, plan)
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = str(ROOT / "target/mutator-target")
    result = subprocess.run(["node", str(ENGINE), "run", str(plan_path), str(OUT / name)], cwd=COPY, env=env, text=True, capture_output=True)
    (OUT / f"{name}.runner.txt").write_text(result.stdout + result.stderr)
    receipt = json.loads((OUT / name / "receipt.json").read_text())
    print(name, receipt["verdict"], receipt["process"], flush=True)
    return receipt


def main():
    if COPY.exists():
        raise RuntimeError(f"refusing to replace {COPY}")
    shutil.copytree(ROOT, COPY, symlinks=True, ignore=lambda directory, names: {name for name in names if name in IGNORED or name.endswith(".profraw")})
    for directory, subdirs, _files in os.walk(ROOT):
        subdirs[:] = [name for name in subdirs if name not in IGNORED]
        source = Path(directory)
        if (source / "node_modules").is_dir():
            (COPY / source.relative_to(ROOT) / "node_modules").symlink_to(source / "node_modules", target_is_directory=True)
    (COPY / "apps/desktop/sidecars").symlink_to(ROOT / "apps/desktop/sidecars", target_is_directory=True)
    original = {name: (COPY / name).read_text() for name in [REVIEW, RESTORE]}
    hashes = {name: sha(ROOT / name) for name in original}
    write_json(OUT / "manual-copy.json", {"copy": str(COPY), "root": str(ROOT), "sources": hashes, "regularSourceFiles": all(not (COPY / name).is_symlink() for name in original)})
    if run("manual-baseline", "green")["verdict"] != "PASS":
        raise RuntimeError("private baseline failed")
    guard = """    // 历史结果不证明此刻已收束；与结果捕获、重启占用使用同一持久写入者事实。
    if store.batch_has_unsettled_writers(&row.id).map_err(unread)? {
        return Ok(None);
    }
"""
    variants = [
        ("read-guard-removed", REVIEW, guard, "", ["a historical result does not settle a Pending writer or permit Review acceptance"]),
        ("read-guard-inverted", REVIEW, "if store.batch_has_unsettled_writers(&row.id).map_err(unread)?", "if !store.batch_has_unsettled_writers(&row.id).map_err(unread)?", ["tool: the collected writer permits review"]),
        ("restore-panic-restored", RESTORE, """        let Some((changes, _)) = review::batch_changes(&store, row)? else {
            return Ok(Err(RestoreRefusal::NotSettled));
        };
""", """        let (changes, _) = review::batch_changes(&store, row)?.expect("已收束的批次有结果");
""", ["已收束的批次有结果"]),
    ]
    summaries = []
    for name, source, before, after, diagnostic in variants:
        if original[source].count(before) != 1:
            raise RuntimeError(f"non-unique mutation anchor: {name}")
        (COPY / source).write_text(original[source].replace(before, after))
        diff = subprocess.run(["diff", "-u", str(ROOT / source), str(COPY / source)], text=True, capture_output=True)
        (OUT / f"manual-{name}.diff.txt").write_text(diff.stdout)
        try:
            receipt = run(f"manual-{name}", "mutant")
            comparison = {"baseline": str(OUT / "manual-baseline/receipt.json"), "mutant": str(OUT / f"manual-{name}/receipt.json"), "changedInputs": [source], "failureContains": diagnostic}
            compare_plan = OUT / f"compare-{name}.plan.json"
            report = OUT / f"compare-{name}.json"
            write_json(compare_plan, comparison)
            result = subprocess.run(["node", str(ENGINE), "compare", str(compare_plan), str(report)], cwd=ROOT, text=True, capture_output=True)
            (OUT / f"compare-{name}.runner.txt").write_text(result.stdout + result.stderr)
            verdict = json.loads(report.read_text())
            summaries.append({"name": name, "receipt": receipt["verdict"], "comparison": verdict})
            print(name, verdict["verdict"], flush=True)
        finally:
            (COPY / source).write_text(original[source])
            (COPY / source).touch()
    restored = run("manual-restored", "green")
    unchanged = hashes == {name: sha(ROOT / name) for name in original}
    write_json(OUT / "manual-summary.json", {"variants": summaries, "restored": restored["verdict"], "sourceUnchanged": unchanged})
    if restored["verdict"] != "PASS" or not unchanged or any(row["comparison"]["verdict"] != "KILLED" for row in summaries):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
