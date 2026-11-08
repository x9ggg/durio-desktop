import json, os, subprocess, sys, pathlib
root = pathlib.Path(sys.argv[1]); src = root / "apps/desktop/src-tauri/src/diagnostics.rs"
orig = src.read_bytes()
mutants = {
 "m1-boundary": ("is_some_and(|(at, _)| at < cutoff)", "is_some_and(|(at, _)| at <= cutoff)", "boundary"),
 "m2-unchanged-rewrite": ("        line.clear();\n    }\n    Ok(false)\n}", "        line.clear();\n    }\n    Ok(true)\n}", "a log without expired records is not rewritten"),
 "m3-mode": ("        .mode(0o600)\n        .custom_flags(libc::O_NOFOLLOW)\n        .open(&staging)", "        .mode(0o644)\n        .custom_flags(libc::O_NOFOLLOW)\n        .open(&staging)", "a rewritten log stays private"),
 "m4-mtime": ("    kept.set_modified(modified)?;\n", "", "undated rows keep the original write time"),
 "m5-stale-staging": ("    ignore_missing(fs::remove_file(&staging))?;\n", "", "File exists"),
}
plan = ".scratch/checks/m/baseline-plan.json"
env = dict(os.environ)
for name,(a,b,diag) in mutants.items():
    text = orig.decode()
    assert text.count(a) == 1, name
    src.write_text(text.replace(a,b)); os.utime(src)
    p = json.load(open(root/plan)); p["phase"]="mutant"
    mp = root/f".scratch/checks/m/{name}-plan.json"; json.dump(p, open(mp,"w"), indent=2)
    r = subprocess.run(["pnpm","--silent","check:evidence","run",str(mp.relative_to(root)),f".scratch/checks/m/{name}"],cwd=root,env=env,capture_output=True,text=True)
    print(name, r.stdout.strip()[-200:], flush=True)
    src.write_bytes(orig); os.utime(src)
    cmp = {"baseline":".scratch/checks/m/baseline/receipt.json","mutant":f".scratch/checks/m/{name}/receipt.json","changedInputs":["apps/desktop/src-tauri/src/diagnostics.rs"],"failureContains":[diag]}
    cp = root/f".scratch/checks/m/{name}-compare.json"; json.dump(cmp, open(cp,"w"), indent=2)
    r = subprocess.run(["pnpm","--silent","check:evidence","compare",str(cp.relative_to(root)),f".scratch/checks/m/{name}-report.json"],cwd=root,capture_output=True,text=True)
    print(name, "compare", r.returncode, (r.stdout+r.stderr).strip()[-300:], flush=True)
assert src.read_bytes()==orig
