from pathlib import Path
import json, subprocess, hashlib, gzip, stat
from runner import ROOT, INT
PIN='7511556b0ad9dca8beea66c043e0fa7a6c8e6989'
BASE='.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/'
SOURCES={
 '61':(Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop'),'021a6d84a73faf7fd389efd2a96e1af88398c07d'),
 '55':(Path('/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop'),'8c7127242fe2e156d57121ab4db54416976d9667')}
def sha(data):return hashlib.sha256(data).hexdigest()
def load(p):return json.loads(p.read_bytes())
def git(*args,cwd=INT):return subprocess.check_output(['git',*args],cwd=cwd)
def tree(ref,prefix=''):
 entries={}
 for line in git('ls-tree','-r','-z',ref,'--',prefix or '.').split(b'\0'):
  if not line:continue
  meta,name=line.split(b'\t',1); mode,typ,oid=meta.decode().split()
  entries[name.decode()]={'mode':mode,'type':typ,'object':oid}
 return entries
pin_tree=tree(PIN)
blobs={}
def blob(oid):
 if oid not in blobs:blobs[oid]=git('cat-file','blob',oid)
 return blobs[oid]
report={'scope':'Independent archive and recorded-evidence audit only; no Rust, fixture, native, installer, worker or shared-target access','runtimeRehashed':False,'archives':{}}
for key,(src,ref) in SOURCES.items():
 prefix=BASE+key+'-remaining-prep-20261107/'
 entries=tree(ref,prefix)
 records=[]
 for name,entry in entries.items():
  p=src/name
  data=p.read_bytes() if entry['mode']!='120000' else __import__('os').readlink(p).encode()
  oid=hashlib.sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()
  mode='120000' if p.is_symlink() else ('100755' if p.stat().st_mode & stat.S_IXUSR else '100644')
  assert oid==entry['object'], name
  assert mode==entry['mode'], name
  records.append({'path':name,**entry,'sha256':sha(data),'bytes':len(data)})
 (ROOT/('archive-'+key+'-blobs.json')).write_text(json.dumps(records,indent=2)+'\n')
 report['archives'][key]={'source':str(src),'commit':ref,'entries':len(entries),'allGitBlobsAndEntityModesMatch':True,'subtree':git('rev-parse',ref+':'+prefix.rstrip('/')).decode().strip()}
 bound=src/prefix/('bound-7511556b-1' if key=='61' else 'bound-7511556b-3')
 manifest=load(bound/'source-manifest.json')
 reconstructed={}
 for stage in ['before','after']:
  count=0
  for rel,meta in manifest[stage].items():
   saved=bound/'sources'/stage/rel
   if saved.is_file():data=saved.read_bytes()
   else:
    assert rel in pin_tree,(key,stage,rel)
    data=blob(pin_tree[rel]['object'])
   assert sha(data)==meta['sha256'],(key,stage,rel)
   if 'bytes' in meta:assert len(data)==meta['bytes'],(key,stage,rel)
   count+=1
  reconstructed[stage]=count
 report['archives'][key]['sourceManifestReconstructedFromArchivedSnapshotsAndPinnedGitBlobs']=reconstructed
p=SOURCES['61'][0]/(BASE+'61-remaining-prep-20261107')
w=p/'runtime-window-F2-20261107-2'
rdir=p/'bound-7511556b-1/execution-root-1/F2-record-failure-terminal/baseline-2'
r=load(rdir/'receipt.json'); audit=load(rdir.parent/'baseline-2.audit.json'); outcome=load(w/'outcome.json')
for name,h in r['artifacts'].items():assert sha((rdir/name).read_bytes())==h,name
assert r['git']['head']=='229a53008f6554df0dfdcfb5ee80db7832a734e6'
assert r['plan']['phase']=='red' and r['verdict']=='TEST_FAILED'
assert r['process']=={'exitCode':101,'signal':None,'timedOut':False,'error':None}
fqn=outcome['exact_fqn']; assert r['tests']=={fqn:'failed'}
assert len(r['inputs'])==261 and r['inputs']==r['inputsAfter']
assert r['snapshotError'] is None
assert sha((rdir/'receipt.json').read_bytes())==audit['receipt_sha256']==outcome['receipt_sha256']
assert sha((rdir.parent/'baseline-2.audit.json').read_bytes())==outcome['audit_sha256']
stdout=(rdir/'stdout.txt').read_text(); lines=stdout.splitlines()
rawbusiness=json.loads(next(line.split(': ',1)[1] for line in lines if line.startswith('measurement_61_business_snapshot: ')))
rawresource=json.loads(next(line.split(': ',1)[1] for line in lines if line.startswith('measurement_61_fixture_complete: ')))
rawcomplete=next(json.loads(line) for line in lines if line.startswith('{"measurement_61": "command_complete"'))
assert rawbusiness==audit['business_snapshot'] and rawresource==audit['resource_proof'] and rawcomplete==audit['normal_command_complete']
assert stdout.index('measurement_61_fixture_complete: ')<stdout.index("thread '"+fqn+"'")
assert audit['state']=='RESOURCE_VALID' and rawcomplete['exit_code']==101 and rawcomplete['signals_sent']==0
assert rawresource['normal_release']=={'buffer_answers':[],'complete':True,'normal_stop_requests':[]}
assert rawresource['after_fx_shutdown'] and not rawresource['extra_pid_cleanup']
assert rawresource['gateway_identity_ended']['ended'] and rawresource['upstream_identity_ended']['ended']
assert all(x['ended'] for x in rawresource['owned_supervisor_identities_ended'])
assert rawbusiness['facts']['execution_event_count']==0 and rawbusiness['facts']['upstream_requests']==1
assert rawbusiness['facts']['disk']=='Ok("DURIO_WORKSPACE_MARKER\\n")'
assert rawbusiness['run']['status']['state']=='failed' and 'injected gate failure' in rawbusiness['run']['traceGap']
assert rawbusiness['run']['unsettledProcesses']==0
assert len(rawbusiness['tool_calls'])==1
call=rawbusiness['tool_calls'][0]
assert call['state']=={'state':'running'} and call['endedAt'] is None and call['supervisorPid'] is None and call['grant'] is None
exact=load(w/'exact-failure-diagnostics.json');assert set(exact)=={fqn} and exact[fqn]==outcome['project_owned_failure_diagnostic'] and exact[fqn] in stdout
assert 'running 1 test' in stdout and '0 passed; 1 failed; 0 ignored' in stdout
for item,name in [('.measurement-61/binding.json','activated-binding.json'),('.measurement-61/environment.json','activated-environment.json'),('.measurement-61/source-manifest.json','before-source-manifest.json'),('.measurement-61/runtime-manifest.json','before-runtime-manifest.json')]:
 assert sha((w/name).read_bytes())==r['inputs'][item],name
source=load(w/'before-source-manifest.json'); runtime=load(w/'before-runtime-manifest.json'); post=load(w/'postflight-bindings.json')
assert len(source['after'])==334 and len(runtime['files'])==21999 and len(runtime['links'])==597
assert post=={'source_files':334,'runtime_files':21999,'runtime_links':597,'all_source_sha_and_modes_match':True,'all_runtime_sha_links_match':True,'receipt_inputs_before_after_identical':True,'activated_binding_and_environment_match_receipt_inputs':True,'first_invalid_receipt_sha_unchanged':True}
fg=load(w/'frozen-binary-gzip.json');gz=w/'durio_desktop-3dc79e5bfb07947a.gz'
assert sha(gz.read_bytes())==fg['gzip_sha256']=='c3a3919e6de29b54dd14c2abe8fb0c1cc892d8f9f7b710d00c7fc9e50e46670b'
h=hashlib.sha256();size=0
with gzip.open(gz,'rb') as stream:
 while chunk:=stream.read(1024*1024):h.update(chunk);size+=len(chunk)
assert h.hexdigest()==fg['uncompressed_sha256']==audit['artifact']['sha256']=='8337ff6719bff9ac16254e8f245edf42e750581ce68c035c8038cf77cb7c02f1'
assert size==fg['uncompressed_bytes']==audit['artifact']['bytes']==70667680
assert sha((w/'durio_desktop-3dc79e5bfb07947a.d').read_bytes())==fg['dep_info_sha256']
artifacts=[json.loads(line) for line in lines if line.startswith('{"reason":"compiler-artifact"')]
desktop=next(x for x in artifacts if x.get('executable')==audit['artifact']['executable'])
assert desktop['fresh'] is False and desktop['manifest_path']==audit['artifact']['manifest_path'] and desktop['target']['src_path']==audit['artifact']['src_path']
release=load(w/'release.json');assert release['state']=='RUST_WINDOW_RELEASED' and not release['rust_processes'] and not release['target_handles'] and not release['short_tmp_entries'] and release['runtime_authorized'] is False
assert load(w/'released-binding.json')['runtime_authorized'] is False
released_auth=load(w/'released-root-authorization.json'); assert released_auth['exclusive_target_window'] is False and released_auth['released_utc']
r1dir=rdir.parent/'baseline-1';r1=load(r1dir/'receipt.json');o1=load(p/'runtime-window-F2-20261107-1/outcome.json')
for name,hsh in r1['artifacts'].items():assert sha((r1dir/name).read_bytes())==hsh
assert r1['verdict']=='INCOMPLETE' and r1['process']['exitCode']==125 and not r1['tests'] and o1['state']=='INVALID_BEFORE_CARGO' and o1['business_red'] is False
assert sha((r1dir/'receipt.json').read_bytes())==o1['receipt_sha256']
report['F2']={'classification':'VALID_BUSINESS_RED; not a mutation K/S','receiptHead':r['git']['head'],'productPin':PIN,'receiptSha256':audit['receipt_sha256'],'rawArtifactsVerified':list(r['artifacts']),'inputsStable':261,'exactFqn':fqn,'singleFailedTest':True,'recordedResourceProofMatchesRaw':True,'normalCleanupPrecedesBusinessAssertion':True,'normalStopRequests':[],'bufferAnswers':[],'signals':0,'sourceFilesRecorded':334,'runtimeFilesRecorded':21999,'runtimeLinksRecorded':597,'manifestAndActivatedBytesMatchReceipt':True,'presentRuntimeTreeRehashed':False,'gzipSha256':fg['gzip_sha256'],'uncompressedSha256':h.hexdigest(),'uncompressedBytes':size,'firstGuardInvalidPreserved':True,'recordedWindowReleased':True}
p55=SOURCES['55'][0]/(BASE+'55-remaining-prep-20261107'); b55=p55/'bound-7511556b-3'
s55=load(p55/'static-verify-7511556b-3.json'); c55=load(b55/'commands.json');bind55=load(b55/'binding.pre-commit.json'); rt55=load(b55/'runtime-manifest.json')
assert s55['state']=='STATIC_CHECKS_PASS_NOT_RUNTIME_EVIDENCE' and s55['execution_refusal_exit']==125 and not s55['cargo_rustc_rustfmt_fixture_run'] and not s55['runtime_authorized'] and not s55['shared_target_accessed']
assert len(c55['checks'])==6 and len(c55['comparisons'])==2 and not c55['automatic_queue'] and not c55['runtime_authorized']
assert not bind55['runtime_authorized'] and len(bind55['exact_fqns'])==2
assert {x['point'] for x in c55['comparisons']}=={'a66','a79'}
plan_fqns=set()
for command in c55['checks']:
 plan=load(Path(command['plan'])); assert len(plan['expectedTests'])==1
 plan_fqns.update(plan['expectedTests'])
assert set(bind55['exact_fqns'].values())==plan_fqns
assert len(rt55['files'])==22000 and len(rt55['links'])==595 and len(rt55['extra_task_state_metadata_bound_before_and_after'])==3
assert rt55['reuse_existing_private_clone_without_copy'] and not rt55['runtime_authorized']
close55=SOURCES['55'][0]/'.metrics/measurement55/closeout/FINAL.json';final55=load(close55)
assert final55['commit']==SOURCES['55'][1] and final55['clean'] and final55['post_seal_gate_exit']==125 and not final55['rust_run'] and not final55['target_accessed'] and not final55['runtime_authorized']
assert final55['hook']['status']=='SKIP'
(ROOT/'source55-closeout-FINAL.json').write_bytes(close55.read_bytes())
report['55static']={'classification':'STATIC_PREPARATION_ONLY','cases':['a66','a79'],'plans':6,'comparisons':2,'exactFqns':sorted(plan_fqns),'runtimeAuthorized':False,'recordedGateExit':125,'rustFixtureBaselineMutantRuns':0,'probeUnmeasured':True,'runtimeFilesRecorded':22000,'runtimeLinksRecorded':595,'extraTaskStateMetadata':3,'closeoutSha256':sha(close55.read_bytes()),'ordinaryArchiveHook':'SKIP, not product test PASS','presentRuntimeTreeRehashed':False}
(ROOT/'independent-source-audit.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report,indent=2))
