"""固定单一文件与有限scope；mutator原算法，逐PID TERM监督，共享暖target串行。"""
from pathlib import Path
import hashlib,json,os,shlex,subprocess,sys,time
W=Path.cwd().resolve(); O=W/'.scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06'
name,file,lines=sys.argv[1:4]; test_argv=sys.argv[4:]
assert test_argv and W.name=='Durio-desktop'
source=W/file; before=source.read_bytes();out=O/f'checks/{name}.txt';assert not out.exists()
env=dict(os.environ,CARGO_TARGET_DIR=str(W/'target'),CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4',MS_ROOT=str(W),MS_LOG=str(O/f'checks/{name}.jsonl'),MS_REL=file,MS_LIMIT='900',MS_MIN_LIMIT='180',MS_TIMEOUT_REASON='min(max(60*baseline,180s),900s); timeout/compile/signal/zero tests are INVALID')
argv=[str(Path.home()/'.local/share/uv/tools/mutator/bin/python'),str(O/'scripts/mutator-safe-compile-budget.py'),'--no-coverage','--mutate-all','--timeout-factor','60','--max-workers','1','--lines',lines,'--test-command',shlex.join(test_argv),file]
start=time.monotonic()
with out.open('xb') as output:
 output.write((json.dumps({'argv':argv,'source_sha256':hashlib.sha256(before).hexdigest(),'target':env['CARGO_TARGET_DIR'],'scope_argv':test_argv},ensure_ascii=False)+'\n').encode());output.flush()
 result=subprocess.run(argv,cwd=W,env=env,stdout=output,stderr=subprocess.STDOUT)
assert source.read_bytes()==before,'mutator modified root source'
os.utime(source,None)
blocked=any(json.loads(line)['event']=='BLOCKED' for line in (O/f'checks/{name}.jsonl').read_text().splitlines())
(O/f'checks/{name}-restored.json').write_text(json.dumps({'sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'matches_before':True,'mutator_exit':result.returncode,'blocked':blocked,'seconds':time.monotonic()-start},indent=2)+'\n')
print(name,'finished',result.returncode,'blocked',blocked,flush=True)
if blocked:sys.exit(9)
