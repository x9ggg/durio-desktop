import json, os, subprocess, sys, shutil, pathlib
W='/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop'
C='/private/tmp/claude-501/-Users-nineofour-Durio-desktop/131b8f3e-892b-4120-9b9f-2e61a11ec9be/scratchpad/wt49r2'
D=W+'/.scratch/durio-macos-v1/deliveries/49-open-workspace/review-2'
P=D+'/plans/manual-mutants'; K=D+'/checks/manual-mutants'
def run(plan, out):
    r=subprocess.run(['pnpm','-s','check:evidence','run',f'{P}/{plan}.json',f'{K}/{out}'],cwd=C,capture_output=True,text=True)
    print(out, r.stdout.strip()[-200:], flush=True)
def compare(name, base, changed, contains):
    cfg={"baseline":f"{K}/{base}/receipt.json","mutant":f"{K}/{name}/receipt.json","changedInputs":[changed],"failureContains":contains}
    json.dump(cfg,open(f'{P}/{name}-compare.json','w'),ensure_ascii=False,indent=2)
    r=subprocess.run(['pnpm','-s','check:evidence','compare',f'{P}/{name}-compare.json',f'{K}/{name}-compare.json'],cwd=C,capture_output=True,text=True)
    print(name, 'compare:', r.stdout.strip()[-300:], r.stderr.strip()[-300:], flush=True)
MACOS='crates/platform/src/macos.rs'; WS='apps/desktop/src-tauri/src/workspace.rs'; ST='apps/desktop/src-tauri/src/store.rs'; RM='apps/desktop/src-tauri/src/run_manager.rs'
MUTANTS=[
 # 身份去掉卷：同一挂载路径上的另一个卷又被认成同一个目录（R2），与 diskutil 报告的卷也不符。
 ("mr1-identity-without-volume","volumes",MACOS,"volume: uuid,","volume: [0; 16],",["expected the folder to be unavailable"]),
 # 身份去掉对象编号：同一路径上新建的目录被认成原目录。
 ("mr2-identity-without-object","host",MACOS,"object: metadata.st_ino(),","object: 0,",["expected the folder to be unavailable"]),
 # 任何卷格式都当作编号可靠（exFAT、FAT 不再拒绝）。
 ("mr3-every-file-system-trusted","volumes",MACOS,"if !STABLE_OBJECT_IDS.contains(&file_system.as_str()) {","if false {",["expected the folder not to open"]),
 # 身份重新混入创建时间（R1 回退）：只改时间就被认成另一个目录。
 ("mr4-identity-uses-creation-time","host",MACOS,"object: metadata.st_ino(),","object: metadata.st_ino() ^ metadata.st_birthtime() as u64,",["Replaced"]),
 # 写库前只确认身份、不再读取（R3 回退）。
 ("mr5-save-confirms-identity-only","host",WS,"let empty = usable(root.path(), Some(root.identity)).map_err(directory)?;","still_registered(root.path(), Some(root.identity)).map_err(directory)?;\n        let empty = true;",["expected the folder not to open"]),
 # 迁移 10 按版本 9 的编号补造新列（补造历史）。
 ("mr6-migration-backfills-object","host",ST,"CREATE UNIQUE INDEX workspace_root_object ON workspace (root_path, root_volume, root_object);","CREATE UNIQUE INDEX workspace_root_object ON workspace (root_path, root_volume, root_object);\n    UPDATE workspace SET root_volume = zeroblob(16), root_object = root_inode WHERE root_inode IS NOT NULL;",["what version 9 saw is kept"]),
 # 重开时仍按版本 9 的两列匹配旧记录（静默接回）。
 ("mr7-reopen-matches-version-9-columns","host",ST,"WHERE root_path = ?1 AND root_volume = ?2 AND root_object = ?3\",","WHERE root_path = ?1 AND ((root_volume = ?2 AND root_object = ?3) OR root_inode IS NOT NULL)\",",["a record without its volume is never matched"]),
 # Run 受理不带登记的身份（全部当作无法确认）：只改时间的目录也被拒。
 ("mr8-run-acceptance-without-recorded-identity","host",RM,"match crate::workspace::directory_state(&root, recorded) {","match crate::workspace::directory_state(&root, recorded.and(None)) {",["目录不可用"]),
]
only=sys.argv[1:]
if 'baselines' in only:
    for b in ['host','volumes','platform']: run(f'{b}-baseline', f'{b}-baseline')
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
