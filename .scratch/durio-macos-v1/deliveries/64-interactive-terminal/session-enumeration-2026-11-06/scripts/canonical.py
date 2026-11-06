"""单一精确变异的标准证据与比较；原字节恢复+touch，预算由安全逐PID TERM监督器执行。"""
from pathlib import Path
import difflib,hashlib,json,os,re,subprocess,sys,time
from mutator.functions import sites_in_file
W=Path.cwd().resolve();O=W/'.scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06'
config=json.loads(Path(sys.argv[1]).read_text()); name=config['name'];D=O/'checks/canonical'/name;D.mkdir(parents=True,exist_ok=True)
os.environ.update(MS_ROOT=str(W),MS_LOG=str(D/'supervision.jsonl'),MS_LIMIT='900',MS_MIN_LIMIT='180',MS_TIMEOUT_REASON='canonical safe supervision; min(max(60*baseline,180s),900s)',CARGO_TARGET_DIR=str(W/'target'),CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
namespace={};exec((O/'scripts/mutator-safe-compile-budget.py').read_text().split('runner.CommandRunner.run = safe_run')[0],namespace)
safe_run=namespace['safe_run'];runner=namespace['runner']
plan=config['plan'];plan['timeoutMs']=2147483647

def run(tag,phase,budget):
 p=dict(plan,phase=phase);pf=D/f'{tag}.plan.json';pf.write_text(json.dumps(p,ensure_ascii=False,indent=2)+'\n')
 namespace['MINIMUM']=budget;namespace['LIMIT']=budget
 result=safe_run(runner.CommandRunner(),['pnpm','--silent','check:evidence','run',str(pf),str(D/tag)],W,budget)
 assert not result.timed_out,('canonical timeout INVALID; retain and stop',tag)
 receipt=json.loads((D/tag/'receipt.json').read_text());print(name,tag,receipt['verdict'],flush=True)
 return receipt,result.seconds if hasattr(result,'seconds') else json.loads((D/'supervision.jsonl').read_text().splitlines()[-1])['seconds']

def first_panic(path):
 lines=path.read_text(errors='replace').splitlines()
 for i,line in enumerate(lines):
  if re.match(r'^---- (.+) stdout ----$',line):
   for j in range(i+1,len(lines)):
    if lines[j].startswith("thread '") and ' panicked at ' in lines[j]:
     for text in lines[j+1:]:
      if text.strip():return text.strip()[:140]
    if re.match(r'^(---- .+ stdout ----|failures:|successes:|test result:)',lines[j]):break
 return '<no captured panic>'

if not (D/'baseline').exists():
 b,seconds=run('baseline','green',900);assert b['verdict']=='PASS',('baseline INVALID',b['verdict'])
else:
 b=json.loads((D/'baseline/receipt.json').read_text());assert b['verdict']=='PASS'
 end=[json.loads(x) for x in (D/'supervision.jsonl').read_text().splitlines() if json.loads(x)['event']=='end'];seconds=end[0]['seconds']
budget=min(max(60*seconds,180),900)
for m in config['mutants']:
 tag=m['tag'];file=m['file'];source=W/file;before=source.read_bytes();text=before.decode()
 sites=[s for s in sites_in_file(text,source,W,file) if s.line==m['line'] and s.description==m['mutation']]
 site=sites[m.get('ordinal',1)-1];after=before[:site.start]+site.mutant.encode()+before[site.end:]
 assert before!=after
 (D/f'{tag}.diff').write_text(''.join(difflib.unified_diff(text.splitlines(True),after.decode().splitlines(True),fromfile=file,tofile=file)))
 try:
  source.write_bytes(after);os.utime(source,None)
  receipt,_=run(tag,'mutant',budget)
 finally:
  source.write_bytes(before);os.utime(source,None)
 assert source.read_bytes()==before
 comparison={'baseline':str((D/'baseline/receipt.json').relative_to(W)),'mutant':str((D/tag/'receipt.json').relative_to(W)),'changedInputs':[file],'failureContains':[first_panic(D/tag/'stdout.txt')]}
 cf=D/f'{tag}.comparison.json';cf.write_text(json.dumps(comparison,ensure_ascii=False,indent=2)+'\n')
 report=D/f'{tag}.report.json';subprocess.run(['pnpm','--silent','check:evidence','compare',str(cf),str(report)],cwd=W,check=False,capture_output=True)
 verdict=json.loads(report.read_text());print(' =>',tag,verdict['verdict'],verdict.get('killedBy'),flush=True)
 (D/f'{tag}.restored.json').write_text(json.dumps({'file':file,'before':hashlib.sha256(before).hexdigest(),'restored':hashlib.sha256(source.read_bytes()).hexdigest(),'budget_seconds':budget},indent=2)+'\n')
