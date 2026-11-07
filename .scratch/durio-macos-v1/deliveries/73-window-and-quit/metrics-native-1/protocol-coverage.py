#!/usr/bin/env python3
"""Collect actual LLVM counters from gen-ts checking the exact generated file in the worktree."""
import datetime,hashlib,json,os
from pathlib import Path
import subprocess
HERE=Path(__file__).resolve().parent
ROOT=next(p for p in HERE.parents if (p/"AGENTS.md").is_file() and (p/"Cargo.toml").is_file())
NODE=ROOT/"apps/desktop/sidecars/node/bin/node"
OUT=HERE/"protocol-coverage-1"
T=ROOT/"target"
inputs=["Cargo.toml","Cargo.lock","crates/protocol","packages/protocol/src/index.ts"]
def sha(p):
    with p.open("rb") as f: return hashlib.file_digest(f,"sha256").hexdigest()
def write(p,obj):
    with p.open("x") as f: json.dump(obj,f,indent=2);f.write("\n")
OUT.mkdir()
v=os.statvfs(ROOT)
ps=subprocess.check_output(["ps","-axo","pid=,comm="],text=True)
active=[line for line in ps.splitlines() if Path(line.strip().split(None,1)[-1]).name in {"cargo","rustc","rustdoc"}]
handles=subprocess.run(["lsof","-nP","+D",str(T)],capture_output=True,text=True)
free=v.f_bavail*v.f_frsize
injection=[k for k in os.environ if k.startswith(("DURIO_","DYLD_","RUSTC_WRAPPER","RUSTC_WORKSPACE_WRAPPER","CARGO_TARGET_DIR","RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","LLVM_PROFILE_FILE","CARGO_PROFILE_"))]
guard={"at":datetime.datetime.now(datetime.timezone.utc).isoformat(),"freeBytes":free,"active":active,"targetHandles":handles.returncode,
       "nodeSha256":sha(NODE),"injectionKeys":injection}
write(OUT/"guard.json",guard)
assert free>=4*2**30 and not active and handles.returncode==1 and not handles.stdout and not handles.stderr and not injection
assert guard["nodeSha256"]=="533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4"
plan=OUT/"plan.json"
wrapper=HERE/"instrument-protocol.py"
argv=["cargo","run","--locked","--offline","--message-format=json","-p","durio-protocol","--bin","gen-ts","--","--check","packages/protocol/src/index.ts"]
write(plan,{"argv":argv,"parser":"command","phase":"check","inputs":inputs,"timeoutMs":180000,
            "environment":"Real protocol gen-ts check; only durio_protocol/gen_ts instrumented, line-table debug, actual fixed Node evidence, normal target."})
env={**os.environ,"PATH":str(NODE.parent)+":"+os.environ["PATH"],"CARGO_TARGET_DIR":str(T),"CARGO_INCREMENTAL":"0","CARGO_BUILD_JOBS":"2",
     "CARGO_NET_OFFLINE":"true","PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN":"error","RUSTC_WORKSPACE_WRAPPER":str(wrapper),"LLVM_PROFILE_FILE":str(OUT/"generator-%p.profraw")}
subprocess.run([str(NODE),"scripts/agent-checks/evidence.mjs","run",str(plan),str(OUT/"actual")],cwd=ROOT,env=env,check=True)
receipt=json.loads((OUT/"actual/receipt.json").read_text())
assert receipt["verdict"]=="PASS" and receipt["inputs"]==receipt["inputsAfter"]
assert all(sha(OUT/"actual"/name)==digest for name,digest in receipt["artifacts"].items())
artifacts=[a for a in (json.loads(line) for line in (OUT/"actual/stdout.txt").read_text().splitlines())
           if a.get("reason")=="compiler-artifact" and a["target"]["name"]=="gen-ts"]
assert len(artifacts)==1 and Path(artifacts[0]["manifest_path"]).is_relative_to(ROOT)
exe=Path(artifacts[0]["executable"])
worker=OUT/"generator-worker"
subprocess.run(["/bin/cp","-cp",str(exe),str(worker)],check=True)
assert sha(worker)==sha(exe)
source=json.loads((HERE.parent/"metrics-rust-2/coverage-2/coverage-result.json").read_text())
llvm=Path(source["llvm"])
profiles=sorted(OUT.glob("generator-*.profraw"));assert profiles
prof=OUT/"generator.profdata"
subprocess.run([str(llvm/"llvm-profdata"),"merge","-sparse",*map(str,profiles),"-o",str(prof)],check=True)
lcov=OUT/"lcov.info"
with lcov.open("xb") as out:
    subprocess.run([str(llvm/"llvm-cov"),"export","--format=lcov",f"--instr-profile={prof}",str(exe)],stdout=out,check=True)
write(OUT/"result.json",{"lcovSha256":sha(lcov),"protocolSourceSha256":sha(ROOT/"crates/protocol/src/lib.rs"),"generator":str(exe),
    "generatorSha256":sha(exe),"fixedWorker":str(worker),"coverageWrapperSha256":sha(wrapper),"receiptSha256":sha(OUT/"actual/receipt.json"),
    "profiles":{p.name:sha(p) for p in profiles},"cargoArtifact":artifacts[0]})
