#!/usr/bin/env python3
"""票 51：在独立树内保存基线、逐个施加冻结的七处变异并恢复原字节。"""

import difflib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
assert ROOT.parent.name == "durio-p1-fix-51-sweep", ROOT
DELIVERY = ROOT / ".scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/repair-sweep-1"
SERIES = os.environ.get("DURIO_51_CHECK_SERIES", "manual-1")
assert SERIES in ("manual-1", "manual-2"), SERIES
OUT = DELIVERY / "checks" / SERIES
OUT.mkdir(parents=True, exist_ok=True)
ENV = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target"))
ENV["PATH"] = str(Path.home() / ".cargo/bin") + os.pathsep + ENV["PATH"]
ARGV = ["cargo", "test", "-p", "durio-desktop", "--", "editor::", "buffers::", "file_watch::",
        "--test-threads=4", "--color", "never", "--skip", "forced_exit_child_process",
        "--skip", "save_cut_short_child_process", "--skip", "seed_a_current_workspace_for_a_desktop_check"]
INPUTS = ["apps/desktop/src-tauri/src", "crates", "packages/gateway/src", "scripts/fake-upstream",
          "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml"]
RUST = "apps/desktop/src-tauri/src/"
# frozen line, slug, source, exact text, replacement, expected diagnostic (None = unused return)
SITES = [
    (205, "recovery-mixed-eol", RUST + "buffers.rs", "mixed_eol: false,", "mixed_eol: true,",
     "the restored buffer has its selected EOL, not the disk's mixed EOL warning"),
    (289, "save-as-image", RUST + "editor.rs", "self.read_at(root, &real, false)", "self.read_at(root, &real, true)",
     "save as reports the image preview selected by the written bytes"),
    (50, "watch-identity", RUST + "file_watch.rs", "a.workspace_id == workspace_id && a.root == root",
     "a.workspace_id == workspace_id || a.root == root",
     "a new identity at the same path starts a fresh watch and requests resync"),
    (75, "unused-drop-ge", RUST + "store/buffers.rs", "Ok(removed > 0)", "Ok(removed >= 0)", None),
    (75, "unused-drop-one", RUST + "store/buffers.rs", "Ok(removed > 0)", "Ok(removed > 1)", None),
    (88, "draft-path", RUST + "store/buffers.rs", "path: row.get(0)?,", "path: row.get(1)?,",
     "recovery keeps the opened symlink path"),
    (89, "draft-target", RUST + "store/buffers.rs", "target: row.get(1)?,", "target: row.get(0)?,",
     "recovery keeps the original target"),
]
EXTRA_SITES = [
    (50, "watch-identity-ne", RUST + "file_watch.rs", "a.workspace_id == workspace_id && a.root == root",
     "a.workspace_id != workspace_id && a.root == root",
     "a new identity at the same path starts a fresh watch and requests resync"),
    (50, "watch-root-ne", RUST + "file_watch.rs", "a.workspace_id == workspace_id && a.root == root",
     "a.workspace_id == workspace_id && a.root != root",
     "following the same Workspace and root keeps the existing watch"),
]


def write_json(path, value):
    assert not path.exists(), f"preserve existing evidence: {path}"
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def expected_tests():
    suffix = "-final" if sys.argv[1] in ("final", "final-mutants") else ""
    path = OUT / f"tests{suffix}.txt"
    if not path.exists():
        listed = subprocess.run([*ARGV, "--list"], cwd=ROOT, env=ENV, capture_output=True, text=True)
        (OUT / f"list{suffix}.stdout.txt").write_text(listed.stdout)
        (OUT / f"list{suffix}.stderr.txt").write_text(listed.stderr)
        listed.check_returncode()
        names = [line[:-6] for line in listed.stdout.splitlines() if line.endswith(": test")]
        assert names, "no listed tests"
        path.write_text("\n".join(names) + "\n")
    return path.read_text().splitlines()


def run(name, phase):
    path = OUT / f"{name}.plan.json"
    write_json(path, dict(argv=ARGV, parser="cargo", phase=phase, inputs=INPUTS,
                         expectedTests=expected_tests(), timeoutMs=600000,
                         environment="macOS arm64；本树 APFS clone 的热 target，由所有手工对照与后续单 worker 共享；Editor/Buffers/FileWatch 临时合成 HOME、应用数据区与 Workspace；真实 FSEvents；标准受控故障仅作用自身子进程；不启动原生应用、Gateway、真实模型／凭证／签名／TCC"))
    result = subprocess.run(["pnpm", "--silent", "check:evidence", "run", str(path), str(OUT / name)],
                            cwd=ROOT, env=ENV, capture_output=True)
    (OUT / f"{name}.runner.stdout.txt").write_bytes(result.stdout)
    (OUT / f"{name}.runner.stderr.txt").write_bytes(result.stderr)
    receipt = json.loads((OUT / name / "receipt.json").read_text())
    print(name, receipt["verdict"], "exit", result.returncode, flush=True)
    return receipt


if sys.argv[1] in ("baseline", "restored", "final"):
    assert run(sys.argv[1], "green")["verdict"] == "PASS"
elif sys.argv[1] in ("mutants", "final-mutants"):
    final = sys.argv[1] == "final-mutants"
    baseline = "final" if final else "baseline"
    assert json.loads((OUT / baseline / "receipt.json").read_text())["verdict"] == "PASS"
    selected = SITES + EXTRA_SITES if final else SITES
    for line, slug, source, original, replacement, diagnostic in selected:
        if final and not diagnostic:
            continue  # The two unused return-value mutation sites no longer exist.
        name = f"{'final-' if final else ''}mutant-{slug}"
        path = ROOT / source
        before = path.read_bytes()
        text = before.decode()
        assert text.count(original) == 1, (source, original, text.count(original))
        after = text.replace(original, replacement).encode()
        assert not (OUT / name).exists(), name
        write_json(OUT / f"{name}.site.json", dict(source=source, frozenLine=line,
                    before=original, after=replacement, diagnostic=diagnostic))
        try:
            path.write_bytes(after)
            (OUT / f"{name}.diff.txt").write_text("".join(difflib.unified_diff(
                text.splitlines(True), after.decode().splitlines(True), fromfile=source, tofile=source)))
            receipt = run(name, "mutant")
        finally:
            path.write_bytes(before)
            os.utime(path, None)
        assert path.read_bytes() == before
        comparison = dict(baseline=str((OUT / baseline / "receipt.json").relative_to(ROOT)),
                          mutant=str((OUT / name / "receipt.json").relative_to(ROOT)),
                          changedInputs=[source])
        if diagnostic:
            comparison["failureContains"] = [diagnostic]
        compare_path = OUT / f"{name}.compare.json"
        write_json(compare_path, comparison)
        compared = subprocess.run(["pnpm", "--silent", "check:evidence", "compare", str(compare_path),
                                   str(OUT / f"{name}.report.json")], cwd=ROOT, env=ENV, capture_output=True)
        (OUT / f"{name}.compare.stdout.txt").write_bytes(compared.stdout)
        (OUT / f"{name}.compare.stderr.txt").write_bytes(compared.stderr)
        report = json.loads((OUT / f"{name}.report.json").read_text())
        print(name, report["verdict"], flush=True)
        assert report["verdict"] == ("KILLED" if diagnostic else "SURVIVED"), report
else:
    raise SystemExit("usage: manual.py baseline|mutants|restored|final|final-mutants")
