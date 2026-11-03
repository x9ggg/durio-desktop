import json, os, subprocess, sys, shutil, pathlib
W='/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop'
C='/private/tmp/claude-501/-Users-nineofour-Durio-desktop/fb7477e6-8270-4114-9f1b-c227e31360c5/scratchpad/wt49r1'
D=W+'/.scratch/durio-macos-v1/deliveries/49-open-workspace/review-1'
P=D+'/plans/manual-mutants'; K=D+'/checks/manual-mutants'
def run(plan, out):
    r=subprocess.run(['pnpm','-s','check:evidence','run',f'{P}/{plan}.json',f'{K}/{out}'],cwd=C,capture_output=True,text=True)
    print(out, r.stdout.strip()[-200:], flush=True)
def compare(name, base, changed, contains):
    cfg={"baseline":f"{K}/{base}/receipt.json","mutant":f"{K}/{name}/receipt.json","changedInputs":[changed],"failureContains":contains}
    json.dump(cfg,open(f'{P}/{name}-compare.json','w'),ensure_ascii=False,indent=2)
    r=subprocess.run(['pnpm','-s','check:evidence','compare',f'{P}/{name}-compare.json',f'{K}/{name}-compare.json'],cwd=C,capture_output=True,text=True)
    print(name, 'compare:', r.stdout.strip()[-300:], r.stderr.strip()[-300:], flush=True)
MUTANTS=[
 ("mm1-reuse-by-path-only","rust","apps/desktop/src-tauri/src/store.rs","WHERE root_path = ?1 AND root_inode = ?2 AND root_born_ns = ?3\",\n                params![root.path(), inode, born_ns],","WHERE root_path = ?1 AND ?2 = ?2 AND ?3 = ?3\",\n                params![root.path(), inode, born_ns],",["!reused"]),
 ("mm2-unrecorded-identity-accepted","rust","apps/desktop/src-tauri/src/workspace.rs","None => Err(DirectoryProblem::Unverified),","None => Ok(()),",["Unverified"]),
 ("mm3-no-check-before-save","rust","apps/desktop/src-tauri/src/workspace.rs","still_registered(root.path(), Some(root.identity)).map_err(directory)?;","",["expected the folder not to open"]),
 ("mm4-save-checks-existence-only","rust","apps/desktop/src-tauri/src/workspace.rs","still_registered(root.path(), Some(root.identity)).map_err(directory)?;","resolve(Path::new(root.path())).map_err(directory)?;",["expected the folder not to open","/projects/replaced\""]),
 ("mm5-run-acceptance-ignores-replacement","run","apps/desktop/src-tauri/src/workspace.rs","Some(recorded) if recorded != now => Err(DirectoryProblem::Replaced),","Some(recorded) if recorded != now => Ok(()),",["unwrap_err"]),
 ("mm6-migration-loses-registration-order","rust","apps/desktop/src-tauri/src/store.rs","INSERT INTO workspace (rowid, id, project_id, root_path, registered_at)\n        SELECT old_rowid, id, project_id, root_path, registered_at FROM workspace_v8;","INSERT INTO workspace (id, project_id, root_path, registered_at)\n        SELECT id, project_id, root_path, registered_at FROM workspace_v8 ORDER BY old_rowid DESC;",["most recent first"]),
 ("mm7-identity-without-inode","platform","crates/platform/src/macos.rs","inode: metadata.st_ino(),","inode: 0,",["same creation time, another directory"]),
 ("mm8-identity-without-birth-time","platform","crates/platform/src/macos.rs","born_ns: metadata\n                .st_birthtime()\n                .saturating_mul(1_000_000_000)\n                .saturating_add(metadata.st_birthtime_nsec()),","born_ns: 0,",["another directory"]),
 ("mm9-replaced-explained-as-unverified","ts","apps/desktop/src/workspaceView.ts","'登记的路径上现在是另一个文件夹，原来的文件夹已移走或删除；它不沿用这个 Workspace，重新打开会登记为新的 Workspace。'","'这条记录来自较早的版本，登记时没有保存文件夹身份，无法确认这里仍是原来的文件夹；重新打开会登记为新的 Workspace。'",["另一个文件夹"]),
]
only=sys.argv[1:]
if not only or 'baselines' in only:
    for b in ['rust','run','platform','ts']: run(f'{b}-baseline', f'{b}-baseline')
for name,base,f,old,new,contains in MUTANTS:
    if only and name not in only and 'all' not in only: continue
    src=pathlib.Path(C)/f; s=src.read_text()
    assert s.count(old)==1,(name,'site not unique')
    src.write_text(s.replace(old,new))
    try:
        run(f'{base}-mutant', name)
    finally:
        shutil.copyfile(pathlib.Path(W)/f, src); os.utime(src, None)
    assert src.read_bytes()==(pathlib.Path(W)/f).read_bytes()
    compare(name, f'{base}-baseline', f, contains)
