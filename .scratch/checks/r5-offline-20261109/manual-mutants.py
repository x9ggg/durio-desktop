# Manual mutants for the SQL subquery in SUMMARY_SELECT (the mutator cannot mutate string literals).
import json, os, subprocess, sys, pathlib
root = pathlib.Path(sys.argv[1]); src = root / "apps/desktop/src-tauri/src/store/runs.rs"
D = ".scratch/checks/r5-offline-20261109/m"
orig = src.read_bytes()
mutants = {
 "m1-request-order": ("ORDER BY m.seq DESC, a.attempt_no DESC", "ORDER BY m.seq ASC, a.attempt_no DESC", "the later model request could not connect"),
 "m2-attempt-order": ("ORDER BY m.seq DESC, a.attempt_no DESC", "ORDER BY m.seq DESC, a.attempt_no ASC", "the retry got through"),
 "m3-other-run": ("WHERE m.run_id = r.id ORDER BY", "WHERE 1 ORDER BY", "another run's attempt"),
 "m4-no-attempt": ("LIMIT 1), 0)", "LIMIT 1), 1)", "no attempt yet"),
 "m5-state": ("SELECT a.state = 'upstreamUnreachable' FROM", "SELECT a.state = 'httpError' FROM", "panicked"),
}
lock = "/Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock"
for name,(a,b,diag) in mutants.items():
    text = orig.decode()
    assert text.count(a) == 1, name
    src.write_text(text.replace(a,b)); os.utime(src)
    p = json.load(open(root/D/"baseline-plan.json")); p["phase"]="mutant"
    mp = root/D/f"{name}-plan.json"; json.dump(p, open(mp,"w"), indent=2)
    r = subprocess.run(["lockf",lock,"pnpm","--silent","check:evidence","run",str(mp.relative_to(root)),f"{D}/{name}"],cwd=root,capture_output=True,text=True)
    print(name, r.stdout.strip()[-200:], flush=True)
    src.write_bytes(orig); os.utime(src)
    cmp = {"baseline":f"{D}/baseline/receipt.json","mutant":f"{D}/{name}/receipt.json","changedInputs":["apps/desktop/src-tauri/src/store/runs.rs"],"failureContains":[diag]}
    cp = root/D/f"{name}-compare.json"; json.dump(cmp, open(cp,"w"), indent=2)
    r = subprocess.run(["pnpm","--silent","check:evidence","compare",str(cp.relative_to(root)),f"{D}/{name}-report.json"],cwd=root,capture_output=True,text=True)
    print(name, "compare", r.returncode, (r.stdout+r.stderr).strip()[-300:], flush=True)
assert src.read_bytes()==orig
