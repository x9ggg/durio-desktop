from pathlib import Path
import subprocess, json, hashlib, stat, datetime, collections, sys
INT=Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
SRC=Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop')
OUT=Path(__file__).parent
OLD='36ea3c89541c29478e8c5d9e31406d8fb9ab0daf'
SOURCE='1bb1ac27296fdddb26f6e23f18d294706138245c'
EXEC='03e330fe5508642eececf34a3b7c36aabe9f96d0'
PIN='01b4ce0d593543a70d7c121e54b92dca05ebcc98'
BASE='f8eeb577'
B=Path('.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2-preflight-1')
INDEX=B/'execution-root-1/root-window-final4-20261107-2/source-applicability-all19.json'

def git(*args,cwd=INT):return subprocess.check_output(['git',*args],cwd=cwd)
def textgit(*args,cwd=INT):return git(*args,cwd=cwd).decode().strip()
def sha(b):return hashlib.sha256(b).hexdigest()
def obj(kind,b):return hashlib.sha1(kind.encode()+b' '+str(len(b)).encode()+b'\0'+b).hexdigest()
def tree(rev):
 d={}
 for l in git('ls-tree','-r','-z',rev).split(b'\0'):
  if l:
   left,p=l.split(b'\t',1);m,t,o=left.decode().split();assert t=='blob',(p,t);d[p.decode()]=(m,o)
 return d

def treehash(entries):
 root={}
 for p,(m,o) in entries.items():
  bits=p.split('/');d=root
  for n in bits[:-1]: d=d.setdefault(n,{})
  assert bits[-1] not in d;d[bits[-1]]=(m,o)
 def rec(d):
  result=[]
  for name,v in sorted(d.items(), key=lambda x:(x[0]+('/' if isinstance(x[1],dict) else '')).encode()):
   m,o=('40000',rec(v)) if isinstance(v,dict) else v
   result.append(m.encode()+b' '+name.encode()+b'\0'+bytes.fromhex(o))
  return obj('tree',b''.join(result))
 return rec(root)

def owned(p):
 p=Path(p); assert p.is_relative_to(SRC/'.scratch'),('not source owned archive',str(p));assert p.resolve()==p,('symlink archive',str(p));return p

def loadref(r):
 p=owned(r['path']);data=p.read_bytes();assert sha(data)==r['sha256'],str(p)
 if 'bytes' in r:assert len(data)==r['bytes'],str(p)
 return json.loads(data)

def rawjson(raw):
 out=[]
 for line in raw.decode(errors='replace').splitlines():
  if '{' not in line:continue
  try:x=json.loads(line[line.find('{'):])
  except ValueError:continue
  if isinstance(x,dict):out.append(x)
 return out

def identity_ended(x):
 if isinstance(x,list):
  for y in x:identity_ended(y)
 elif isinstance(x,dict) and 'ended' in x:
  assert x['ended'] is True,x
  if isinstance(x.get('initial'),dict):assert x['initial']['pid']>0 and x['initial']['started_micros']>0

