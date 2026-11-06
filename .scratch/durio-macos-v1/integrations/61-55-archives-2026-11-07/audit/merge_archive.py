from pathlib import Path
import json, sys
from runner import ROOT, INT, run
key=sys.argv[1]
refs={'61':'021a6d84a73faf7fd389efd2a96e1af88398c07d','55':'8c7127242fe2e156d57121ab4db54416976d9667'}
prefix='.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/'+key+'-remaining-prep-20261107/'
ref=refs[key]
env={'npm_config_verify_deps_before_run':'error'}
status=run('merge'+key+'-before-status',['git','status','--porcelain=v1']).decode();assert status==''
identity=run('merge'+key+'-before-identity',['git','rev-parse','HEAD','HEAD^{tree}']).decode().splitlines()
oldraw=run('merge'+key+'-before-tree',['git','ls-tree','-r','-z','HEAD'])
def parse(raw,index=False):
 entries={}
 for record in raw.split(b'\0'):
  if not record:continue
  meta,name=record.split(b'\t',1)
  if index:
   mode,oid,stage=meta.decode().split();assert stage=='0'
  else:mode,typ,oid=meta.decode().split()
  entries[name.decode()]={'mode':mode,'object':oid}
 return entries
old=parse(oldraw)
source=parse(run('merge'+key+'-source-tree',['git','ls-tree','-r','-z',ref,'--',prefix]))
expected=old|source
run('merge'+key+'-stage',['git','merge','--no-ff','--no-commit',ref],env_overrides=env)
changed=run('merge'+key+'-staged-scope',['git','diff','--cached','--name-status']).decode().splitlines()
assert len(changed)==len(source)
assert all(line.startswith('A\t'+prefix) for line in changed)
index=parse(run('merge'+key+'-staged-entries',['git','ls-files','--stage','-z']),index=True)
assert index==expected
stagedtree=run('merge'+key+'-staged-tree',['git','write-tree']).decode().strip()
assert not run('merge'+key+'-unstaged-check',['git','diff','--name-only'])
run('merge'+key+'-commit',['git','commit','-m','docs: integrate '+key+' remaining measurement archive'],env_overrides=env)
after=run('merge'+key+'-after-identity',['git','rev-parse','HEAD','HEAD^{tree}']).decode().splitlines()
parents=run('merge'+key+'-after-parents',['git','show','-s','--format=%P','HEAD']).decode().strip().split()
status=run('merge'+key+'-after-status',['git','status','--porcelain=v1']).decode();assert status==''
assert after[1]==stagedtree and parents==[identity[0],ref]
assert parse(run('merge'+key+'-after-tree',['git','ls-tree','-r','-z','HEAD']))==expected
assert not run('merge'+key+'-product-diff',['git','diff','--name-only','7511556b','HEAD','--','.',':(exclude).scratch/**'])
rawhook=(ROOT/'commands'/('merge'+key+'-commit')/'stdout.txt').read_text()+'\n'+(ROOT/'commands'/('merge'+key+'-commit')/'stderr.txt').read_text()
hook=next(json.loads(line) for line in rawhook.splitlines() if line.startswith('{"status":'))
assert hook['status']=='SKIP' and hook['checks']=='no maintained content to check'
result={'beforeHead':identity[0],'beforeTree':identity[1],'incomingCommit':ref,'incomingCount':len(changed),'incomingScope':prefix,'indexIsExactOldTreePlusSourceArchive':True,'head':after[0],'tree':after[1],'parents':parents,'status':status,'nonScratchDifferenceFrom7511556b':[],'normalHookStatus':hook['status'],'normalHookChecks':hook['checks'],'normalCommitExitCode':0,'noCheckEvidenceWrapperOrHookBypass':True,'environmentOverrides':env}
(ROOT/('merge'+key+'-result.json')).write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2))
