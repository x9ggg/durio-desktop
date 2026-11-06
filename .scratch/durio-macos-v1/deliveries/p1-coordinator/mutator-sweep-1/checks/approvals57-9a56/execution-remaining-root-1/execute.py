"""One root-scheduled replaced-rule baseline/mutant/restore at a time; never changes product trees."""
import datetime, difflib, hashlib, json, os, subprocess, sys
from pathlib import Path
sys.dont_write_bytecode = True
from review import HEAD, O, SCOPE, TEST, review, sha
E = Path(__file__).resolve().parent
D = json.loads((O / 'commands' / (SCOPE + '.baseline.json')).read_text())
W = Path(D['cwd'])
M = json.loads((O / 'source-manifest.json').read_text())
ENV = os.environ.copy()
ENV.update(json.loads(Path(D['environment_file']).read_text()))
ENV['PATH'] = D['inherited_PATH_prefix'] + ENV.get('PATH', '')

def now(): return datetime.datetime.now(datetime.timezone.utc).isoformat()
def save(name,value):
    p=E/name
    assert not p.exists(), 'never overwrite '+name
    p.write_text(json.dumps(value,ensure_ascii=False,indent=2)+'\n')
def head(): return subprocess.check_output(['git','rev-parse','HEAD'],cwd=W,text=True).strip()
def gate(name):
    a=json.loads((E/'runtime-authorization.json').read_text())
    assert a['scope']==SCOPE and a['realGitHead']==HEAD and a['runtimeAuthorized'] is True
    assert head()==HEAD and 'DURIO_TEST_SUPERVISOR' not in ENV
    for group in ['worker_files','added_helper']:
        for f,h in M[group].items(): assert sha(W/f)==h, f
    for f in ['command.py','runtime-manifest.json','short-tmp-identity.json']:
        assert sha(O/f)==sha(W/'.measurement-ordinary'/f),f
    for f,h in json.loads((O/'runtime-manifest.json').read_text())['files'].items(): assert sha(f)==h,f
    v=os.statvfs(W);available=v.f_bavail*v.f_frsize
    assert available>=5*1024**3, 'less than 5GiB free'
    ps=subprocess.check_output(['ps','-axo','pid=,comm='],text=True)
    forbidden=[x for x in ps.splitlines() if Path(x.split(maxsplit=1)[-1]).name in {'cargo','rustc','rustdoc'}]
    assert not forbidden, forbidden
    save(name+'.gate.json',{'at':now(),'head':head(),'availableBytes':available,'sourcesRuntimeMatched':True,'activeRust':forbidden})
def run(name,mutant):
    plan=O/'plans'/(SCOPE+('.mutant.json' if mutant else '.baseline.json'))
    out=O/'runs'/SCOPE/name
    assert not out.exists();out.parent.mkdir(exist_ok=True)
    argv=D['argv'][:2]+['run',str(plan),str(out)]
    with (E/(name+'.runner.stdout.txt')).open('x') as stdout,(E/(name+'.runner.stderr.txt')).open('x') as stderr:
        p=subprocess.Popen(argv,cwd=W,env=ENV,stdout=stdout,stderr=stderr)
        save(name+'.launch.json',{'at':now(),'pid':p.pid,'argv':argv,'cwd':str(W),'head':head()})
        print(json.dumps({'started':name,'pid':p.pid,'at':now()}),flush=True)
        code=p.wait()
    save(name+'.driver-complete.json',{'at':now(),'exitCode':code})
    return code

def main():
    assert len(sys.argv)==2 and sys.argv[1] in {'baseline','mutant','restored'}
    step=sys.argv[1]
    if step!='mutant':
        gate(step);code=run(step,False);r=review(step);print(json.dumps({'step':step,'driverExit':code,'decision':r['measurement_decision'],'checks':r['checks']}),flush=True);return 0 if r['measurement_decision']=='PASS' else 1
    base=json.loads((E/'baseline.review.json').read_text());assert base['measurement_decision']=='PASS' and all(base['checks'].values())
    assert base['receipt_sha256']==sha(O/'runs'/SCOPE/'baseline/receipt.json')
    row=[r for r in json.loads((O/'source-map.json').read_text())['rows'] if r['scope']==SCOPE]
    assert len(row)==1 and row[0]['id']=='a03-authorize_tool-2098';row=row[0];name=row['id'];gate(name)
    source=W/row['file'];original=source.read_bytes();a,b=row['current_byte_range'];assert original[a:b].decode()==row['original_token']
    changed=original[:a]+row['replacement_token'].encode()+original[b:]
    diff=''.join(difflib.unified_diff(original.decode().splitlines(True),changed.decode().splitlines(True),fromfile='a/'+row['file'],tofile='b/'+row['file']))
    assert hashlib.sha256(diff.encode()).hexdigest()==row['mutant_diff_sha256']
    (E/(name+'.applied.diff')).write_text(diff)
    save(name+'.source.json',{'at':now(),'file':row['file'],'before':sha(source),'mutant':hashlib.sha256(changed).hexdigest(),'diffSha256':row['mutant_diff_sha256']})
    try:
        source.write_bytes(changed);os.utime(source,None);code=run(name,True)
    finally:
        source.write_bytes(original);os.utime(source,None);save(name+'.source-restored.json',{'at':now(),'sha256':sha(source),'matches':source.read_bytes()==original})
    report=O/'runs'/SCOPE/(name+'.report.json');assert not report.exists()
    argv=D['argv'][:2]+['compare',str(O/'comparisons'/(name+'.json')),str(report)]
    comparison=subprocess.run(argv,cwd=W,env=ENV,capture_output=True,text=True)
    (E/(name+'.compare.stdout.txt')).write_text(comparison.stdout);(E/(name+'.compare.stderr.txt')).write_text(comparison.stderr)
    save(name+'.compare-process.json',{'at':now(),'exitCode':comparison.returncode,'argv':argv})
    r=review(name,report);print(json.dumps({'step':step,'driverExit':code,'decision':r['measurement_decision'],'checks':r['checks']}),flush=True);return 0 if r['measurement_decision']=='KILLED' else 1

if __name__=='__main__': raise SystemExit(main())
