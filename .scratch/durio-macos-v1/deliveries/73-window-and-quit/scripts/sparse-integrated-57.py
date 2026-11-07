#!/usr/bin/env python3
"""Only de-materialize the clean, committed duplicate57 fix archive in this worktree."""
from pathlib import Path
import datetime, hashlib, json, os, stat, subprocess
ROOT=next(p for p in Path(__file__).resolve().parents if (p/'AGENTS.md').is_file())
BASE=Path(__file__).resolve().parents[1]
OUT=BASE/'checks/sparse-integrated-57-2'
assert not OUT.exists();OUT.mkdir()
EXCLUDED='.scratch/durio-macos-v1/deliveries/57-scoped-approvals/record-failure-20261107/fix'
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()

def git(*args,allowed=(0,),input=None):
 p=subprocess.run(['git',*args],cwd=ROOT,input=input,capture_output=True)
 assert p.returncode in allowed,(args,p.returncode,p.stderr.decode())
 return p

assert git('rev-parse','HEAD').stdout.decode().strip()=='802cf389144b91433d8eec9b177773d4ca892be1'
assert not git('status','--porcelain=v1','-z','--',EXCLUDED).stdout
assert not git('ls-files','--others','--exclude-standard','-z','--',EXCLUDED).stdout
assert not git('diff','--cached','--name-only').stdout and not git('ls-files','-u').stdout
config=[]
for key in ['extensions.worktreeConfig','core.sparseCheckout','core.sparseCheckoutCone','index.sparse']:
 p=git('config','--show-origin','--get',key,allowed=(0,1));config.append({'key':key,'exit':p.returncode,'stdout':p.stdout.decode(),'stderr':p.stderr.decode()})
sp=Path(git('rev-parse','--git-path','info/sparse-checkout').stdout.decode().strip());assert sp.is_absolute()
(OUT/'sparse-before.json').write_text(json.dumps({'path':str(sp),'exists':sp.exists(),'configuration':config},indent=2)+'\n')
if sp.exists():(OUT/'sparse.before').write_bytes(sp.read_bytes())
index=Path(git('rev-parse','--git-path','index').stdout.decode().strip());index=index if index.is_absolute() else ROOT/index
subprocess.run(['cp','-c','-p',str(index),str(OUT/'index.before')],check=True);assert sha(index)==sha(OUT/'index.before')
status=git('status','--porcelain=v1','-z').stdout;patch=git('diff','--binary','HEAD').stdout
(OUT/'status.before.z').write_bytes(status);(OUT/'worktree.before.patch').write_bytes(patch)
rows=git('ls-files','-s','-z','--',EXCLUDED).stdout.split(b'\0')[:-1];manifest={}
# Verify all archive bytes against committed object IDs, not only index stat-cache.
for row in rows:
 mode,oid,rest=row.decode().split(' ',2);stage,name=rest.split('\t',1);p=ROOT/name
 assert stage=='0' and mode in ['100644','100755'] and p.is_file() and not p.is_symlink(),name
 assert stat.S_IMODE(p.stat().st_mode)==int(mode,8)&0o777,name
 actual=git('hash-object','--',name).stdout.decode().strip();assert actual==oid,name
 manifest[name]={'blob':oid,'sha256':sha(p),'bytes':p.stat().st_size,'mode':stat.S_IMODE(p.stat().st_mode)}
assert len(manifest)==1529
(OUT/'archive-before.json').write_text(json.dumps(manifest,indent=2)+'\n')
# Protect all non-.scratch product Git files plus every73 WIP/source/evidence path.
tracked=git('ls-files','-z').stdout.decode().split('\0')[:-1]
untracked=git('ls-files','--others','--exclude-standard','-z').stdout.decode().split('\0')[:-1]
changed=set(git('diff','--name-only','HEAD').stdout.decode().splitlines())
selected=sorted({n for n in tracked if not n.startswith('.scratch/')}|{n for n in tracked+untracked if n.startswith(str(BASE.relative_to(ROOT))) or n in changed}|{'apps/desktop/sidecars/node/bin/node'})
# OUT is the new audit itself; its outputs are intentionally mutable and not product evidence.
selected=[n for n in selected if not (ROOT/n).is_relative_to(OUT)]
protected={}
for name in selected:
 p=ROOT/name;s=p.lstat()
 protected[name]={'kind':'symlink','target':os.readlink(p),'mode':stat.S_IMODE(s.st_mode)} if p.is_symlink() else {'kind':'file','sha256':sha(p),'bytes':s.st_size,'mode':stat.S_IMODE(s.st_mode)}
(OUT/'protected-before.json').write_text(json.dumps(protected,indent=2)+'\n')
links=json.loads((BASE/'checks/admission-green-preflight-1/dependency-links.json').read_text());assert not any(EXCLUDED in os.path.normpath(str((ROOT/n).parent/t)) for n,t in links.items())
references=subprocess.run(['rg','-l','--fixed-strings','record-failure-20261107/fix','apps','crates','packages','scripts','.githooks','package.json'],cwd=ROOT,capture_output=True);assert references.returncode==1 and not references.stdout and not references.stderr
before_free=os.statvfs(ROOT).f_bavail*os.statvfs(ROOT).f_frsize
patterns='/*\n!/'+EXCLUDED+'/\n'
(OUT/'sparse.requested').write_text(patterns)
apply=git('sparse-checkout','set','--no-cone','--no-sparse-index','--stdin',input=patterns.encode())
(OUT/'sparse-apply.stdout').write_bytes(apply.stdout);(OUT/'sparse-apply.stderr').write_bytes(apply.stderr)
assert not (ROOT/EXCLUDED).exists(),'clean duplicate archive must no longer be materialized'
for name,e in protected.items():
 p=ROOT/name
 assert stat.S_IMODE(p.lstat().st_mode)==e['mode'],name
 if e['kind']=='file':assert sha(p)==e['sha256'],name
 else:assert p.is_symlink() and os.readlink(p)==e['target'],name
assert git('diff','--binary','HEAD').stdout==patch
# Status can now contain new audit files but no former state entry disappears.
after_status=git('status','--porcelain=v1','-z').stdout
assert set(status.split(b'\0')[:-1]).issubset(set(after_status.split(b'\0')[:-1]))
assert not git('diff','--cached','--name-only').stdout and not git('ls-files','-u').stdout
assert all(line.startswith('S ') for line in git('ls-files','-v','--',EXCLUDED).stdout.decode().splitlines())
(OUT/'sparse.after').write_bytes(sp.read_bytes());(OUT/'status.after.z').write_bytes(after_status)
after_free=os.statvfs(ROOT).f_bavail*os.statvfs(ROOT).f_frsize
record={'at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'excluded':EXCLUDED,'committedArchiveFiles':len(manifest),'logicalBytes':sum(e['bytes'] for e in manifest.values()),'allPhysicalArchiveBytesVerifiedAgainstGit':True,'protectedFiles':len(protected),'protectedAllByteModeLinkUnchanged':True,'dependencyReferences':[],'scope':'only own worktree local non-cone sparse patterns; full product plus all73/WIP/native/raw retained, no target/cache cleanup; original57 evidence remains in Git objects, INT andsource57. No new Rust/full/native.','beforeFree':before_free,'afterFree':after_free,'reclaimedObserved':after_free-before_free,'indexClean':True,'HEAD':git('rev-parse','HEAD').stdout.decode().strip()}
(OUT/'receipt.json').write_text(json.dumps(record,indent=2)+'\n');print(json.dumps(record),flush=True)
