"""以逐次原始输出判定，不用 mutator 的累计 K 标签代替有效性。"""
from pathlib import Path
from collections import Counter
import difflib,hashlib,json,re
from mutator.functions import sites_in_file
W=Path.cwd().resolve();O=W/'.scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06';C=O/'checks'
files=['crates/platform/src/macos.rs','crates/supervisor/src/interactive.rs','crates/supervisor/src/main.rs','apps/desktop/src-tauri/src/terminal.rs']
def key(diff):return '\n'.join(l for l in diff.splitlines() if l[:1] in ['-','+'] and not l.startswith(('---','+++')))
lookup={}
for f in files:
 p=W/f;text=p.read_text()
 sites=sites_in_file(text,p,W,f);counts=Counter()
 for s in sites:
  counts[(s.line,s.description)]+=1
  raw=text.encode();altered=(raw[:s.start]+s.mutant.encode()+raw[s.end:]).decode()
  d=''.join(difflib.unified_diff(text.splitlines(True),altered.splitlines(True)))
  lookup[(f,s.line,key(d))]=(f,s.line,s.description,counts[(s.line,s.description)])
all_runs=[]
for log in sorted(C.glob('*.jsonl')):
 if not log.with_suffix('.txt').exists():continue
 starts={}
 for line in log.read_text().splitlines():
  r=json.loads(line)
  if r['event']=='start':starts[r['id']]=r
  if r['event']!='end':continue
  start=starts[r['id']];diff=start['diff']
  if not diff:continue
  file=str(Path(diff.splitlines()[0][4:]).relative_to(W));line=int(re.search(r'@@ -(\d+)',diff).group(1))
  item=lookup.get((file,line,key(diff)));assert item,(log,diff)
  raw=Path(str(log)+'.d')/(r['id']+'.out');out=raw.read_text(errors='replace')
  result='SURVIVED' if r['rc']==0 else 'TEST_FAILED'
  reason='all selected tests pass' if r['rc']==0 else 'captured Rust test failure'
  if r['timed_out']:result,reason='INVALID','runner timeout'
  elif re.search(r'could not compile|error\[E\d+\]|error: no library targets',out):result,reason='INVALID','compile error'
  elif re.search(r'\(signal: \d+|signal: [A-Z]|probe_signal',out):result,reason='INVALID','native signal or deliberate per-PID intervention'
  elif not re.search(r'test result: (?:ok|FAILED)\. [1-9]\d* (?:passed|.*failed)',out) and not re.search(r'test result: FAILED\. 0 passed; [1-9]\d* failed;',out):result,reason='INVALID','no valid matching Rust result'
  blocks=re.findall(r"---- ([^\n]+) stdout ----\n(.*?)(?=\n---- |\nfailures:|\Z)",out,re.S)
  failures=[]
  for name,body in blocks:
   p=re.search(r"thread '[^\n]+ panicked at [^\n]+\n([^\n]+)",body)
   if p:failures.append({'test':name,'panic':p.group(1)[:220]})
  if result=='TEST_FAILED' and not failures:result,reason='INVALID','no captured target panic'
  if result=='TEST_FAILED' and any('overflow when subtracting durations' in f['panic'] for f in failures):reason='real Rust panic: Duration subtraction underflow; not a semantic assertion'
  all_runs.append({'batch':log.stem,'raw':str(raw.relative_to(W)),'raw_sha256':hashlib.sha256(raw.read_bytes()).hexdigest(),'file':item[0],'line':item[1],'mutation':item[2],'ordinal':item[3],'result':result,'reason':reason,'failures':failures,'seconds':r['seconds'],'rc':r['rc'],'timed_out':r['timed_out'],'diff':diff,'at':re.sub(r'[^0-9]','',r['id'].split('-')[0])})
for config_path in sorted((O/'plans').glob('canonical-*.json')):
 config=json.loads(config_path.read_text());d=C/'canonical'/config['name']
 for m in config['mutants']:
  report=d/(m['tag']+'.report.json')
  if not report.exists():continue
  v=json.loads(report.read_text());receipt=json.loads((d/m['tag']/'receipt.json').read_text())
  raw=d/m['tag']/'stdout.txt'
  assert hashlib.sha256(raw.read_bytes()).hexdigest()==receipt['artifacts']['stdout.txt']
  result={'KILLED':'TEST_FAILED','SURVIVED':'SURVIVED','INVALID':'INVALID'}[v['verdict']]
  all_runs.append({'batch':'canonical/'+config['name'],'raw':str(raw.relative_to(W)),'raw_sha256':receipt['artifacts']['stdout.txt'],'file':m['file'],'line':m['line'],'mutation':m['mutation'],'ordinal':m.get('ordinal',1),'result':result,'reason':v['reason'],'failures':[{'test':t,'panic':'; '.join(v['failureContains'])} for t in v.get('killedBy',[])],'canonical_report':str(report.relative_to(W)),'seconds':None,'rc':receipt['process']['exitCode'],'timed_out':receipt['process']['timedOut'],'diff':(d/(m['tag']+'.diff')).read_text(),'at':re.sub(r'[^0-9]','',receipt['startedAt'])})
latest={}
for r in all_runs:
 key_id=(r['file'],r['line'],r['mutation'],r['ordinal'])
 # Actual timestamp, not batch lexical order.
 old=latest.get(key_id)
 if old is None or r['at'] > old['at']:latest[key_id]=r
remaining=json.loads((W/'.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/summary/resume-12/remaining-site-checkpoint.json').read_text())['rows']
counts=Counter();matrix=[]
for row in [r for r in remaining if r['ticket']=='64']:
 f=row['file'];line=row['candidate_line'];expected=row['candidate_source_line']
 current=(W/f).read_text().splitlines()
 candidates=[i+1 for i,s in enumerate(current) if s==expected]
 if line not in candidates:
  assert len(candidates)==1,(f,line,candidates);line=candidates[0]
 # Multiple equal descriptions on one line have original attribution ordinals; preserve source order here.
 prior=sum(x['file']==f and x['candidate_line']==row['candidate_line'] and x['mutation']==row['mutation'] for x in matrix)
 ordinal=prior+1
 run=latest.get((f,line,row['mutation'],ordinal))
 result=run['result'] if run else 'NOT_MEASURED'
 counts[result]+=1
 matrix.append(dict(row,current_line=line,mutation_ordinal=ordinal,latest=run,result=result))
new=[r for k,r in latest.items() if k not in {(m['file'],m['current_line'],m['mutation'],m['mutation_ordinal']) for m in matrix}]
report={'original_remaining_count':49,'counts':dict(counts),'rows':matrix,'additional_new_logic':new,'all_runs':all_runs}
(C/'site-matrix.json').write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
print(dict(counts),'additional',len(new),'all runs',len(all_runs))
for m in matrix:
 if m['result'] in ['SURVIVED','INVALID','NOT_MEASURED']:print(m['file'],m['current_line'],m['mutation'],m['mutation_ordinal'],m['result'],m['latest']['reason'] if m['latest'] else '')
