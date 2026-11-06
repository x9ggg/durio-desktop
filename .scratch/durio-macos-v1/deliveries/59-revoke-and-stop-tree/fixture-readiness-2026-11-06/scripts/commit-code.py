from pathlib import Path
from datetime import datetime, timezone
import hashlib, json, os, shutil, subprocess, sys
root=Path.cwd()
base=root/'.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/fixture-readiness-2026-11-06'
out=base/'checks/pre-commit-code'
assert not out.exists(), 'never overwrite raw hook evidence'
out.mkdir()
paths=['apps/desktop/src-tauri/src/run_manager/tests/stop.rs','apps/desktop/src-tauri/src/supervisor.rs']
def git(*args): return subprocess.check_output(['git',*args],cwd=root)
def sha(data): return hashlib.sha256(data).hexdigest()
def state():
    return {'at':datetime.now(timezone.utc).isoformat(),'head':git('rev-parse','HEAD').decode().strip(),'stagedTree':git('write-tree').decode().strip(),'stagedPaths':[p for p in git('diff','--cached','--name-only','-z').decode().split('\0') if p],'sources':{p:{'sha256':sha((root/p).read_bytes()),'stagedBlob':git('rev-parse',':'+p).decode().strip(),'stagedMatchesWorktree':git('show',':'+p)==(root/p).read_bytes()} for p in paths},'environment':{k:os.environ.get(k) for k in ['RUST_TEST_THREADS','CARGO_INCREMENTAL','CARGO_BUILD_JOBS']},'diskFreeBytes':shutil.disk_usage(root).free,'testScope':'normal git commit pre-commit pnpm check; complete range and internal concurrency retained'}
before=state()
assert sorted(before['stagedPaths'])==sorted(paths), before['stagedPaths']
assert all(s['stagedMatchesWorktree'] for s in before['sources'].values())
assert before['environment']=={'RUST_TEST_THREADS':'4','CARGO_INCREMENTAL':'0','CARGO_BUILD_JOBS':'2'}, before['environment']
(out/'before.json').write_text(json.dumps(before,ensure_ascii=False,indent=2)+'\n')
with (out/'output.txt').open('wb') as log:
    result=subprocess.run(['git','commit','-F',str(base/'scripts/commit-code-message.txt')],cwd=root,stdout=log,stderr=subprocess.STDOUT)
after=state()
after['exitCode']=result.returncode
after['outputSha256']=sha((out/'output.txt').read_bytes())
after['sourceBytesUnchanged']=all(after['sources'][p]['sha256']==before['sources'][p]['sha256'] for p in paths)
if result.returncode==0:
    after['commitTree']=git('rev-parse','HEAD^{tree}').decode().strip()
    after['commitTreeMatchesCheckedStage']=after['commitTree']==before['stagedTree']
    after['verdict']='PASS' if after['commitTreeMatchesCheckedStage'] and after['sourceBytesUnchanged'] else 'INVALID_IDENTITY'
else:
    after['verdict']='FAIL'
(out/'after.json').write_text(json.dumps(after,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(after,ensure_ascii=False))
sys.exit(0 if after['verdict']=='PASS' else (result.returncode or 1))