mode=sys.argv[1]
old=tree(OLD);src=tree(SOURCE);base=tree(BASE);pin=tree(PIN)
assert treehash(old)==textgit('rev-parse',OLD+'^{tree}')
assert treehash(src)==textgit('rev-parse',SOURCE+'^{tree}')
assert textgit('merge-base',OLD,SOURCE)==textgit('rev-parse',BASE)
assert textgit('rev-parse','HEAD',cwd=SRC)==SOURCE
assert textgit('branch','--show-current',cwd=SRC)=='codex/p1-61-remaining-prep-20261107'
assert not git('status','--porcelain=v1','-z',cwd=SRC)
assert [p for p in base if src.get(p)!=base[p]]==[],'source modified an existing base path'
incoming={p:v for p,v in src.items() if p not in base}
assert len(incoming)==587
assert all(p.startswith(str(B)+'/') or p.startswith(str(B.parent)+'/preflight-61-controller2-20261107-1/') or p.startswith(str(B.parent)+'/next-group-lease-prep-20261107-1/') or p.startswith(str(B.parent)+'/remaining-7-lease-prep-20261107-1/') or p.startswith(str(B.parent)+'/root-window-prep-wire-first-20261107-1/') for p in incoming)
assert not set(incoming)&set(old)
assert len(tree(EXEC))-len(base)==106
assert len(src)-len(tree(EXEC))==481
expected=old|incoming
prediction=treehash(expected)
rows=[]
for p,(gm,go) in sorted(incoming.items()):
 physical=SRC/p;s=physical.lstat();assert stat.S_ISREG(s.st_mode),p
 data=physical.read_bytes();assert obj('blob',data)==go,p
 pm=stat.S_IMODE(s.st_mode);assert gm==('100755' if pm&0o111 else '100644'),p
 row={'path':p,'git_mode':gm,'git_blob':go,'sha256':sha(data),'bytes':len(data),'source_posix_mode':pm}
 if mode in ['after-merge','final']:
  checkout=INT/p;ir=checkout.read_bytes();assert ir==data,p;assert stat.S_IMODE(checkout.stat().st_mode)==pm,p
  row.update(INT_sha256=sha(ir),INT_posix_mode=stat.S_IMODE(checkout.stat().st_mode))
 rows.append(row)
if mode=='before':
 assert textgit('rev-parse','HEAD')==OLD
 assert not git('status','--porcelain=v1','-z')
else:
 current=tree('HEAD');assert all(current.get(p)==v for p,v in incoming.items())
 if mode=='after-merge':assert current==expected
 else:
  changed=[p for p in old if current.get(p)!=old[p]]
  assert set(changed)=={'.scratch/durio-macos-v1/README.md','.scratch/durio-macos-v1/SYNC.md','.scratch/durio-macos-v1/issues/61-pi-coding-tools.md'},changed
 for p in old:
  if p not in ['.scratch/durio-macos-v1/README.md','.scratch/durio-macos-v1/SYNC.md','.scratch/durio-macos-v1/issues/61-pi-coding-tools.md']:assert current.get(p)==old[p],p
 assert all(current.get(p)==v for p,v in old.items() if not p.startswith('.scratch/'))
