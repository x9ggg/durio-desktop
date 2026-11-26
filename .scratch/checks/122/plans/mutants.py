import json, subprocess, sys
R="apps/desktop/src-tauri/src/"
M={k:(R+v[0],v[1],v[2],v[3]) for k,v in json.load(open("/private/tmp/claude-501/-Users-nineofour-Durio-desktop--claude-worktrees-impl-122/208cd6ca-e87d-48af-af47-023a4b00747c/scratchpad/mutants.json")).items()}
for name in sys.argv[1:]:
    f,old,new,diag=M[name]
    s=open(f).read(); assert s.count(old)==1,name
    open(f,"w").write(s.replace(old,new))
    try:
        subprocess.run(["pnpm","--silent","check:evidence","run",".scratch/checks/122/plans/mutant.json",f".scratch/checks/122/{name}"])
    finally:
        open(f,"w").write(s)
    assert subprocess.run(["git","diff","--quiet","--",f]).returncode==0
    json.dump({"baseline":".scratch/checks/122/green/receipt.json","mutant":f".scratch/checks/122/{name}/receipt.json","changedInputs":[f],"failureContains":[diag]},open(f".scratch/checks/122/{name}-compare.json","w"),ensure_ascii=False,indent=2)
    r=subprocess.run(["pnpm","--silent","check:evidence","compare",f".scratch/checks/122/{name}-compare.json",f".scratch/checks/122/{name}-report.json"],capture_output=True,text=True)
    print(name, r.returncode, r.stdout[-400:], r.stderr[-400:], flush=True)
