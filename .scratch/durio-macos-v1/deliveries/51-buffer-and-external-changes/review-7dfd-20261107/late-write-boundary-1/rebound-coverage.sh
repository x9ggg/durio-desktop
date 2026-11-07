#!/bin/sh
# Only after product hook and ordinary platform link are proven. The earlier q1-linked run stays archived.
set -eu
root51=$1
late51="$root51/late-write-boundary-1"
out51="$late51/rebound"
mkdir "$out51"
export PATH="$PWD/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_NET_OFFLINE=true NODE_DISABLE_COMPILE_CACHE=1
sh "$root51/run-window.sh" "$late51/coverage-build.plan.json" "$out51/coverage-build-1"
profile51="$(mktemp -d /private/tmp/d51rebound.XXXXXX)"
export LLVM_PROFILE_FILE="$profile51/desktop-%p.profraw"
printf '%s\n' "$profile51" > "$out51/profile-directory.txt"
python3 -B - "$late51" "$out51" <<'PY'
import hashlib,json,mmap,sys
from pathlib import Path
src,out=map(Path,sys.argv[1:])
objects=[a for a in map(json.loads,(out/"coverage-build-1/stdout.txt").read_text().splitlines())
    if a.get("reason")=="compiler-artifact" and a.get("target",{}).get("name")=="durio-desktop"
    and a.get("profile",{}).get("test") and a.get("executable")]
assert len(objects)==1
binary=Path(objects[0]["executable"])
with binary.open("rb") as f:
    digest=hashlib.file_digest(f,"sha256").hexdigest()
    with mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as data:
        q1=data.find(b"/private/tmp/d51q1/account-home")>=0
(out/"coverage-artifact.json").write_text(json.dumps({"binary":str(binary),"sha256":digest,
    "containsExactQ1AccountLiteral":q1,"cargoArtifact":objects[0]},indent=2)+"\n")
assert not q1
plan=json.loads((src/"coverage-run.plan.json").read_text())
plan["argv"][0]=str(binary)
names=["run_manager::tests::controls::a_pause_before_dispatch_holds_every_tool_until_resumed",
       "run_manager::tests::controls::a_stop_before_dispatch_keeps_every_tool_from_being_handed_over"]
plan["argv"]+=names
plan["expectedTests"]+=names
plan["environment"]+="；确认普通平台链接，实际编译产物不含q1账户字串，重测受影响入口和最终普通派发分支。"
(out/"coverage-run.plan.json").write_text(json.dumps(plan,ensure_ascii=False,indent=2)+"\n")
PY
sh "$root51/run-window.sh" "$out51/coverage-run.plan.json" "$out51/coverage-run-1"
actual51="$(python3 -B -c 'import json,sys; print(json.load(open(sys.argv[1]))["binary"])' "$out51/coverage-artifact.json")"
llvm51="$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin"
"$llvm51/llvm-profdata" merge -sparse "$profile51"/desktop-*.profraw -o "$profile51/merged.profdata" 2> "$out51/merge.stderr.txt"
"$llvm51/llvm-cov" export "$actual51" -format=lcov -instr-profile="$profile51/merged.profdata" > "$out51/coverage.lcov" 2> "$out51/export.stderr.txt"
shasum -a 256 "$actual51" "$profile51"/desktop-*.profraw "$profile51/merged.profdata" "$out51/coverage.lcov" > "$out51/artifacts.sha256"
quality51=0
/Users/nineofour/.local/share/uv/tools/crapper/bin/python -B "$late51/crap-changed.py" --base=a6ade961e1d3cef0eaae6804ae6efd0e25c5750b \
  "$out51/quality-rust" "$out51/coverage.lcov" \
  apps/desktop/src-tauri/src/buffers.rs apps/desktop/src-tauri/src/buffers/live.rs apps/desktop/src-tauri/src/run_manager.rs \
  apps/desktop/src-tauri/src/run_manager/files.rs apps/desktop/src-tauri/src/run_manager/files/write.rs \
  apps/desktop/src-tauri/src/store/batches.rs apps/desktop/src-tauri/src/store/buffers.rs apps/desktop/src-tauri/src/store/tools.rs \
  crates/protocol/src/app.rs > "$out51/crapper-summary.txt" 2> "$out51/crapper.stderr.txt" || quality51=$?
printf '%s\n' "$quality51" > "$out51/crapper.exit.txt"
cat "$out51/crapper-summary.txt" "$out51/crapper.stderr.txt"
exit "$quality51"
