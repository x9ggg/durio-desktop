"""Replay behavioral mutants with the repository's checked evidence runner."""
from pathlib import Path
import json
import subprocess
import sys

artifact = Path(sys.argv[1])
repository = next(parent for parent in Path(__file__).resolve().parents if (parent / "Cargo.toml").is_file())
config = "apps/desktop/src-tauri/src/supervisor/git_environment.rs"
supervisor = "apps/desktop/src-tauri/src/supervisor.rs"
prompt = "packages/gateway/src/piRuns.ts"
cases = [
    ("identity-email", config,
     '    copy_identity(source, &mut target, "user.email")?;\n', "",
     "only the generated minimum is visible"),
    ("credential-helper", config,
     '    target.set_str("credential.helper", "")?;\n', "",
     "only the generated minimum is visible"),
    ("safe-directory", config,
     '    target.set_str("safe.directory", workspace)',
     '    let _ = workspace;\n    Ok(())',
     "only the generated minimum is visible"),
    ("global-hook-leak", config,
     '    copy_identity(source, &mut target, "user.email")?;\n',
     '    copy_identity(source, &mut target, "user.email")?;\n    copy_identity(source, &mut target, "core.hooksPath")?;\n',
     "only the generated minimum is visible"),
    ("system-config", supervisor,
     '("GIT_CONFIG_NOSYSTEM".to_owned(), "1".to_owned())',
     '("GIT_CONFIG_NOSYSTEM".to_owned(), "0".to_owned())',
     "system configuration must be disabled"),
    ("global-config-path", supervisor,
     '("GIT_CONFIG_GLOBAL".to_owned(), text(&git_config))',
     '("GIT_CONFIG_GLOBAL".to_owned(), text(&home.join(".gitconfig")))',
     "generated config is in this execution area"),
    ("prompt-convention", prompt,
     'Unless the user explicitly requests it in this Task, do not commit, switch or create branches, rewrite history, or push.',
     "",
     "actual model system instructions must carry the Task-scoped Git convention"),
    ("invalid-identity", config,
     '        Err(error) => Err(error),',
     '        Err(_) => Ok(()),',
     "invalid global configuration must refuse execution"),
    ("xdg-source", config,
     '    config.add_file(&home.join(".config/git/config"), ConfigLevel::XDG, false)?;\n', "",
     "only the generated minimum is visible"),
    ("global-source", config,
     '    config.add_file(&home.join(".gitconfig"), ConfigLevel::Global, false)?;\n', "",
     "only the generated minimum is visible"),
    ("missing-identity-branch", config,
     'error.code() == ErrorCode::NotFound',
     'error.code() != ErrorCode::NotFound',
     "invalid global configuration must refuse execution"),
]
runner = ["pnpm", "check:evidence"]
baseline = artifact / "mutation-baseline"
subprocess.run(runner + ["run", str(artifact / "plans/final-baseline.json"), str(baseline)], cwd=repository, check=True)
results = []
for name, relative, old, new, diagnostic in cases:
    path = repository / relative
    original = path.read_bytes()
    text = original.decode()
    if text.count(old) != 1:
        raise RuntimeError(f"{name}: expected exactly one mutation target")
    try:
        path.write_text(text.replace(old, new))
        out = artifact / f"mutant-{name}"
        subprocess.run(runner + ["run", str(artifact / "plans/mutant.json"), str(out)], cwd=repository, check=False)
        comparison = artifact / "plans" / f"compare-{name}.json"
        comparison.write_text(json.dumps({
            "baseline": str(baseline / "receipt.json"),
            "mutant": str(out / "receipt.json"),
            "changedInputs": [relative],
            "failureContains": [diagnostic],
        }, indent=2) + "\n")
        report = artifact / f"compare-{name}.json"
        subprocess.run(runner + ["compare", str(comparison), str(report)], cwd=repository, check=False)
        results.append(json.loads(report.read_text()))
    finally:
        path.write_bytes(original)
        path.touch()
(artifact / "mutation-comparisons.json").write_text(json.dumps(results, indent=2) + "\n")
raise SystemExit(0 if all(row["verdict"] == "KILLED" for row in results) else 1)
