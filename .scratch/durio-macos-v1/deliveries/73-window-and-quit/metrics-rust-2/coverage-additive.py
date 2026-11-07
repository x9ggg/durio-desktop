#!/usr/bin/env python3
"""Run only previously unselected existing pause/restart/recovery paths on the fixed instrumented worker."""
import hashlib,json,os
from pathlib import Path
import subprocess

HERE=Path(__file__).resolve().parent
D=HERE.parent
ROOT=next(p for p in HERE.parents if (p/"AGENTS.md").is_file())
NODE=ROOT/"apps/desktop/sidecars/node/bin/node"
FIRST=HERE/"coverage-1"
BEFORE=HERE/"coverage-2"
OUT=HERE/"coverage-3"
PFX="run_manager::tests::"
tests=[
 PFX+"pause::a_pause_while_a_command_runs_waits_for_its_recorded_result_and_hands_nothing_back_until_resumed",
 PFX+"pause::a_pause_requested_from_outside_the_async_runtime_is_accepted_and_settles",
 PFX+"stop::orphans_whose_leader_is_gone_are_left_alone_and_hold_the_workspace_until_they_are_gone",
 PFX+"recovery::a_recorded_leader_whose_pid_now_belongs_to_another_process_is_never_signalled_and_holds_the_workspace_until_it_ends",
 PFX+"recovery::a_gone_job_group_releases_its_batch_and_stays_released_across_restarts",
 "terminal::tests::finite_restart_keeps_waiting_for_a_result_within_the_collection_budget",
 "terminal::tests::after_a_restart_input_resize_and_stop_for_the_old_instance_are_refused_and_never_reach_the_new_one",
 "terminal::tests::an_unconfirmed_collection_keeps_the_session_occupied_until_its_group_is_seen_empty",
]
def sha(p):
 with p.open("rb") as f: return hashlib.file_digest(f,"sha256").hexdigest()
def put(p,obj):
 with p.open("x") as f: json.dump(obj,f,indent=2); f.write("\n")
manifest=json.loads((FIRST/"binding.json").read_text())["sourceBytes"]
native=D/"metrics-native-1"
actual={}
for rel,digest in manifest.items():
    copy={"apps/desktop/src-tauri/src/main.rs":"main-before.rs",
          "apps/desktop/src-tauri/src/native_quit.rs":"native-quit-before.rs"}.get(rel)
    path=(native/copy) if copy else ROOT/rel
    assert sha(path)==digest,rel
    actual[str(path.relative_to(ROOT))]=digest
worker=json.loads((FIRST/"worker-binding.json").read_text())
exe=Path(worker["worker"]);assert sha(exe)==worker["sha256"]
for t in tests:
 assert (FIRST/"list/stdout.txt").read_text().splitlines().count(t+": test")==1,t
for p in [FIRST,BEFORE]:
 for r in p.glob("*/receipt.json"):
  assert not any(t in json.loads(r.read_text())["tests"] for t in tests)
OUT.mkdir()
profiles=OUT/"profiles";profiles.mkdir()
plan=OUT/"plan.json"
put(plan,{"argv":[str(exe),*tests,"--exact","--color","never"],"parser":"cargo","phase":"check","expectedTests":tests,
    "inputs":list(actual),"timeoutMs":180000,"environment":"Existing owned pause/restart/unsettled-recovery behavior, fixed previously compiled instrumented Host; no new outer build. Earlier native main sources frozen separately; backend bytes identical."})
env={**os.environ,"PATH":str(NODE.parent)+":"+os.environ["PATH"],"CARGO_TARGET_DIR":str(ROOT/"target"),
 "CARGO_NET_OFFLINE":"true","CARGO_INCREMENTAL":"0","CARGO_BUILD_JOBS":"2","RUST_TEST_THREADS":"1","PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN":"error",
 "LLVM_PROFILE_FILE":str(profiles/"%p-%m.profraw")}
subprocess.run([str(NODE),"scripts/agent-checks/evidence.mjs","run",str(plan),str(OUT/"actual")],cwd=ROOT,env=env,check=True)
r=json.loads((OUT/"actual/receipt.json").read_text())
assert r["verdict"]=="PASS" and r["inputs"]==r["inputsAfter"]==actual
assert sha(exe)==worker["sha256"]
source=json.loads((BEFORE/"coverage-result.json").read_text())
raw=list(profiles.glob("*.profraw"));assert raw
llvm=Path(source["llvm"])
merged=OUT/"harness.profdata"
subprocess.run([str(llvm/"llvm-profdata"),"merge","-sparse",str(BEFORE/"harness.profdata"),*map(str,raw),"-o",str(merged)],check=True)
lcov=OUT/"backend.lcov"
with lcov.open("xb") as f:
 subprocess.run([str(llvm/"llvm-cov"),"export","--format=lcov",f"--instr-profile={merged}",str(exe)],stdout=f,check=True)
put(OUT/"coverage-result.json",{"lcovSha256":sha(lcov),"actualHostTestCount":source["actualHostTestCount"]+len(tests),
     "actualReceiptSha256":sha(OUT/"actual/receipt.json"),"profiles":{p.name:sha(p) for p in raw},
     "priorCoverageSha256":sha(BEFORE/"harness.profdata"),"harnessSha256":sha(exe)})
