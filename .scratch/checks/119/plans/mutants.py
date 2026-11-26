import json, os, shutil, subprocess, sys
S = sys.argv[1]
os.chdir("/Users/nineofour/Durio-desktop/.claude/worktrees/impl-119")
F = "apps/desktop/src-tauri/src/verification/outcome.rs"
MUT = [
 ("adjustment", "item.adjustment.as_ref().is_none_or(|a| a.command.is_none())", "true", ["an adjusted command replaces the script"]),
 ("label-filter", '.filter(|s| s.label.starts_with("package.json scripts."))', ".filter(|_| true)", ["pnpm -r test"]),
 ("exit-zero-only", "if let (Some(format), 0) = (expected, exit) {", "if let (Some(format), _) = (expected, exit) {", ["a failing exit still fails without a summary"]),
 ("no-plan-ok", 'None => Err(format!(\n            "{:?} 报告不完整：没有计划行', 'None if true => Ok(found),\n        None => Err(format!(\n            "{:?} 报告不完整：没有计划行', ["tap points without a plan"]),
 ("tap-arm", '"tap" | "tape" => Some(ReportFormat::Tap),', '"tap" => Some(ReportFormat::Tap),', ["tape test/*.js"]),
]
shutil.copy(F, f"{S}/outcome.rs.bak")
for name, old, new, diag in MUT:
    src = open(f"{S}/outcome.rs.bak").read()
    assert src.count(old) == 1, name
    open(F, "w").write(src.replace(old, new))
    out = f".scratch/checks/119/mutant-{name}"
    subprocess.run(["scripts/agent-checks/heavy.sh", "pnpm", "--silent", "check:evidence", "run", f"{S}/plan-mutant.json", out])
    shutil.copy(f"{S}/outcome.rs.bak", F); os.utime(F)
    cmp = {"baseline": ".scratch/checks/119/green-2/receipt.json", "mutant": f"{out}/receipt.json", "changedInputs": [F], "failureContains": diag}
    json.dump(cmp, open(f".scratch/checks/119/mutant-{name}-compare.json", "w"), indent=2)
    r = subprocess.run(["pnpm", "--silent", "check:evidence", "compare", f".scratch/checks/119/mutant-{name}-compare.json", f".scratch/checks/119/mutant-{name}-report.json"], capture_output=True, text=True)
    print(name, r.stdout.strip()[-200:], r.stderr.strip()[-300:])
assert open(F).read() == open(f"{S}/outcome.rs.bak").read()
print("restored")
