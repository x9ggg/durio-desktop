from pathlib import Path
import subprocess,sys,json,hashlib,datetime,os

def sha(b): return hashlib.sha256(b).hexdigest()
def git(*args): return subprocess.check_output(['git', *args])
def now(): return datetime.datetime.now(datetime.timezone.utc).isoformat()
def sources():
    result={}
    for raw in git('ls-files','-z').split(b'\0'):
        if not raw: continue
        p=os.fsdecode(raw)
        if p.startswith(('.scratch/','docs/','.metrics/')) or p.endswith('.md'): continue
        target=Path(p)
        if not target.exists() and not target.is_symlink(): continue
        result[p]=sha(os.fsencode(os.readlink(target)) if target.is_symlink() else target.read_bytes())
    return result
out=Path(sys.argv[1]); expected_head=sys.argv[2]; message=Path(sys.argv[3])
assert not out.exists(), out
out.mkdir()
head=git('rev-parse','HEAD').decode().strip()
assert head==expected_head,(head,expected_head)
assert not git('ls-files','-u')
merge_proc=subprocess.run(['git','rev-parse','-q','--verify','MERGE_HEAD'],capture_output=True,text=True)
merge_head=merge_proc.stdout.strip() if merge_proc.returncode==0 else None
stage=git('write-tree').decode().strip()
assert not git('diff','--name-only','--diff-filter=ACDMRTUXB','--',':(exclude).scratch/**',':(exclude)docs/**',':(exclude)*.md')
before=sources()
start={'startedAt':now(),'head':head,'mergeHead':merge_head,'stagedTree':stage,'sourceSha256':before,'message':message.read_text(),'argv':['git','commit','--file',str(message)],'environment':{k:os.environ.get(k) for k in ['RUST_TEST_THREADS','CARGO_INCREMENTAL','CARGO_BUILD_JOBS']},'hooksPath':git('config','--get','core.hooksPath').decode().strip(),'note':'Ordinary git commit with normal hooks. This capture is not check:evidence and claims no PASS receipt.'}
(out/'before.json').write_text(json.dumps(start,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'startedAt':start['startedAt'],'head':head,'mergeHead':merge_head,'stagedTree':stage,'sourceCount':len(before),'out':str(out)}),flush=True)
with (out/'pre-commit.stdout.txt').open('xb') as stdout, (out/'pre-commit.stderr.txt').open('xb') as stderr:
    process=subprocess.run(start['argv'],stdout=stdout,stderr=stderr)
after=sources(); current=git('rev-parse','HEAD').decode().strip()
record={'endedAt':now(),'exitCode':process.returncode,'headBefore':head,'headAfter':current,'stagedTreeBefore':stage,'sourceInputsUnchanged':before==after,'sourceCount':len(before),'stdoutSha256':sha((out/'pre-commit.stdout.txt').read_bytes()),'stderrSha256':sha((out/'pre-commit.stderr.txt').read_bytes())}
if process.returncode==0:
    record.update({'commitTree':git('rev-parse','HEAD^{tree}').decode().strip(),'parents':git('show','-s','--format=%P','HEAD').decode().split()})
    assert record['commitTree']==stage
    assert record['parents']==([head,merge_head] if merge_head else [head])
else:
    assert current==head
(out/'result.json').write_text(json.dumps(record,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(record,ensure_ascii=False),flush=True)
assert before==after,'SOURCE_INPUTS_CHANGED'
raise SystemExit(process.returncode)
