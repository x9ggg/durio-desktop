#!/usr/bin/env python3
"""Byte-verified 73-only WIP archive before the root-authorized reversible FF merge."""
from pathlib import Path
import datetime, hashlib, json, os, stat, subprocess

ROOT=next(p for p in Path(__file__).resolve().parents if (p/'AGENTS.md').is_file())
OUT=Path('/private/tmp/durio-p1-73-pre57-20261107-1')
assert not OUT.exists()
OUT.mkdir()

def git(*args):
    return subprocess.run(['git',*args],cwd=ROOT,capture_output=True,check=True).stdout

def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()

base=git('rev-parse','HEAD').decode().strip();assert base=='017b0a5b1eb6da79bf5c81d1f42c77198632d477'
assert git('branch','--show-current').decode().strip()=='codex/p1-73-window-quit'
assert not git('diff','--cached','--name-only')
tracked=git('diff','--name-only','-z','HEAD').decode().split('\0')[:-1]
others=git('ls-files','--others','--exclude-standard','-z').decode().split('\0')[:-1]
assert len(tracked)==26 and all((ROOT/p).exists() for p in tracked)
for name,args in [('worktree.patch',('diff','--binary','HEAD')),('index.patch',('diff','--cached','--binary')),('status-before.z',('status','--porcelain=v1','-z')),('untracked-before.z',('ls-files','--others','--exclude-standard','-z')),('tracked-before.z',('diff','--name-only','-z','HEAD'))]:
    (OUT/name).write_bytes(git(*args))
index=Path(git('rev-parse','--git-path','index').decode().strip());index=index if index.is_absolute() else ROOT/index
subprocess.run(['cp','-c','-p',str(index),str(OUT/'index.before')],check=True);assert sha(index)==sha(OUT/'index.before')
files={}
for number,name in enumerate(tracked+others,1):
    p=ROOT/name;q=OUT/'files'/name;q.parent.mkdir(parents=True,exist_ok=True)
    s=p.lstat();mode=stat.S_IMODE(s.st_mode)
    if p.is_symlink():
        target=os.readlink(p);os.symlink(target,q);assert os.readlink(q)==target
        e={'kind':'symlink','target':target,'mode':mode}
    else:
        assert stat.S_ISREG(s.st_mode),name
        subprocess.run(['cp','-c','-p',str(p),str(q)],check=True)
        digest=sha(p);assert sha(q)==digest and stat.S_IMODE(q.stat().st_mode)==mode
        e={'kind':'file','sha256':digest,'bytes':s.st_size,'mode':mode}
    files[name]=e
    if number%1000==0:print(json.dumps({'backedUpFiles':number}),flush=True)
manifest={'at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'root':str(ROOT),'base':base,'incoming':'802cf389144b91433d8eec9b177773d4ca892be1','tracked':tracked,'untracked':others,'files':files,'indexSha256':sha(index),'patchSha256':sha(OUT/'worktree.patch'),'qualification':'all73 tracked WIP and git-visible untracked files copied before any tracked restore; native/RED originals remain in original paths and are never edited by integration; ignored deps/target not cloned; exact own paths only, no stash/reset/clean/hook bypass'}
(OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
for name,e in files.items():
    p=ROOT/name;q=OUT/'files'/name
    if e['kind']=='file':assert sha(p)==e['sha256']==sha(q) and stat.S_IMODE(p.stat().st_mode)==e['mode']==stat.S_IMODE(q.stat().st_mode)
    else:assert os.readlink(p)==e['target']==os.readlink(q)
assert not git('diff','--cached','--name-only')
assert git('status','--porcelain=v1','-z')==(OUT/'status-before.z').read_bytes()
(OUT/'VERIFIED.json').write_text(json.dumps({'at':datetime.datetime.now(datetime.timezone.utc).isoformat(),'manifestSha256':sha(OUT/'manifest.json'),'filesVerified':len(files),'tracked':len(tracked),'untracked':len(others),'liveUnchanged':True,'indexUnchanged':sha(index)==manifest['indexSha256']},indent=2)+'\n')
print(json.dumps({'backup':str(OUT),'manifestSha256':sha(OUT/'manifest.json'),'tracked':len(tracked),'untracked':len(others),'verified':True}),flush=True)
