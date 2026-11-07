from pathlib import Path
import subprocess,json,hashlib,datetime
I=Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop');S=Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop');R=I/'.scratch/durio-macos-v1/integrations/61-final-measurements-2026-11-07';T=Path(__file__).parent
sha=lambda b:hashlib.sha256(b).hexdigest()
def git(*a,cwd=I):return subprocess.check_output(['git',*a],cwd=cwd).decode().strip()
def tree(rev):
 d={}
 for line in subprocess.check_output(['git','ls-tree','-r','-z',rev],cwd=I).split(b'\0'):
  if line:
   a,p=line.split(b'\t',1);m,k,o=a.decode().split();d[p.decode()]=(m,o)
 return d
old='36ea3c89541c29478e8c5d9e31406d8fb9ab0daf';src='1bb1ac27296fdddb26f6e23f18d294706138245c';cur=tree('HEAD');previous=tree(old)
assert git('branch','--show-current')=='codex/p1-remaining' and not git('status','--porcelain')
assert git('rev-parse','HEAD',cwd=S)==src and git('rev-parse','HEAD^{tree}',cwd=S)=='ea6ce010cd3395d268b96b4028946a94a908b428' and not git('status','--porcelain',cwd=S)
a=json.loads((R/'after-merge-incoming-audit.json').read_text());incoming={r['path']:(r['git_mode'],r['git_blob']) for r in a['source_entries']};assert len(incoming)==587
assert all(cur.get(p)==v for p,v in incoming.items())
modified=[p for p,v in previous.items() if cur.get(p)!=v]
assert set(modified)=={'.scratch/durio-macos-v1/README.md','.scratch/durio-macos-v1/SYNC.md','.scratch/durio-macos-v1/issues/61-pi-coding-tools.md'}
assert all(cur.get(p)==v for p,v in previous.items() if not p.startswith('.scratch/'))
protected=[]
for prefix in ['47-','76-','55-','73-','74-']:
 p=next((I/'.scratch/durio-macos-v1/issues').glob(prefix+'*.md'));rel=str(p.relative_to(I));b=p.read_bytes();original=subprocess.check_output(['git','show',old+':'+rel],cwd=I);assert b==original
 protected.append({'path':rel,'sha256':sha(b),'unchanged_since_INT_start':True})
maint=json.loads((T/'maintenance-commit.json').read_text());assert git('rev-parse','HEAD')==maint['post_head']
result={'state':'PASS','scope':'Actual clean post-maintenance HEAD/tree readback before archiving this result. The following archive commit will advance HEAD; current Git remains authoritative.','time_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'observed_integration_HEAD':git('rev-parse','HEAD'),'observed_integration_tree':git('rev-parse','HEAD^{tree}'),'integration_clean':True,'source_head':src,'source_tree':git('rev-parse','HEAD^{tree}',cwd=S),'source_clean':True,'incoming_files_preserved':587,'incoming_bytes':a['counts']['incoming_bytes'],'incoming_preflight_files':106,'incoming_final_measurement_files':481,'physical_source_and_INT_SHA_mode_check_reused':{'path':str((R/'after-merge-incoming-audit.json').relative_to(I)),'sha256':sha((R/'after-merge-incoming-audit.json').read_bytes()),'reason':'No incoming archive path was changed after the passed checkout audit; the maintenance commit has only three modified documentation paths plus separately added integration/coordination records. Do not repeat frozen source/worker/runtime checks.'},'old_INT_modified_paths':modified,'product_entries_preserved':True,'other_old_INT_entries_preserved':len(previous)-len(modified),'protected_issue_bytes':protected,'root_coordination_file_separate_from_incoming':'.scratch/durio-macos-v1/deliveries/p1-coordinator/coordination-20261107.md','ordinary_maintenance_hook':maint['active_hook_result'],'INT_ignored_metadata_before_after_equal':maint['metadata_before']==maint['metadata_after'],'no_Cargo_full_fixture_native_execution':True,'no_worker_runtime_target_cache_access':True}
(T/'final-incoming-audit.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n');print(json.dumps({k:result[k] for k in ['observed_integration_HEAD','observed_integration_tree','source_head','source_clean','incoming_files_preserved','product_entries_preserved']}))