report={'state':'PASS','mode':mode,'observed_integration_HEAD':textgit('rev-parse','HEAD'),'observed_integration_tree':textgit('rev-parse','HEAD^{tree}'),'time_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'integration_base':OLD,'integration_base_tree':treehash(old),'source_head':SOURCE,'source_tree':treehash(src),'merge_base':textgit('rev-parse',BASE),'source_clean':True,'counts':{'incoming_total':len(rows),'preflight_commit':106,'final_measurement_commit':481,'incoming_bytes':sum(r['bytes'] for r in rows),'source_posix_modes':dict(collections.Counter(f'{r["source_posix_mode"]:04o}' for r in rows))},'predicted_exact_union_tree':prediction,'preexisting_entries_preserved':len(old),'source_entries':rows,'notes':['Physical source reads are restricted to source worktree tracked .scratch archive files. No source worker, private runtime, shared target or cache access.','POSIX 0600 is outside Git filemode; each INT incoming checkout mode is restored to its source mode after the ordinary merge.']}
(OUT/(mode+'-incoming-audit.json')).write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n')

if mode!='before':
 print(json.dumps({k:v for k,v in report.items() if k not in ['source_entries','notes']},ensure_ascii=False));sys.exit(0)

j=json.loads((SRC/INDEX).read_bytes());refs={}
def walk(x):
 if isinstance(x,dict):
  if 'path' in x and 'sha256' in x:
   if x['path'] in refs:assert refs[x['path']]['sha256']==x['sha256']
   refs[x['path']]=x
  for v in x.values():walk(v)
 elif isinstance(x,list):
  for v in x:walk(v)
walk(j)
closure=j['root_lease_closure']
refs[closure['note_path']]={'path':closure['note_path'],'sha256':closure['note_sha256']}
refs[closure['closed_raw_path']]={'path':closure['closed_raw_path'],'sha256':closure['closed_raw_sha256']}
refrows=[]
for p,r in sorted(refs.items()):
 data=owned(p).read_bytes();assert sha(data)==r['sha256'],p
 if 'bytes' in r:assert len(data)==r['bytes'],p
 rel=str(Path(p).relative_to(SRC));assert obj('blob',data)==src[rel][1]
 refrows.append({'source_path':p,'archive_path':rel,'sha256':sha(data),'bytes':len(data)})
manifest=loadref(j['fixed_manifests']['source_manifest_sha256'])
assert len(manifest['after'])==339
assert {p:v for p,v in src.items() if not p.startswith('.scratch/')}=={p:v for p,v in pin.items() if not p.startswith('.scratch/')}
productdiff=[p for p in set(old)|set(pin) if not p.startswith('.scratch/') and old.get(p)!=pin.get(p)]
assert sorted(productdiff)==['apps/desktop/src-tauri/src/supervisor.rs','apps/desktop/src-tauri/src/supervisor/tests/probe.rs'],productdiff
for p,r in manifest['before'].items():
 data=git('show',PIN+':'+p);assert sha(data)==r['sha256'];assert len(data)==r['bytes'];assert pin[p]==(r['git_mode'],r['git_object'])
source_rows=[]
for p in manifest['target_files']:
 data=git('show',PIN+':'+p);current=(INT/p).read_bytes();assert data==current
 source_rows.append({'path':p,'product_pin_git_blob':pin[p][1],'INT_git_blob':old[p][1],'sha256':sha(data),'exact_bytes_equal':True,'POSIX_mode':stat.S_IMODE((INT/p).stat().st_mode)})

stagerows=[];totals=collections.Counter();source_snapshots={};scoperows=[]
for gn,g in j['groups'].items():
 scope=loadref(g['fixed_scope']);sc=sha(owned(g['fixed_scope']['path']).read_bytes())
 assert scope['runtime_authorized'] is False and scope['source_pin']==PIN
 assert scope['authorized_fqns']==[g['fqn']]
 scoperows.append({'group':gn,'fqn':g['fqn'],'points':g['points'],'scope_sha256':sc,'request_arrival':g['request_arrival'],'finite_end':g['finite_end']})
 rootraw=owned(g['root_lease_raw']['path']).read_bytes()
 baseline=loadref(g['stages']['baseline']['receipt'])
 assert baseline['verdict']=='PASS' and baseline['tests']=={g['fqn']:'passed'}
 for sn,st in g['stages'].items():
  r=loadref(st['receipt']);a=loadref(st['audit']);lease=loadref(st['lease_snapshot']);leasebytes=owned(st['lease_snapshot']['path']).read_bytes()
  assert r['git']['head']==EXEC and a.get('receipt_git',r['git'])==r['git']
  assert a['source_pin']==PIN and a['exact_fqn']==g['fqn']
  assert r['inputs']==r['inputsAfter'] and not r['snapshotError']
  assert r['plan']['expectedTests']==[g['fqn']]
  assert r['process']['exitCode']==(0 if sn=='baseline' else 101) and r['process']['signal'] is None and not r['process']['timedOut'] and r['process']['error'] is None
  assert a['receipt_sha256']==st['receipt']['sha256']
  raws={k:owned(rr['path']).read_bytes() for k,rr in st['raw'].items()}
  assert len(raws)==3
  assert {k:sha(v) for k,v in raws.items()}==r['artifacts']
  assert json.loads(raws['plan.json'])==r['plan']
  rawobjects=rawjson(raws['stdout.txt'])
  assert leasebytes==rootraw,'lease snapshot must preserve original raw window bytes'
  semantic={k:v for k,v in lease.items() if k not in ['window_id','issued_at_utc','expires_at_utc']}
  semsha=sha(json.dumps(semantic,sort_keys=True,separators=(',',':')).encode())
  expectedlease={k:scope[k] for k in ['source_pin','source_manifest_sha256','runtime_manifest_sha256','tool_manifest_sha256','environment_sha256','authorized_fqns','authorized_variants']}
  expectedlease.update(runtime_authorized=True,exclusive_target_window=True,synthetic_tls_scope_resolved=True,semantic_scope_sha256=sc,worker_head=EXEC)
  assert semantic==expectedlease and sn in scope['authorized_variants']
  assert lease['issued_at_utc']<=r['startedAt'] and r['finishedAt']<=lease['expires_at_utc']
  nc=a['normal_command_complete'];au=a['authorization']
  assert nc in rawobjects
  assert nc['signals_sent']==0 and nc['authorization_unchanged'] is True
  assert nc['authorization_sha256']==sha(leasebytes)
  assert nc['authorization_semantic_sha256']==semsha==au['semantic_sha256']
  assert nc['semantic_scope_sha256']==sc==au['fixed_scope_sha256']
  assert au['unchanged_through_normal_completion'] is True
  for p,metadata in manifest['after'].items():
   if p in r['inputs']:
    expect=manifest['variants'][sn].get(p,metadata['sha256']);assert r['inputs'][p]==expect,(gn,sn,p)
  for p,h in manifest['variants'][sn].items():assert r['inputs'][p]==h,(gn,sn,p)
  info={'group':gn,'variant':sn,'classification':st['classification'],'test_verdict':r['verdict'],'receipt_sha256':st['receipt']['sha256'],'input_count':len(r['inputs']),'inputs_before_after_equal':True,'raw_artifact_hashes':r['artifacts'],'receipt_head':r['git']['head'],'lease_raw_sha256':sha(leasebytes),'scope_sha256':sc,'lease_semantic_sha256':semsha,'wrapper_signals_sent':0,'natural_process_completion':True}
  totals['receipts']+=1;totals['raw_artifacts']+=3;totals['lease_snapshots']+=1
  if sn in ['rm56','rm57']:
   assert r['verdict']=='COMPILE_ERROR' and r['tests']=={}
   assert a['state']=='INVALID_COMPILE' and a['never_killed'] is True and a['runtime_fixture_started'] is False and a['binary_identity'] is None
   assert 'comparison' not in st
   assert any(x.get('reason')=='compiler-message' and (x.get('message',{}).get('code') or {}).get('code')=='E0004' for x in rawobjects)
   missing='Some(true)' if sn=='rm56' else 'Some(false)'
   assert missing in (raws['stdout.txt']+raws['stderr.txt']).decode(errors='replace')
   assert not any('case' in x and 'facts' in x for x in rawobjects)
   totals['actual_compile_INVALID']+=1
   info.update(missing_match_arm=missing,tests={},fixture_started=False,counts_as_K=False)
  else:
   rp=a['resource_proof'];bs=a['business_snapshot'];artifact=a['artifact']
   assert bs in rawobjects and rp in rawobjects
   for k in ['after_fx_shutdown','all_dispatched_file_commands_naturally_collected','all_runs_terminal','buffer_gates_released','natural_commands_ended_before_stop','no_inflight_attempts','no_terminals','supervisor_tmp_empty']:assert rp[k] is True,(gn,sn,k)
   assert rp['extra_pid_cleanup'] is False and rp['normal_release']['complete'] is True
   for k in ['file_process_identities_ended','gateway_identity_ended','owned_supervisor_identities_ended','upstream_identity_ended']:identity_ended(rp[k])
   assert artifact['file_identity_unchanged_during_sha'] is True and len(artifact['sha256'])==64 and artifact['bytes']>0
   ca=[x for x in rawobjects if x.get('reason')=='compiler-artifact' and x.get('executable')==artifact['executable'] and x.get('manifest_path')==artifact['manifest_path'] and x.get('target',{}).get('src_path')==artifact['src_path']]
   assert ca,(gn,sn,'compiler artifact provenance')
   assert ca[-1]['fresh']==artifact['fresh']
   totals['artifact_audits']+=1
   info.update(artifact=artifact,business_snapshot=bs,resource_proof_sha256=sha(json.dumps(rp,sort_keys=True,separators=(',',':')).encode()),fixture_internal_controls=rp.get('natural_fixture_controls'))
   if sn=='baseline':
    assert st['classification']=='PASS_BASELINE' and r['verdict']=='PASS' and r['tests']=={g['fqn']:'passed'};totals['passing_baselines']+=1
   else:
    assert st['classification']=='KILLED' and r['verdict']=='TEST_FAILED' and r['tests']=={g['fqn']:'failed'}
    c=loadref(st['comparison']);assert c['verdict']=='KILLED' and c['killedBy']==[g['fqn']]
    assert c['baseline']['sha256']==g['stages']['baseline']['receipt']['sha256'] and c['mutant']['sha256']==st['receipt']['sha256']
    changes=sorted(p for p in set(baseline['inputs'])|set(r['inputs']) if baseline['inputs'].get(p)!=r['inputs'].get(p))
    assert changes==c['actualChanges'] and len(changes)==1,(gn,sn,changes)
    assert baseline['finishedAt']<r['startedAt']
    assert baseline['plan']['argv']==r['plan']['argv'] and baseline['plan']['inputs']==r['plan']['inputs'] and baseline['plan']['expectedTests']==r['plan']['expectedTests']
    rawtext=(raws['stdout.txt']+raws['stderr.txt']).decode(errors='replace')
    assert all(x in rawtext for x in c['failureContains']),(gn,sn,'failure fragment')
    totals['behavior_K']+=1;totals['comparisons']+=1;info['comparison']=c
  if sn!='baseline':
   restoration=loadref(st['exact_restore']);apply=loadref(st['single_point_apply'])
   assert restoration['state']=='EXACT_BASELINE_BYTES_AND_MODES_RESTORED'
   assert restoration['source_files_verified']==339 and restoration['restored_test_reexecuted'] is False
   assert restoration['baseline_pass_reference']==st['restored_PASS_reference']['path']==g['stages']['baseline']['audit']['path']
   target=str(Path(restoration['target']).relative_to(Path(manifest['worker_path'])))
   assert restoration['after_sha256']==manifest['after'][target]['sha256']
   assert restoration['mode']==manifest['after'][target]['mode']
   assert apply['before_sha256']==restoration['after_sha256'] and apply['after_sha256']==restoration['before_sha256']
   assert apply['state']=='EXACT_SINGLE_POINT_APPLIED'
   assert sha(owned(apply['patch']).read_bytes())==apply['patch_sha256']
   info.update(exact_restore=restoration,actual_restored_test_reexecuted=False)
   totals['exact_restorations']+=1
  stagerows.append(info)
assert {k:totals[k] for k in j['totals']}==j['totals']
assert totals['comparisons']==17
summary={'state':'PASS','time_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'index_path':str(INDEX),'index_sha256':sha((SRC/INDEX).read_bytes()),'all_original_ref_entries':349,'unique_original_path_sha_refs':len(refs),'totals':dict(totals),'verified_archive_references':refrows,'groups':scoperows,'stages':stagerows,'product_source_applicability':{'receipt_execution_HEAD':EXEC,'measured_product_pin':PIN,'source_tracked_product_tree_equal_to_pin':True,'INT_product_delta_since_pin':productdiff,'relevant_exact_source_files':source_rows,'limit':'The 19-point measurement remains the 01b4ce0d product with its archived cfg(test) fixture sources and fixed private runtime. Current INT adds only the independently verified ticket 55 self-check listener construction/test change. Exact unchanged functions/source establish related applicability; no full mutation measurement of the a6f4986d/INT tree is claimed.','worker_source_manifest_after_count':339,'source_manifest_before_git_checked_count':len(manifest['before']),'live_worker_or_runtime_access':False},'limits':['Every restored record is an exact 339-source bytes/size/mode verification referencing the still applicable original baseline PASS. No restored test reexecution or extra PASS receipt.','Wrapper signals_sent=0 means no extra wrapper intervention, not an assertion that normal fixture/product stop/shutdown sent no internal signals.','28 actual binary SHA/provenance audit originals were verified as archive bytes. No access or rehash of shared-target binaries; not every intermediate binary body was permanently retained.','Lease raw/semantic validation is historical archival validation, not activation or issuance of new execution permission.','The preflight and source/runtime metadata are frozen evidence; private runtime closure and old installation lock limitation were not revalidated or changed in this merger.']}
(OUT/'measurements-audit.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n')
print(json.dumps({'incoming':report['counts'],'predicted_union_tree':prediction,'refs':len(refs),'totals':dict(totals),'product_delta':productdiff},ensure_ascii=False))
