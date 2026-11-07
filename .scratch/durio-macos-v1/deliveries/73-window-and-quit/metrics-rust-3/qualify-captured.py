#!/usr/bin/env python3
"""Qualify the already compiled actual-CLI mutation with harness-captured panic diagnostics."""
import hashlib,json,os
from pathlib import Path
import subprocess,sys

HERE=Path(__file__).resolve().parent
ROOT=next(p for p in HERE.parents if (p/"AGENTS.md").is_file())
NODE=ROOT/"apps/desktop/sidecars/node/bin/node"
SCRIPT=ROOT/"scripts/agent-checks/evidence.mjs"
FQN="run_manager::tests::recovery::quit::resources::force_held::explicit_force_exits_while_a_sent_model_response_is_held_and_reopen_keeps_the_unknown_result"
OUT=HERE/"run-2"
FIRST=HERE/"run-1"
def sha(p):
 return hashlib.sha256(p.read_bytes()).hexdigest()
def write(p,doc):
 with p.open("x") as f:
  json.dump(doc,f,indent=2);f.write("\n")
if sys.argv[1:]==["worker"]:
 path=Path("selected-worker.txt").read_text().strip()
 os.execv(path,[path,FQN,"--exact","--color","never"])
assert json.loads((FIRST/"compare.json").read_text())["verdict"]=="INVALID"
OUT.mkdir()
records={}
for label,prior,phase in (("baseline",1,"green"),("mutant",2,"mutant"),("restored",3,"green")):
 original=FIRST/f"case-{prior}"
 binding=json.loads((original/"worker.json").read_text())
 exe=Path(binding["actualWorker"]); assert sha(exe)==binding["sha256"]
 case=OUT/label;case.mkdir()
 execution=case/"input";execution.mkdir()
 source=(original/"execution/lifecycle.rs").read_bytes()
 (execution/"lifecycle.rs").write_bytes(source)
 assert sha(execution/"lifecycle.rs")==binding["selectedSourceSha256"]
 (execution/"selected-worker.txt").write_text(str(exe)+"\n")
 plan=case/"plan.json"
 write(plan,{"argv":[sys.executable,str(Path(__file__).resolve()),"worker"],"parser":"cargo","phase":phase,
      "inputs":["lifecycle.rs"],"expectedTests":[FQN],"timeoutMs":60000,
      "environment":"Same real fixed Mutator and baseline workers and same exact owned held Model scenario. Harness captures test diagnostics. No new outer Cargo build. Normal Platform."})
 env={**os.environ,"PATH":str(NODE.parent)+":"+os.environ["PATH"],"CARGO_TARGET_DIR":str(ROOT/"target"),
      "PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN":"error","CARGO_INCREMENTAL":"0","CARGO_BUILD_JOBS":"2","CARGO_NET_OFFLINE":"true",
      "RUST_TEST_THREADS":"1","LLVM_PROFILE_FILE":str(case/"%p-%m.profraw")}
 subprocess.run([str(NODE),str(SCRIPT),"run",str(plan),str(case/"evidence")],cwd=execution,env=env)
 assert sha(exe)==binding["sha256"]
 records[label]={"receipt":str(case/"evidence/receipt.json"),"sameOriginalWorker":binding}
comparison=OUT/"compare.plan.json"
write(comparison,{"baseline":records["baseline"]["receipt"],"mutant":records["mutant"]["receipt"],"changedInputs":["lifecycle.rs"],
      "failureContains":["explicit force must exit before the held response is released"]})
subprocess.run([str(NODE),str(SCRIPT),"compare",str(comparison),str(OUT/"compare.json")],cwd=ROOT,check=True)
read=lambda label: json.loads(Path(records[label]["receipt"]).read_text())
assert read("baseline")["verdict"]==read("restored")["verdict"]=="PASS"
assert read("mutant")["verdict"]=="TEST_FAILED"
assert json.loads((OUT/"compare.json").read_text())["verdict"]=="KILLED"
write(OUT/"summary.json",{"workers":records,"actualCliMutationQualification":"KILLED","noNewOuterBuild":True,
      "firstComparisonInvalidPreserved":sha(FIRST/"compare.json")})
