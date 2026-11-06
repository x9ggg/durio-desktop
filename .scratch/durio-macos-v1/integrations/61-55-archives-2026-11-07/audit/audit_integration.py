from pathlib import Path
import json, hashlib, re, stat, difflib
from runner import ROOT, INT, run
PREFIX='.scratch/durio-macos-v1/'
PROOF=PREFIX+'integrations/61-55-archives-2026-11-07/'
allowed={PREFIX+'README.md',PREFIX+'SYNC.md'}
raw=run('integration-staged-entries',['git','ls-files','--stage','-z'])
index={}
for item in raw.split(b'\0'):
 if not item:continue
 meta,name=item.split(b'\t',1);mode,oid,stage=meta.decode().split();assert stage=='0'
 index[name.decode()]={'mode':mode,'type':'blob','object':oid}
before=json.loads((ROOT/'before-tree.json').read_text());protected=json.loads((ROOT/'protected-before.json').read_text())
changes=[p for p,v in before.items() if index.get(p)!=v]
assert set(changes)==allowed,changes
assert all(index[p]==v for p,v in protected.items())
archive_ids={}
for key in ['61','55']:
 prefix=PREFIX+'deliveries/p1-coordinator/mutator-sweep-1/checks/'+key+'-remaining-prep-20261107/'
 records=json.loads((ROOT/('archive-'+key+'-blobs.json')).read_text())
 assert len([p for p in index if p.startswith(prefix)])==len(records)
 for rec in records:
  p=INT/rec['path'];data=p.read_bytes()
  assert hashlib.sha256(data).hexdigest()==rec['sha256'],rec['path']
  assert index[rec['path']]['object']==rec['object'] and index[rec['path']]['mode']==rec['mode']
  assert ('100755' if p.stat().st_mode & stat.S_IXUSR else '100644')==rec['mode']
 archive_ids[key]={'entries':len(records),'indexAndIntegrationEntityShaModesEqualSource':True}
staged=run('integration-staged-scope',['git','diff','--cached','--name-status']).decode().splitlines()
assert all(line.split('\t')[-1] in allowed or line.split('\t')[-1].startswith(PROOF) for line in staged)
assert not run('integration-non-scratch-diff',['git','diff','--cached','--name-only','7511556b','--','.',':(exclude).scratch/**'])
assert not run('integration-unstaged',['git','diff','--name-only'])
oldr=(ROOT/'before-README.md').read_text();newr=(INT/(PREFIX+'README.md')).read_text()
def norm(text):
 result=[]
 for line in text.splitlines():
  if line.startswith('|'):
   parts=[part.strip() for part in line.split('|')]
   parts=['-' if part and set(part)<=set('-: ') else part for part in parts]
   line='|'.join(parts)
  result.append(line)
 return result
oldnorm=norm(oldr);newnorm=norm(newr)
diffs=[(a,b) for a,b in zip(oldnorm,newnorm) if a!=b]
assert len(oldnorm)==len(newnorm) and len(diffs)==1 and '测量口径' in diffs[0][0]
(ROOT/'README-semantic-diff.txt').write_text('\n'.join(difflib.unified_diff(oldnorm,newnorm,fromfile='before README normalized',tofile='after README normalized'))+'\n')
olds=(ROOT/'before-SYNC.md').read_text();news=(INT/(PREFIX+'SYNC.md')).read_text()
oldcurrent=next(line for line in olds.splitlines() if line.startswith('当前本地活动：'))
newcurrent=next(line for line in news.splitlines() if line.startswith('当前本地活动：'))
appended='## 2026-11-07：61 与 55 测量／准备归档本地串行整合'
assert news.count(appended)==1
assert news[:news.index(appended)].strip()==olds.replace(oldcurrent,newcurrent).strip()
states={}
for n,slug in [('47','p1-create-and-run'),('55','authorized-seatbelt-command'),('57','scoped-approvals'),('61','pi-coding-tools'),('73','window-and-quit'),('74','tier-a-development-build'),('76','p1-stage-acceptance')]:
 text=(INT/(PREFIX+'issues/'+n+'-'+slug+'.md')).read_text()
 states[n]=re.search(r'^State: (.+)$',text,re.M)[1]
assert states=={'47':'open','55':'closed','57':'closed','61':'open','73':'open','74':'open','76':'open'}
for key,source in [('61','durio-p1-61-remaining-prep'),('55','durio-p1-55-remaining-measurement')]:
 path=Path('/Users/nineofour/.codex/worktrees')/source/'Durio-desktop'
 assert not run('integration-source'+key+'-final-status',['git','status','--porcelain=v1'],cwd=path)
report={'state':'INDEPENDENT_ARCHIVE_INTEGRATION_AUDIT_PASS','integrationBefore':'99edfcf906edec5732c31428c414ce54d534ae72','archiveMergeTip':'f54d1506b34346e6780bff76f04da29651c131f0','oldTreeEntriesChecked':len(before),'oldEntriesUnchangedExceptCurrentReadmeSync':len(before)-len(allowed),'changedOldPaths':sorted(allowed),'protectedEntriesChecked':len(protected),'protectedIssuesRoot61CopyAndHistoricalLedgerByteIdentical':True,'archives':archive_ids,'currentStates':states,'acceptance47And76WholeBlobsPreserved':True,'readmeSemanticChanges':1,'syncOnlyCurrentParagraphPlusAppendedRecord':True,'maintainedDocumentCheck':'Existing pinned Node repository documents.mjs explicit README/SYNC PASS; pnpm wrapper rejected dependency structure before any install','productDiffFrom7511556b':[],'rustFixtureNativeFullRuns':0,'presentRuntimeRehash':False,'sharedTargetAccess':False,'noCleanup':True,'stagedFilesBeforeThisReport':len(staged)}
(ROOT/'independent-integration-audit.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report,indent=2))
