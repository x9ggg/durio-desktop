#!/usr/bin/env python3
"""Run the ordinary local commit and its installed hook with exact staged source and captured output."""
import datetime,hashlib,json,os
from pathlib import Path
import re,subprocess,sys
D=Path(__file__).resolve().parents[1]
ROOT=next(p for p in D.parents if (p/"AGENTS.md").is_file() and (p/"Cargo.toml").is_file())
NODE=ROOT/"apps/desktop/sidecars/node/bin/node"
assert re.fullmatch(r"normal-hook-[1-9][0-9]*",sys.argv[1])
OUT=D/"checks"/sys.argv[1]
OUT.mkdir()
def git(*args):
    return subprocess.check_output(["git",*args],cwd=ROOT)
def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def write(p,data):
    with p.open("x") as f:json.dump(data,f,indent=2,ensure_ascii=False);f.write("\n")
def files(*args):
    return [os.fsdecode(x) for x in git(*args,"-z").split(b"\0") if x]
def product(name):
    return not name.startswith((".scratch/","docs/",".metrics/")) and not name.endswith(".md")

assert ROOT.parent.name=="durio-p1-73-window-quit"
assert git("branch","--show-current").strip()==b"codex/p1-73-window-quit"
assert git("config","--get","core.hooksPath").strip()==b".githooks"
assert sha(NODE)=="533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
paths=files("diff","--cached","--name-only")
assert paths and all(product(p) for p in paths),paths
assert not [p for p in files("diff","--name-only")+files("ls-files","--others","--exclude-standard") if product(p)]
assert subprocess.run(["git","diff","--cached","--check"],cwd=ROOT,check=False).returncode==0
head=git("rev-parse","HEAD").decode().strip()
inputs={}
for p in paths:
    actual=ROOT/p
    assert actual.is_file() and not actual.is_symlink()
    data=git("show",":"+p)
    assert actual.read_bytes()==data,p
    inputs[p]={"sha256":hashlib.sha256(data).hexdigest(),"bytes":len(data)}
actual_deps=D/"checks/private-inputs-1/after.json"
data=json.loads(actual_deps.read_text())
for p,entry in data["files"].items():
    assert sha(ROOT/p)==entry["sha256"],p
for p,value in data["links"].items():
    path=ROOT/p
    assert os.readlink(path)==value and path.resolve().is_relative_to(ROOT),p
runtime=D/"checks/private-inputs-1/runtime.json"
for p,entry in json.loads(runtime.read_text())["files"].items():
    assert sha(ROOT/"apps/desktop/sidecars"/p)==entry["sha256"],p
ps=subprocess.check_output(["ps","-axo","pid=,comm="],text=True)
active=[row for row in ps.splitlines() if Path(row.strip().split(None,1)[-1]).name in {"cargo","rustc","rustdoc"}]
handles=subprocess.run(["lsof","-nP","+D",str(ROOT/"target")],capture_output=True,text=True)
inject=[k for k in os.environ if k.startswith(("DURIO_","DYLD_","RUSTC_WRAPPER","RUSTC_WORKSPACE_WRAPPER",
       "CARGO_TARGET_DIR","RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","LLVM_PROFILE_FILE","CARGO_PROFILE_","TAURI_CONFIG"))]
v=os.statvfs(ROOT)
guard={"at":datetime.datetime.now(datetime.timezone.utc).isoformat(),"availableBytes":v.f_frsize*v.f_bavail,
       "active":active,"targetHandles":handles.returncode,"injectionKeys":inject}
write(OUT/"guard.json",guard)
assert guard["availableBytes"]>=4*2**30 and not active and not inject and handles.returncode==1 and not handles.stdout and not handles.stderr
argv=["git","commit","--no-gpg-sign","-m","Coordinate macOS window close and application quit"]
write(OUT/"commit.plan.json",{"argv":argv,"headBefore":head,"stagedFiles":inputs,"nodeSha256":sha(NODE),
      "hookSha256":sha(ROOT/".githooks/pre-commit"),"runtimeBinding":sha(runtime),"privateDependenciesBinding":sha(actual_deps),
      "environment":"normal installed pre-commit, fixed Node, offline Cargo, no profile/credential/fixture override, jobs2/incremental0/threads4"})
env={**os.environ,"PATH":str(NODE.parent)+":"+os.environ["PATH"],"PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN":"error",
     "CARGO_NET_OFFLINE":"true","CARGO_BUILD_JOBS":"2","CARGO_INCREMENTAL":"0","RUST_TEST_THREADS":"4"}
with (OUT/"commit.stdout.txt").open("xb") as out,(OUT/"commit.stderr.txt").open("xb") as err:
    result=subprocess.run(argv,cwd=ROOT,env=env,stdout=out,stderr=err)
after=git("rev-parse","HEAD").decode().strip()
assert all(sha(ROOT/p)==v["sha256"] for p,v in inputs.items())
if result.returncode==0:
    assert after!=head and not files("diff","--cached","--name-only")
    assert all(hashlib.sha256(git("show",f"{after}:{p}")).hexdigest()==v["sha256"] for p,v in inputs.items())
write(OUT/"commit.result.json",{"status":result.returncode,"before":head,"after":after,"stagedSourceUnchanged":True,
      "stdoutSha256":sha(OUT/"commit.stdout.txt"),"stderrSha256":sha(OUT/"commit.stderr.txt"),
      "finishedAt":datetime.datetime.now(datetime.timezone.utc).isoformat()})
print(json.dumps({"status":result.returncode,"code":after,"receipt":str(OUT)}))
sys.exit(result.returncode)
