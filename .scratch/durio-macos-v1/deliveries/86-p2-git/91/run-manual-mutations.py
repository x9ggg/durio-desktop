"""Supplement tool sites with data-flow mutations it does not generate.

The mutator tool runs separately. These candidates cover SQL persistence, failure
fallback and checkpoint selection; each uses its same green baseline and receipts.
"""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import time

root = Path.cwd()
out = Path("/Users/nineofour/Durio-artifacts/p2-git-86/91")
runner = root / ".scratch/durio-macos-v1/deliveries/86-p2-git/91/mutation-runner.py"
baseline = "apps/desktop/src-tauri/src/baseline.rs"
batches = "apps/desktop/src-tauri/src/store/batches.rs"
precheck = "apps/desktop/src-tauri/src/restore/git_precheck.rs"
mutations = [
    ("drop-captured-position", baseline, "            git_capture,", "            git_capture: None,"),
    ("git-read-blocks-capture", baseline, "crate::git_read::capture_head(root).ok().flatten()", 'crate::git_read::capture_head(root).expect("Git capture unavailable")'),
    ("drop-persisted-position", batches,
     'capture\n                .git_capture\n                .as_ref()\n                .map(|git| serde_json::to_string(git).expect("Git 位置可序列化"))',
     "Option::<String>::None"),
    ("invent-legacy-position", "apps/desktop/src-tauri/src/store.rs",
     "ALTER TABLE code_checkpoint ADD COLUMN git_capture TEXT;",
     'ALTER TABLE code_checkpoint ADD COLUMN git_capture TEXT DEFAULT \'{\\"branch\\":\\"invented\\",\\"head\\":null}\';'),
    ("compare-result-not-baseline", precheck, ".checkpoint_git_capture(&batch.baseline_id)",
     ".checkpoint_git_capture(batch.result.as_ref().map(|(id, _)| id.as_str()).unwrap_or(&batch.baseline_id))"),
    ("read-replaced-root", precheck, "    root.open().map_err(|error| error.to_string())?;\n", ""),
    ("hide-git-read-failure", precheck, "Err(detail) => RestoreGitCheck::Unavailable { detail },",
     "Err(_detail) => RestoreGitCheck::Unchanged,"),
]
round_name = sys.argv[1] if len(sys.argv) > 1 else "first"
selected = set(sys.argv[2:])
worker = root / f"target/mutation-workers/manual-91-{round_name}"
worker.mkdir(parents=True)
for entry in root.iterdir():
    if entry.name != "target":
        (worker / entry.name).symlink_to(entry, target_is_directory=entry.is_dir())


def real_parent(path):
    for parent in reversed(path.parents):
        if parent == worker or worker not in parent.parents:
            continue
        if parent.is_symlink():
            original = parent.resolve()
            clone = parent.with_name(parent.name + ".manual-clone")
            subprocess.run(["cp", "-cR", str(original), str(clone)], check=True)
            parent.unlink()
            clone.rename(parent)


results = []
for name, source, before, after in mutations:
    if selected and name not in selected:
        continue
    original = (root / source).read_text()
    count = original.count(before)
    expected = 2 if name == "read-replaced-root" else 1
    assert count == expected, (name, count)
    candidate = original.replace(before, after)
    path = worker / source
    real_parent(path)
    if path.is_symlink():
        path.unlink()
    path.write_text(candidate)
    if shutil.disk_usage(root).free < 4 * 1024 ** 3:
        raise RuntimeError("DISK_BELOW_4_GIB: report to coordinator")
    command = [str(root / "scripts/agent-checks/heavy.sh"), "python3", str(runner), source]
    started = time.time()
    log = out / f"manual-{name}-{round_name}.log"
    try:
        with log.open("x") as stream:
            result = subprocess.run(command, cwd=worker, stdout=stream, stderr=subprocess.STDOUT)
        results.append({"name": name, "source": source, "before": before, "after": after,
            "exit": result.returncode, "started": started, "finished": time.time(), "log": str(log)})
        (out / f"manual-mutation-runs-{round_name}.json").write_text(json.dumps(results, ensure_ascii=False, indent=2) + "\n")
        print(name, result.returncode, log, flush=True)
    finally:
        path.write_text(original)
        os.utime(path, None)
