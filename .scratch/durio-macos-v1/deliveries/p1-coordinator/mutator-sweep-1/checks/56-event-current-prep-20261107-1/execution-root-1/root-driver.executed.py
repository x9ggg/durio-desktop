import datetime, gzip, hashlib, json, shutil, subprocess, sys
from pathlib import Path
r=Path('/Users/nineofour/.codex/worktrees/durio-p1-56-event-measurement/Durio-desktop')
d=r/'.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/56-event-current-prep-20261107-1'
out=d/'execution-root-1';c=json.loads((d/'commands.json').read_text());w=Path(c['cwd']);m=w/'.measurement56'
scenario,stage=sys.argv[1:];s=next(x for x in c['scenarios'][scenario]['stages'] if x['stage']==stage);key=scenario+'.'+stage
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
b=json.loads((m/'binding.json').read_text());source=json.loads((m/'source-manifest.json').read_text());target=w/source['target_file'];baseline=(d/'sources/after'/source['target_file']).read_bytes()
assert sha(target)==source['variants']['baseline'] and hashlib.sha256(baseline).hexdigest()==source['variants']['baseline']
assert b['runtime_authorized'] and b['synthetic_tls_scope_resolved'];assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=w,text=True).strip()==b['worker_head']
assert not Path(s['run_argv'][-1]).exists();assert shutil.disk_usage(r).free>=4*1024**3
ps=subprocess.check_output(['ps','-axo','pid=,comm='],text=True);assert not [x for x in ps.splitlines() if Path(x.split(maxsplit=1)[1]).name in ['cargo','rustc','rustdoc']]
if stage!='baseline':
 prior=out/(scenario+'.baseline.audit.json');a=json.loads(prior.read_text());assert a['state']=='RESOURCE_VALID' and a['stage']=='baseline';assert json.loads((out/(scenario+'.baseline')/'receipt.json').read_text())['verdict']=='PASS'
a=json.loads(Path(s['request']).read_text());a.update(state='GRANTED',runtime_authorized=True,exclusive_rust_window=True,stable_binding_sha256=sha(m/'binding.json'),approval_id='root-56-'+key+'-20261107-1',authorized_stages=[key]);auth=Path(b['root_authorization_path']);(out/(key+'.prior-authorization.json')).write_bytes(auth.read_bytes());auth.write_text(json.dumps(a,indent=2)+'\n')
env=json.loads((out/'runner-environment.json').read_text());started=datetime.datetime.now(datetime.timezone.utc).isoformat()
try:
 if stage in ['m50','m51']:
  variant=(d/'mutants'/stage/source['target_file']).read_bytes();assert hashlib.sha256(variant).hexdigest()==source['variants'][stage];target.write_bytes(variant)
 (out/(key+'.source.rs')).write_bytes(target.read_bytes());p=subprocess.run(s['run_argv'],cwd=w,env=env,capture_output=True);(out/(key+'.driver.stdout')).write_bytes(p.stdout);(out/(key+'.driver.stderr')).write_bytes(p.stderr);(out/(key+'.driver.json')).write_text(json.dumps({'startedAt':started,'endedAt':datetime.datetime.now(datetime.timezone.utc).isoformat(),'argv':s['run_argv'],'exitCode':p.returncode,'driverSha256':sha(Path(__file__))},indent=2)+'\n')
finally:
 if stage in ['m50','m51']:target.write_bytes(baseline)
 assert sha(target)==source['variants']['baseline']
 (out/(key+'.source-restoration.json')).write_text(json.dumps({'source':str(target),'baselineSha256':sha(target),'restoredBeforeAnyFurtherBuild':True},indent=2)+'\n')
print(p.stdout.decode(errors='replace'),flush=True);print(p.stderr.decode(errors='replace'),flush=True)
q=subprocess.run(s['audit_argv'],cwd=w,env=env,capture_output=True);(out/(key+'.audit.stdout')).write_bytes(q.stdout);(out/(key+'.audit.stderr')).write_bytes(q.stderr);print(q.stdout.decode(errors='replace'),flush=True);print(q.stderr.decode(errors='replace'),flush=True)
a=json.loads(Path(s['audit_argv'][-1]).read_text());assert q.returncode==0 and a['state']=='RESOURCE_VALID',a
h=a['artifact']['sha256'];arc=out/'binaries';arc.mkdir(exist_ok=True);z=arc/(h+'.gz')
if not z.exists():
 with Path(a['artifact']['executable']).open('rb') as src,z.open('xb') as dest:
  with gzip.GzipFile(fileobj=dest,mode='wb',mtime=0,compresslevel=1) as gz:shutil.copyfileobj(src,gz)
with gzip.open(z,'rb') as gz:assert hashlib.file_digest(gz,'sha256').hexdigest()==h
(out/(key+'.binary-preserved.json')).write_text(json.dumps({'artifact':a['artifact'],'archive':str(z),'archiveSha256':sha(z),'decompressedSha256Verified':h},indent=2)+'\n')
print(json.dumps({'stage':key,'verdict':a['test_verdict'],'artifactSha':h,'resourceState':a['state'],'freeBytes':shutil.disk_usage(r).free}),flush=True)
