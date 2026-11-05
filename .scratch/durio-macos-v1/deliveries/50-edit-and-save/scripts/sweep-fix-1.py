#!/Users/nineofour/.local/share/uv/tools/mutator/bin/python
"""票 50：同一 Editor/buffer/watch 范围，未变异基线后逐个复核七个原 SURVIVED。"""
import difflib
import json
import os
from pathlib import Path
import subprocess
import sys

from mutator.functions import sites_in_file

root = Path.cwd().resolve()
assert root.name == "Durio-desktop" and root.parent.name == "durio-p1-fix-50-sweep"
out = root / ".scratch/durio-macos-v1/deliveries/50-edit-and-save/checks/sweep-fix-1"
out.mkdir(parents=True, exist_ok=True)
source = "apps/desktop/src-tauri/src/editor.rs"
env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target/mutator-target"))
env["PATH"] = str(Path.home() / ".cargo/bin") + os.pathsep + env["PATH"]
argv = ["cargo", "test", "-p", "durio-desktop", "--", "editor::", "buffers::", "file_watch::",
        "--test-threads=4", "--color", "never", "--skip", "forced_exit_child_process",
        "--skip", "save_cut_short_child_process", "--skip", "seed_a_current_workspace_for_a_desktop_check"]
inputs = ["apps/desktop/src-tauri/src", "crates", "packages/gateway/src", "scripts/fake-upstream",
          "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml"]
sites = [
    (354, "> -> >=", "expected at-limit.bin to open"),
    (365, "false -> true", "a text save cannot overwrite a file classified as an image"),
    (488, "&& -> ||", "expected text: Image"),
    (526, ">= -> >", "the complete 12-byte WebP header is recognized"),
    (526, "== -> !=", "the complete 12-byte WebP header is recognized"),
    (550, "0 -> 1", "a NUL byte selects the binary information card"),
    (575, "> -> >=", "20 MiB is still editable"),
]
slugs = ["opening-limit", "save-image", "preview-filter", "webp-length", "webp-marker", "nul-byte", "editing-limit"]

def write_json(path, value):
    assert not path.exists(), f"preserve existing evidence: {path}"
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")

def tests():
    path = out / "tests.txt"
    if not path.exists():
        listed = subprocess.run([*argv, "--list"], cwd=root, env=env, check=True, capture_output=True, text=True)
        names = [line[:-6] for line in listed.stdout.splitlines() if line.endswith(": test")]
        assert names, "no listed tests"
        path.write_text("\n".join(names) + "\n")
    return path.read_text().splitlines()

def run(name, phase):
    plan = dict(argv=argv, parser="cargo", phase=phase, inputs=inputs, expectedTests=tests(),
                timeoutMs=2147483647,
                environment="macOS arm64；Node/Pi 随包固定运行时；隔离临时 HOME 与应用数据区；Editor/buffers/file_watch 的合成夹具；共享本票 APFS clone target/mutator-target；不启动原生 app、真实 Gateway、模型、Keychain、签名或 TCC 操作")
    path = out / f"{name}.plan.json"
    write_json(path, plan)
    (out / f"{name}.uptime.txt").write_bytes(subprocess.run(["uptime"], capture_output=True, check=True).stdout)
    result = subprocess.run(["pnpm", "--silent", "check:evidence", "run", str(path), str(out / name)], cwd=root, env=env)
    receipt = json.loads((out / name / "receipt.json").read_text())
    print(name, receipt["verdict"], "exit", result.returncode, flush=True)
    return receipt

if sys.argv[1] in ("baseline", "restored"):
    name = sys.argv[1]
    os.utime(root / source, None)
    receipt = run(name, "green")
    assert receipt["verdict"] == "PASS", receipt["verdict"]
elif sys.argv[1] == "mutants":
    baseline = json.loads((out / "baseline/receipt.json").read_text())
    assert baseline["verdict"] == "PASS"
    original = (root / source).read_bytes()
    candidates = sites_in_file(original.decode(), root / source, root, source)
    for slug, (line, desc, diagnostic) in zip(slugs, sites):
        name = f"mutant-{slug}"
        selected = [site for site in candidates if site.line == line and site.description == desc]
        assert len(selected) == 1, (line, desc, selected)
        site = selected[0]
        mutated = original[:site.start] + site.mutant.encode() + original[site.end:]
        assert not (out / name).exists()
        try:
            (root / source).write_bytes(mutated)
            (out / f"{name}.diff.txt").write_text("".join(difflib.unified_diff(original.decode().splitlines(True), mutated.decode().splitlines(True), fromfile=source, tofile=source)))
            run(name, "mutant")
        finally:
            (root / source).write_bytes(original)
            os.utime(root / source, None)
        assert (root / source).read_bytes() == original
        comparison = dict(baseline=str((out / "baseline/receipt.json").relative_to(root)),
                          mutant=str((out / name / "receipt.json").relative_to(root)),
                          changedInputs=[source], failureContains=[diagnostic])
        path = out / f"{name}.compare.json"
        write_json(path, comparison)
        result = subprocess.run(["pnpm", "--silent", "check:evidence", "compare", str(path), str(out / f"{name}.report.json")], cwd=root, env=env)
        assert result.returncode == 0, f"preserve failed comparison for {name}"
else:
    raise SystemExit("usage: sweep-fix-1.py baseline|mutants|restored")
