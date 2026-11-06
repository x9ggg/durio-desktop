#!/usr/bin/env python3
"""只在本票树逐项施加手工变异；保存原始回执并始终恢复、touch 源码。"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[5]
DELIVERY = Path(__file__).resolve().parent
HOST = "apps/desktop/src-tauri/src/project_files.rs"
SEARCH = "apps/desktop/src-tauri/src/project_files/search.rs"
MUTANTS = {
    "m1-unnamed": (HOST, "unnamed += 1;", "unnamed += 0;", "unnamed"),
    "m2-sibling-visible": (HOST, "e.depth() > depth ||", "e.depth() >= depth ||", "assertion `left == right` failed"),
    "m3-parent-ignore": (HOST, ".parents(false)", ".parents(true)", "isolated ignore-rule check"),
    "m4-global-ignore": (HOST, ".git_global(false)", ".git_global(true)", "isolated ignore-rule check"),
    "m5-ignore-toggle": (HOST, ".ignore(!include_ignored)", ".ignore(include_ignored)", "assertion `left == right` failed"),
    "m6-exclude-toggle": (HOST, ".git_exclude(!include_ignored)", ".git_exclude(include_ignored)", "assertion `left == right` failed"),
    "m7-exact-file-limit": (HOST, "let truncated = files.len() > limit;", "let truncated = files.len() >= limit;", "quick-open list"),
    "m8-natural-order": (HOST, "if numeric(x) && numeric(y) {", "if numeric(x) || numeric(y) {", "assertion `left == right` failed"),
    "m9-time-equality": (SEARCH, "self.started.elapsed() >= self.limits.time", "self.started.elapsed() > self.limits.time", ""),
    "m10-exact-edit-limit": (SEARCH, "if m.len() > EDIT_BYTES {", "if m.len() >= EDIT_BYTES {", "text at the editable byte limit remains searchable"),
    "m11-prior-killed-visible-and": (HOST, "e.depth() > depth ||", "e.depth() > depth &&", "assertion `left == right` failed"),
}

def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")

def environment():
    home = ROOT / "target/52-sweep-home"
    config = home / ".config"
    config.mkdir(parents=True, exist_ok=True)
    (home / ".gitconfig").write_text("")
    env = os.environ.copy()
    env.update(HOME=str(home), XDG_CONFIG_HOME=str(config),
               GIT_CONFIG_GLOBAL=str(home / ".gitconfig"),
               GIT_CONFIG_SYSTEM="/dev/null", GIT_CONFIG_NOSYSTEM="1",
               CARGO_HOME="/Users/nineofour/.cargo", RUSTUP_HOME="/Users/nineofour/.rustup",
               CARGO_TARGET_DIR=str(ROOT / "target"))
    return env

def run(plan, output, env):
    command = [str(ROOT / "apps/desktop/sidecars/node/bin/node"),
               "scripts/agent-checks/evidence.mjs", "run", str(plan), str(output)]
    result = subprocess.run(command, cwd=ROOT, env=env)
    if not (output / "receipt.json").exists():
        raise RuntimeError(f"runner did not save a receipt: {result.returncode}")
    return json.loads((output / "receipt.json").read_text())

def main():
    stage, *selected = sys.argv[1:]
    if not re.fullmatch(r"[a-z][a-z0-9-]*", stage):
        raise SystemExit("usage: manual.py new-stage-name [mutant-id ...]")
    selected = selected or list(MUTANTS)
    env = environment()
    base = DELIVERY / "checks" / stage
    base.mkdir(parents=True, exist_ok=True)
    tests = re.findall(r"#\[tokio::test\]\nasync fn (\w+)", (ROOT / "apps/desktop/src-tauri/src/project_files/tests.rs").read_text())
    plan = {
        "argv": ["/Users/nineofour/.cargo/bin/cargo", "test", "-p", "durio-desktop", "project_files::", "--", "--color", "never"],
        "parser": "cargo", "phase": "green",
        "inputs": [HOST, SEARCH, "apps/desktop/src-tauri/src/project_files/tests.rs", "apps/desktop/src-tauri/Cargo.toml", "Cargo.toml", "Cargo.lock"],
        "expectedTests": [f"project_files::tests::{name}" for name in tests],
        "timeoutMs": 180000,
        "environment": "macOS arm64；合成 Workspace；HOME/XDG_CONFIG_HOME/GIT_CONFIG_GLOBAL 隔离；GIT_CONFIG_SYSTEM=/dev/null；APFS clone target；无真实凭证／模型"
    }
    baseline = base / "baseline"
    baseline_plan = base / "baseline-plan.json"
    if not baseline.exists():
        write_json(baseline_plan, plan)
        receipt = run(baseline_plan, baseline, env)
        assert receipt["verdict"] == "PASS", receipt["verdict"]
    assert json.loads((baseline / "receipt.json").read_text())["verdict"] == "PASS"
    for name in selected:
        file, old, new, diagnostic = MUTANTS[name]
        path = ROOT / file
        original = path.read_text()
        assert original.count(old) == 1, (name, original.count(old))
        output = base / name
        if output.exists():
            raise RuntimeError(f"preserve existing evidence; choose a new stage directory: {output}")
        mutant_plan = base / f"{name}-plan.json"
        plan["phase"] = "mutant"
        write_json(mutant_plan, plan)
        try:
            path.write_text(original.replace(old, new, 1))
            diff = subprocess.run(["git", "diff", "--", file], cwd=ROOT, capture_output=True, check=True).stdout
            (base / f"{name}.diff").write_bytes(diff)
            run(mutant_plan, output, env)
            comparison = base / f"{name}-compare.json"
            write_json(comparison, {
                "baseline": str(baseline / "receipt.json"),
                "mutant": str(output / "receipt.json"),
                "changedInputs": [file],
                "failureContains": [diagnostic] if diagnostic else [],
            })
            subprocess.run([str(ROOT / "apps/desktop/sidecars/node/bin/node"),
                            "scripts/agent-checks/evidence.mjs", "compare", str(comparison),
                            str(base / f"{name}-report.json")], cwd=ROOT, env=env)
        finally:
            path.write_text(original)
            path.touch()
        print(f"saved {stage}/{name}", flush=True)

if __name__ == "__main__":
    main()
