from pathlib import Path
import hashlib,json,os,shlex,subprocess,sys,time
W=Path.cwd().resolve(); O=W/'.scratch/durio-macos-v1/deliveries/64-interactive-terminal/session-enumeration-2026-11-06'
source=W/'crates/platform/src/macos.rs'; before=source.read_bytes()
env=dict(os.environ, CARGO_TARGET_DIR=str(W/'target'), CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4',MS_ROOT=str(W),MS_LOG=str(O/'checks/enumeration-mutator.jsonl'),MS_REL='crates/platform/src/macos.rs',MS_LIMIT='900',MS_MIN_LIMIT='180',MS_TIMEOUT_REASON='min(max(60*baseline,180s),900s); timeout/compile/signal/zero tests are INVALID')
argv=[str(Path.home()/'.local/share/uv/tools/mutator/bin/python'),str(O/'scripts/mutator-safe-compile-budget.py'),'--no-coverage','--mutate-all','--timeout-factor','60','--max-workers','1','--lines','143,145,146,401,402,405,408,409,413','--test-command',shlex.join(['python3',str(O/'scripts/platform-readonly-probe.py')]),'crates/platform/src/macos.rs']
with (O/'checks/enumeration-mutator.txt').open('xb') as output:
 output.write((json.dumps({'argv':argv,'source_sha256':hashlib.sha256(before).hexdigest(),'scope':'read-only API only; no returned PID is ever signalled','target':env['CARGO_TARGET_DIR']},ensure_ascii=False)+'\n').encode());output.flush()
 result=subprocess.run(argv,cwd=W,env=env,stdout=output,stderr=subprocess.STDOUT)
assert source.read_bytes()==before,'mutator modified root source'
os.utime(source,None)
(O/'checks/enumeration-restored.json').write_text(json.dumps({'sha256':hashlib.sha256(source.read_bytes()).hexdigest(),'matches_before':True,'mutator_exit':result.returncode},indent=2)+'\n')
print('enumeration mutator finished',result.returncode)
