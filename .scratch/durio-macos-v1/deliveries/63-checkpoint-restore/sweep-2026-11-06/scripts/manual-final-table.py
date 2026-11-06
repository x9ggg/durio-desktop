"""单 worker 手工变异：沿用 mutator 位点算法、check:evidence 与只逐 PID TERM 的监督器。"""
import datetime, difflib, hashlib, importlib.util, json, os, re, subprocess, sys, time
from pathlib import Path
from mutator.functions import sites_in_file
W=Path.cwd().resolve()
O=W/'.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
OUT=O/'checks/manual-final-table'
OUT.mkdir(parents=True, exist_ok=True)
os.environ.update(CARGO_TARGET_DIR=str(W/'target'), CARGO_INCREMENTAL='0', MS_ROOT=str(W), MS_LOG=str(OUT/'supervision.jsonl'), MS_MIN_LIMIT='180', MS_LIMIT='900', MS_TIMEOUT_REASON='subsecond Rust test execution still requires incremental compilation; minimum 180s, factor 60, max 900s; compilation/timeout/signals are invalid mutation kills')
# 只装载监督器定义，删除 CLI 入口；它只对捕获归属且身份未变的 PID 发 TERM。
safety=(O/'scripts/safe-mutator.py').read_text().split('runner.CommandRunner.run = safe_run')[0]
exec(compile(safety,str(O/'scripts/safe-mutator.py'),'exec'),globals())
argv=['cargo','test','-p','durio-desktop','--','restore::','review::','--test-threads=1','--color','never','--skip','seed_a_settled_batch_for_a_desktop_check']
base_plan=json.loads((O/'checks/baseline.plan.json').read_text())
plan=dict(base_plan, argv=argv)
plan['expectedTests'] += ['restore::tests::a_read_only_parent_holds_the_whole_batch_before_other_files_are_restored', 'restore::tests::a_successful_rename_write_is_unknown_when_either_path_changes_before_readback']
def invoke(name,phase):
 p=dict(plan,phase=phase)
 pf=OUT/f'{name}.plan.json'; pf.write_text(json.dumps(p,ensure_ascii=False,indent=2)+'\n')
 budget=180 if name=='baseline' else min(max(BASE_SECONDS*60,180),900)
 result=safe_run(None,['pnpm','--silent','check:evidence','run',str(pf),str(OUT/name)],W,budget)
 print(name,result.code,result.output.strip(),flush=True)
 return json.loads((OUT/name/'receipt.json').read_text())
def first_panic(name):
 lines=(OUT/name/'stdout.txt').read_text(errors='replace').splitlines()
 for i,line in enumerate(lines):
  if re.match(r'^---- (.+) stdout ----$',line):
   for j in range(i+1,len(lines)):
    if lines[j].startswith('---- '): break
    if ' panicked at ' in lines[j]:
     for candidate in lines[j+1:]:
      if candidate.strip(): return candidate.strip()[:160]
 return '<no captured panic>'
def compared(name,file):
 cfg={'baseline':str((OUT/'baseline/receipt.json').relative_to(W)),'mutant':str((OUT/name/'receipt.json').relative_to(W)),'changedInputs':[file],'failureContains':[first_panic(name)]}
 cf=OUT/f'{name}.compare.json';cf.write_text(json.dumps(cfg,ensure_ascii=False,indent=2)+'\n')
 r=subprocess.run(['pnpm','--silent','check:evidence','compare',str(cf),str(OUT/f'{name}.report.json')],cwd=W,capture_output=True,text=True)
 print(r.stdout.strip(),flush=True)
for target in ['apps/desktop/src-tauri/src/review.rs','apps/desktop/src-tauri/src/restore.rs','apps/desktop/src-tauri/src/store/restore.rs','apps/desktop/src-tauri/src/host.rs']: os.utime(W/target,None)
start=time.monotonic()
assert invoke('baseline','green')['verdict']=='PASS'
BASE_SECONDS=time.monotonic()-start
(OUT/'budget.json').write_text(json.dumps({'singleWorker':True,'factor':60,'baselineSeconds':BASE_SECONDS,'minimumCompileSeconds':180,'effectiveSeconds':min(max(BASE_SECONDS*60,180),900),'maxSeconds':900,'target':str(W/'target')},indent=2)+'\n')
args=sys.argv[1:]
for a in args:
 file,line,desc,nth=a.split(':');line=int(line);nth=int(nth)
 src=W/file;original=src.read_bytes()
 cands=[s for s in sites_in_file(original.decode(),src,W,file) if s.line==line and s.description==desc]
 site=cands[nth-1]
 name=f'{src.stem}-{line}-{nth}'
 try:
  mutated=original[:site.start]+site.mutant.encode()+original[site.end:]
  src.write_bytes(mutated);os.utime(src,None)
  (OUT/f'{name}.diff.txt').write_text(''.join(difflib.unified_diff(original.decode().splitlines(True),mutated.decode().splitlines(True),fromfile=file,tofile=file,n=2)))
  receipt=invoke(name,'mutant')
 finally:
  src.write_bytes(original);os.utime(src,None)
 assert src.read_bytes()==original
 (OUT/f'{name}.restored-sha256.txt').write_text(hashlib.sha256(original).hexdigest()+'\n')
 compared(name,file)
assert invoke('restored','green')['verdict']=='PASS'
